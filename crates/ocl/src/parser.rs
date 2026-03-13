// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use tree_sitter::{Node, Parser as TsParser};

use crate::ast::{
    BinaryOp, CollectionElement, CollectionKind, CollectionOp, IterateAccumulator, IteratorOp,
    IteratorVar, LetBinding, MessageKind, NavigationKind, OclExpr, OclExprKind, OclLiteral, Span,
    TuplePart, TypeExpr, TypeOp, UnaryOp,
};
use crate::constraint::{
    Constraint, ConstraintContext, ConstraintKind, OperationParam, OperationSignature,
};
use crate::definition::{Definition, DefinitionKind};
use crate::document::ParsedDocument;
use crate::error::ParseError;

/// Tree-sitter backed parser for OCL expressions and documents.
pub struct OclParser {
    parser: TsParser,
}

impl OclParser {
    /// Create a parser instance and load the generated OCL grammar.
    pub fn new() -> Result<Self, ParseError> {
        if !tree_sitter_ocl::has_parser() {
            return Err(ParseError::ParserUnavailable(
                "tree-sitter-ocl parser.c missing".to_string(),
            ));
        }

        let mut parser = TsParser::new();
        parser
            .set_language(&tree_sitter_ocl::language())
            .map_err(|err| ParseError::syntax(format!("failed to set language: {err}"), None))?;

        Ok(Self { parser })
    }

    /// Parse a standalone OCL expression (rejects context declarations).
    pub fn parse_expression(&mut self, source: &str) -> Result<OclExpr, ParseError> {
        let tree = self
            .parser
            .parse(source, None)
            .ok_or_else(|| ParseError::syntax("unable to parse input", None))?;
        let root = tree.root_node();
        let mut cursor = root.walk();

        let expr_node = if let Some(child) = root.named_children(&mut cursor).next() {
            let kind = child.kind();
            if is_definition_kind(kind) {
                return Err(ParseError::Unsupported(
                    "context declarations are not supported in expression parsing".to_string(),
                ));
            }
            child
        } else {
            return Err(ParseError::syntax(
                "expected expression",
                Some(span_from_node(root)),
            ));
        };

        parse_expression_node(expr_node, source)
    }

    /// Parse all constraints from an OCL document.
    pub fn parse_constraints(&mut self, source: &str) -> Result<Vec<Constraint>, ParseError> {
        let document = self.parse_document(source)?;
        Ok(document.constraints)
    }

    /// Parse a full OCL document, returning constraints and definitions.
    pub fn parse_document(&mut self, source: &str) -> Result<ParsedDocument, ParseError> {
        let tree = self
            .parser
            .parse(source, None)
            .ok_or_else(|| ParseError::syntax("unable to parse input", None))?;
        let root = tree.root_node();
        let mut document = ParsedDocument::default();
        collect_document_with_context(
            root,
            source,
            &[],
            &mut document.constraints,
            &mut document.definitions,
        )?;

        Ok(document)
    }
}

fn is_definition_kind(kind: &str) -> bool {
    matches!(kind, "package_declaration" | "context_declaration")
}

fn collect_document_with_context(
    node: Node,
    source: &str,
    package_prefix: &[String],
    constraints: &mut Vec<Constraint>,
    definitions: &mut Vec<Definition>,
) -> Result<(), ParseError> {
    match node.kind() {
        "package_declaration" => {
            collect_document_in_package(node, source, package_prefix, constraints, definitions)
        }
        "context_declaration" => {
            collect_document_in_context(node, source, package_prefix, constraints, definitions)
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if is_definition_kind(child.kind()) {
                    collect_document_with_context(
                        child,
                        source,
                        package_prefix,
                        constraints,
                        definitions,
                    )?;
                }
            }
            Ok(())
        }
    }
}

fn collect_document_in_package(
    node: Node,
    source: &str,
    package_prefix: &[String],
    constraints: &mut Vec<Constraint>,
    definitions: &mut Vec<Definition>,
) -> Result<(), ParseError> {
    let path_node = find_child_by_kind(node, "path_name")
        .ok_or_else(|| ParseError::syntax("missing package name", Some(span_from_node(node))))?;
    let path = parse_path_name(path_node, source)?;
    let prefix = qualify_path(package_prefix, path);

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if is_definition_kind(child.kind()) {
            collect_document_with_context(child, source, &prefix, constraints, definitions)?;
        }
    }
    Ok(())
}

fn collect_document_in_context(
    node: Node,
    source: &str,
    package_prefix: &[String],
    constraints: &mut Vec<Constraint>,
    definitions: &mut Vec<Definition>,
) -> Result<(), ParseError> {
    let context_node = find_context_type_node(node)
        .ok_or_else(|| ParseError::syntax("missing context type", Some(span_from_node(node))))?;
    let context = parse_context_type(context_node, source, package_prefix)?;

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        let candidate = if child.kind() == "constraint_or_definition" {
            child.named_child(0)
        } else {
            Some(child)
        };
        let Some(candidate) = candidate else {
            continue;
        };
        if let Some(kind) = constraint_kind(candidate.kind()) {
            let name = parse_constraint_name(candidate, source)?;
            let body = candidate.child_by_field_name("body").ok_or_else(|| {
                ParseError::syntax("missing constraint body", Some(span_from_node(candidate)))
            })?;
            let expr = parse_expression_node(body, source)?;
            constraints.push(Constraint::with_context(kind, name, context.clone(), expr));
        } else if candidate.kind() == "definition" {
            let definition = parse_definition(candidate, source, context.clone())?;
            definitions.push(definition);
        }
    }
    Ok(())
}

fn find_context_type_node(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "context_type" => {
                let mut nested = child.walk();
                for nested_child in child.named_children(&mut nested) {
                    match nested_child.kind() {
                        "classifier_context" | "operation_context" | "property_context" => {
                            return Some(nested_child)
                        }
                        _ => {}
                    }
                }
                return None;
            }
            "classifier_context" | "operation_context" | "property_context" => return Some(child),
            _ => {}
        }
    }
    None
}

fn parse_context_type(
    node: Node,
    source: &str,
    package_prefix: &[String],
) -> Result<ConstraintContext, ParseError> {
    match node.kind() {
        "classifier_context" | "path_name" => {
            parse_classifier_context(node, source, package_prefix)
        }
        "operation_context" => parse_operation_context(node, source, package_prefix),
        "property_context" => parse_property_context(node, source, package_prefix),
        _ => Err(ParseError::Unsupported(format!(
            "unsupported context type: {}",
            node.kind()
        ))),
    }
}

fn parse_classifier_context(
    node: Node,
    source: &str,
    package_prefix: &[String],
) -> Result<ConstraintContext, ParseError> {
    let path_node = if node.kind() == "path_name" {
        node
    } else {
        find_child_by_kind(node, "path_name").ok_or_else(|| {
            ParseError::syntax("missing classifier context", Some(span_from_node(node)))
        })?
    };
    let path = parse_path_name(path_node, source)?;
    let qualified = qualify_path(package_prefix, path);
    Ok(ConstraintContext::Classifier {
        classifier: TypeExpr::Path(qualified),
    })
}

fn parse_operation_context(
    node: Node,
    source: &str,
    package_prefix: &[String],
) -> Result<ConstraintContext, ParseError> {
    let owner_node = find_child_by_kind(node, "path_name").ok_or_else(|| {
        ParseError::syntax(
            "missing operation context owner",
            Some(span_from_node(node)),
        )
    })?;
    let signature_node = find_child_by_kind(node, "operation_signature").ok_or_else(|| {
        ParseError::syntax("missing operation signature", Some(span_from_node(node)))
    })?;
    let owner = TypeExpr::Path(qualify_path(
        package_prefix,
        parse_path_name(owner_node, source)?,
    ));
    let signature = parse_operation_signature(signature_node, source)?;
    Ok(ConstraintContext::Operation { owner, signature })
}

fn parse_property_context(
    node: Node,
    source: &str,
    package_prefix: &[String],
) -> Result<ConstraintContext, ParseError> {
    let owner_node = find_child_by_kind(node, "path_name").ok_or_else(|| {
        ParseError::syntax("missing property context owner", Some(span_from_node(node)))
    })?;
    let name_node = find_child_by_kind(node, "identifier")
        .ok_or_else(|| ParseError::syntax("missing property name", Some(span_from_node(node))))?;
    let type_node = find_child_by_kind(node, "type_expression")
        .ok_or_else(|| ParseError::syntax("missing property type", Some(span_from_node(node))))?;

    let owner = TypeExpr::Path(qualify_path(
        package_prefix,
        parse_path_name(owner_node, source)?,
    ));
    let name = node_text(name_node, source)?.to_string();
    let type_expr = parse_type_expr(type_node, source)?;
    Ok(ConstraintContext::Property {
        owner,
        name,
        type_expr,
    })
}

fn parse_definition(
    node: Node,
    source: &str,
    context: ConstraintContext,
) -> Result<Definition, ParseError> {
    let label = parse_constraint_name(node, source)?;
    if let Some(op_node) = find_child_by_kind(node, "operation_definition") {
        let (signature, body) = parse_operation_definition(op_node, source)?;
        return Ok(Definition {
            name: label,
            context,
            kind: DefinitionKind::Operation { signature, body },
        });
    }
    if let Some(attr_node) = find_child_by_kind(node, "attribute_definition") {
        let (name, type_expr, body) = parse_attribute_definition(attr_node, source)?;
        return Ok(Definition {
            name: label,
            context,
            kind: DefinitionKind::Attribute {
                name,
                type_expr,
                body,
            },
        });
    }

    Err(ParseError::syntax(
        "missing definition body",
        Some(span_from_node(node)),
    ))
}

fn parse_operation_definition(
    node: Node,
    source: &str,
) -> Result<(OperationSignature, OclExpr), ParseError> {
    let name_node = find_child_by_kind(node, "identifier")
        .ok_or_else(|| ParseError::syntax("missing operation name", Some(span_from_node(node))))?;
    let name = node_text(name_node, source)?.to_string();
    let params = find_child_by_kind(node, "parameter_list")
        .map(|params| parse_parameters(params, source))
        .transpose()?
        .unwrap_or_default();
    let return_node = find_child_by_kind(node, "type_expression").ok_or_else(|| {
        ParseError::syntax("missing operation return type", Some(span_from_node(node)))
    })?;
    let return_type = parse_type_expr(return_node, source)?;

    let mut body_node = None;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "identifier" | "parameter_list" | "type_expression" => {}
            _ => body_node = Some(child),
        }
    }
    let body_node = body_node
        .ok_or_else(|| ParseError::syntax("missing operation body", Some(span_from_node(node))))?;
    let body = parse_expression_node(body_node, source)?;

    Ok((
        OperationSignature {
            name,
            params,
            return_type: Some(return_type),
        },
        body,
    ))
}

fn parse_attribute_definition(
    node: Node,
    source: &str,
) -> Result<(String, TypeExpr, OclExpr), ParseError> {
    let name_node = find_child_by_kind(node, "identifier")
        .ok_or_else(|| ParseError::syntax("missing attribute name", Some(span_from_node(node))))?;
    let name = node_text(name_node, source)?.to_string();
    let type_node = find_child_by_kind(node, "type_expression")
        .ok_or_else(|| ParseError::syntax("missing attribute type", Some(span_from_node(node))))?;
    let type_expr = parse_type_expr(type_node, source)?;

    let mut body_node = None;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "identifier" | "type_expression" => {}
            _ => body_node = Some(child),
        }
    }
    let body_node = body_node
        .ok_or_else(|| ParseError::syntax("missing attribute body", Some(span_from_node(node))))?;
    let body = parse_expression_node(body_node, source)?;

    Ok((name, type_expr, body))
}

fn parse_operation_signature(node: Node, source: &str) -> Result<OperationSignature, ParseError> {
    let name_node = find_child_by_kind(node, "identifier")
        .ok_or_else(|| ParseError::syntax("missing operation name", Some(span_from_node(node))))?;
    let name = node_text(name_node, source)?.to_string();
    let params = find_child_by_kind(node, "parameter_list")
        .map(|params| parse_parameters(params, source))
        .transpose()?
        .unwrap_or_default();
    let return_type = find_child_by_kind(node, "type_expression")
        .map(|ty| parse_type_expr(ty, source))
        .transpose()?;
    Ok(OperationSignature {
        name,
        params,
        return_type,
    })
}

fn parse_parameters(node: Node, source: &str) -> Result<Vec<OperationParam>, ParseError> {
    let mut params = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "parameter" {
            params.push(parse_parameter(child, source)?);
        }
    }
    Ok(params)
}

fn parse_parameter(node: Node, source: &str) -> Result<OperationParam, ParseError> {
    let name_node = find_child_by_kind(node, "identifier")
        .ok_or_else(|| ParseError::syntax("missing parameter name", Some(span_from_node(node))))?;
    let type_node = find_child_by_kind(node, "type_expression")
        .ok_or_else(|| ParseError::syntax("missing parameter type", Some(span_from_node(node))))?;
    Ok(OperationParam {
        name: node_text(name_node, source)?.to_string(),
        type_expr: parse_type_expr(type_node, source)?,
    })
}

fn parse_constraint_name(node: Node, source: &str) -> Result<Option<String>, ParseError> {
    Ok(find_child_by_kind(node, "constraint_name")
        .and_then(|child| find_child_by_kind(child, "identifier"))
        .and_then(|id| node_text(id, source).ok())
        .map(std::string::ToString::to_string))
}

fn constraint_kind(kind: &str) -> Option<ConstraintKind> {
    match kind {
        "invariant" => Some(ConstraintKind::Invariant),
        "precondition" => Some(ConstraintKind::Precondition),
        "postcondition" => Some(ConstraintKind::Postcondition),
        "body_expression" => Some(ConstraintKind::Body),
        "initial_expression" => Some(ConstraintKind::Init),
        "derived_expression" => Some(ConstraintKind::Derive),
        _ => None,
    }
}

fn parse_path_name(node: Node, source: &str) -> Result<Vec<String>, ParseError> {
    let mut parts = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "identifier" {
            parts.push(node_text(child, source)?.to_string());
        }
    }
    if parts.is_empty() {
        return Err(ParseError::syntax(
            "missing path name",
            Some(span_from_node(node)),
        ));
    }
    Ok(parts)
}

fn qualify_path(prefix: &[String], mut path: Vec<String>) -> Vec<String> {
    if prefix.is_empty() {
        return path;
    }
    if path.len() >= prefix.len() && path.iter().zip(prefix.iter()).all(|(a, b)| a == b) {
        return path;
    }
    let mut qualified = prefix.to_vec();
    qualified.append(&mut path);
    qualified
}

fn parse_expression_node(node: Node, source: &str) -> Result<OclExpr, ParseError> {
    let span = span_from_node(node);
    let kind = match node.kind() {
        "literal" => {
            let child = first_named_child(node)?;
            return parse_expression_node(child, source);
        }
        "integer_literal" => {
            let text = node_text(node, source)?;
            let value = text.parse::<i64>().map_err(|_| {
                ParseError::syntax(format!("invalid integer literal: {text}"), Some(span))
            })?;
            OclExprKind::Literal(OclLiteral::Integer(value))
        }
        "real_literal" => {
            let text = node_text(node, source)?;
            let value = text.parse::<f64>().map_err(|_| {
                ParseError::syntax(format!("invalid real literal: {text}"), Some(span))
            })?;
            OclExprKind::Literal(OclLiteral::Real(value))
        }
        "string_literal" => {
            let text = node_text(node, source)?;
            let value = unescape_string(text).map_err(|err| {
                ParseError::syntax(format!("invalid string literal: {err}"), Some(span))
            })?;
            OclExprKind::Literal(OclLiteral::String(value))
        }
        "unlimited_natural_literal" => OclExprKind::Literal(OclLiteral::UnlimitedNatural(None)),
        "boolean_literal" => {
            let text = node_text(node, source)?;
            let value = text == "true";
            OclExprKind::Literal(OclLiteral::Boolean(value))
        }
        "null_literal" => OclExprKind::Literal(OclLiteral::Null),
        "invalid_literal" => OclExprKind::Literal(OclLiteral::Invalid),
        "collection_literal" => parse_collection_literal(node, source)?,
        "tuple_literal" => parse_tuple_literal(node, source)?,
        "enum_literal" => parse_enum_literal(node, source)?,
        "self_expression" => OclExprKind::SelfRef,
        "variable_expression" => {
            let text = node_text(node, source)?;
            OclExprKind::VariableRef(text.to_string())
        }
        "property_call" => parse_property_call(node, source)?,
        "message_expression" => parse_message_expression(node, source)?,
        "collection_operation" => parse_collection_operation(node, source)?,
        "iterator_expression" => parse_iterator_expression(node, source)?,
        "binary_expression" => parse_binary_expression(node, source)?,
        "unary_expression" => parse_unary_expression(node, source)?,
        "if_expression" => parse_if_expression(node, source)?,
        "let_expression" => parse_let_expression(node, source)?,
        "parenthesized_expression" => {
            let child = first_named_child(node)?;
            return parse_expression_node(child, source);
        }
        "type_expression_" | "ocl_is_undefined" | "ocl_is_invalid" | "ocl_is_kind_of"
        | "ocl_is_type_of" | "ocl_as_type" => parse_type_operation(node, source)?,
        _ => {
            return Err(ParseError::Unsupported(format!(
                "unsupported expression: {}",
                node.kind()
            )))
        }
    };

    Ok(OclExpr::new(kind, span))
}

fn parse_collection_literal(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let kind_node = node
        .child_by_field_name("kind")
        .ok_or_else(|| ParseError::syntax("missing collection kind", Some(span_from_node(node))))?;
    let kind = parse_collection_kind(kind_node, source)?;

    let mut elements = Vec::new();
    if let Some(parts_node) = find_child_by_kind(node, "collection_literal_parts") {
        let mut cursor = parts_node.walk();
        for child in parts_node.named_children(&mut cursor) {
            if child.kind() == "collection_literal_part" {
                elements.push(parse_collection_element(child, source)?);
            }
        }
    }

    Ok(OclExprKind::CollectionLiteral { kind, elements })
}

fn parse_collection_kind(node: Node, source: &str) -> Result<CollectionKind, ParseError> {
    match node_text(node, source)? {
        "Collection" => Ok(CollectionKind::Collection),
        "Set" => Ok(CollectionKind::Set),
        "OrderedSet" => Ok(CollectionKind::OrderedSet),
        "Bag" => Ok(CollectionKind::Bag),
        "Sequence" => Ok(CollectionKind::Sequence),
        other => Err(ParseError::syntax(
            format!("unknown collection kind: {other}"),
            Some(span_from_node(node)),
        )),
    }
}

fn parse_collection_element(node: Node, source: &str) -> Result<CollectionElement, ParseError> {
    let mut cursor = node.walk();
    if let Some(child) = node.named_children(&mut cursor).next() {
        if child.kind() == "collection_range" {
            let start = child.child_by_field_name("start").ok_or_else(|| {
                ParseError::syntax("missing range start", Some(span_from_node(child)))
            })?;
            let end = child.child_by_field_name("end").ok_or_else(|| {
                ParseError::syntax("missing range end", Some(span_from_node(child)))
            })?;
            return Ok(CollectionElement::Range {
                start: parse_expression_node(start, source)?,
                end: parse_expression_node(end, source)?,
            });
        }
        return Ok(CollectionElement::Item(parse_expression_node(
            child, source,
        )?));
    }

    Err(ParseError::syntax(
        "empty collection literal part",
        Some(span_from_node(node)),
    ))
}

fn parse_tuple_literal(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let mut parts = Vec::new();
    if let Some(parts_node) = find_child_by_kind(node, "tuple_literal_parts") {
        let mut cursor = parts_node.walk();
        for child in parts_node.named_children(&mut cursor) {
            if child.kind() == "tuple_literal_part" {
                let name_node = child
                    .child_by_field_name("identifier")
                    .or_else(|| child.named_child(0))
                    .ok_or_else(|| {
                        ParseError::syntax("missing tuple field name", Some(span_from_node(child)))
                    })?;
                let name = node_text(name_node, source)?.to_string();
                let value_node = child.child_by_field_name("value").ok_or_else(|| {
                    ParseError::syntax("missing tuple field value", Some(span_from_node(child)))
                })?;
                let type_expr = find_child_by_kind(child, "type_expression")
                    .map(|ty| parse_type_expr(ty, source))
                    .transpose()?;

                parts.push(TuplePart {
                    name,
                    type_expr,
                    value: parse_expression_node(value_node, source)?,
                });
            }
        }
    }
    Ok(OclExprKind::TupleLiteral(parts))
}

fn parse_enum_literal(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let type_node = node
        .child_by_field_name("type")
        .ok_or_else(|| ParseError::syntax("missing enum type name", Some(span_from_node(node))))?;
    let literal_node = node
        .child_by_field_name("literal")
        .ok_or_else(|| ParseError::syntax("missing enum literal", Some(span_from_node(node))))?;
    let type_path = parse_path_name(type_node, source)?;
    let type_name = type_path.join("::");
    let literal = node_text(literal_node, source)?.to_string();
    Ok(OclExprKind::Literal(OclLiteral::EnumLiteral {
        type_name,
        literal,
    }))
}

fn parse_property_call(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let source_node = node.child_by_field_name("source").ok_or_else(|| {
        ParseError::syntax("missing property call source", Some(span_from_node(node)))
    })?;
    let name_node = node
        .child_by_field_name("name")
        .ok_or_else(|| ParseError::syntax("missing property name", Some(span_from_node(node))))?;
    let name = node_text(name_node, source)?.to_string();

    let mut navigation = NavigationKind::Dot;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.is_named() {
            continue;
        }
        if let Ok(text) = node_text(child, source) {
            if text == "->" {
                navigation = NavigationKind::Arrow;
                break;
            }
            if text == "." {
                navigation = NavigationKind::Dot;
            }
        }
    }

    let args_node = node.child_by_field_name("arguments");
    let args = args_node
        .map(|args| parse_argument_list(args, source))
        .transpose()?
        .unwrap_or_default();
    let has_arguments = args_node.is_some();

    Ok(OclExprKind::PropertyCall {
        source: Box::new(parse_expression_node(source_node, source)?),
        navigation,
        name,
        args,
        has_arguments,
    })
}

fn parse_message_expression(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let source_node = node
        .named_child(0)
        .ok_or_else(|| ParseError::syntax("missing message source", Some(span_from_node(node))))?;
    let name_node = node
        .named_child(1)
        .ok_or_else(|| ParseError::syntax("missing message name", Some(span_from_node(node))))?;
    let args_node = node.named_child(2).ok_or_else(|| {
        ParseError::syntax("missing message arguments", Some(span_from_node(node)))
    })?;

    let mut operator = None;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.is_named() {
            continue;
        }
        if let Ok(text) = node_text(child, source) {
            if text == "^" || text == "^^" {
                operator = Some(text.to_string());
                break;
            }
        }
    }
    let operator = operator.ok_or_else(|| {
        ParseError::syntax("missing message operator", Some(span_from_node(node)))
    })?;

    let kind = match operator.as_str() {
        "^" => MessageKind::Sent,
        "^^" => MessageKind::SentAndReturned,
        other => {
            return Err(ParseError::syntax(
                format!("unsupported message operator: {other}"),
                Some(span_from_node(node)),
            ))
        }
    };

    let name = node_text(name_node, source)?.to_string();
    let args = parse_argument_list(args_node, source)?;

    Ok(OclExprKind::MessageExpr {
        source: Box::new(parse_expression_node(source_node, source)?),
        kind,
        name,
        args,
    })
}

fn parse_collection_operation(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let source_node = node.child_by_field_name("source").ok_or_else(|| {
        ParseError::syntax("missing collection source", Some(span_from_node(node)))
    })?;
    let name_node = node.child_by_field_name("name").ok_or_else(|| {
        ParseError::syntax("missing collection operation", Some(span_from_node(node)))
    })?;
    let op = parse_collection_op(node_text(name_node, source)?)?;
    let args_node = node
        .child_by_field_name("arguments")
        .ok_or_else(|| ParseError::syntax("missing collection args", Some(span_from_node(node))))?;

    Ok(OclExprKind::CollectionOp {
        source: Box::new(parse_expression_node(source_node, source)?),
        operation: op,
        args: parse_argument_list(args_node, source)?,
    })
}

fn parse_collection_op(text: &str) -> Result<CollectionOp, ParseError> {
    let op = match text {
        "size" => CollectionOp::Size,
        "isEmpty" => CollectionOp::IsEmpty,
        "notEmpty" => CollectionOp::NotEmpty,
        "count" => CollectionOp::Count,
        "includes" => CollectionOp::Includes,
        "excludes" => CollectionOp::Excludes,
        "includesAll" => CollectionOp::IncludesAll,
        "excludesAll" => CollectionOp::ExcludesAll,
        "sum" => CollectionOp::Sum,
        "min" => CollectionOp::Min,
        "max" => CollectionOp::Max,
        "product" => CollectionOp::Product,
        "selectByKind" => CollectionOp::SelectByKind,
        "selectByType" => CollectionOp::SelectByType,
        "first" => CollectionOp::First,
        "last" => CollectionOp::Last,
        "at" => CollectionOp::At,
        "indexOf" => CollectionOp::IndexOf,
        "asSet" => CollectionOp::AsSet,
        "asOrderedSet" => CollectionOp::AsOrderedSet,
        "asBag" => CollectionOp::AsBag,
        "asSequence" => CollectionOp::AsSequence,
        "flatten" => CollectionOp::Flatten,
        "union" => CollectionOp::Union,
        "intersection" => CollectionOp::Intersection,
        "including" => CollectionOp::Including,
        "excluding" => CollectionOp::Excluding,
        "symmetricDifference" => CollectionOp::SymmetricDifference,
        "append" => CollectionOp::Append,
        "prepend" => CollectionOp::Prepend,
        "insertAt" => CollectionOp::InsertAt,
        "subSequence" => CollectionOp::SubSequence,
        "subOrderedSet" => CollectionOp::SubOrderedSet,
        "reverse" => CollectionOp::Reverse,
        "sortedBy" => CollectionOp::SortedBy,
        _ => {
            return Err(ParseError::Unsupported(format!(
                "unsupported collection operation: {text}"
            )))
        }
    };
    Ok(op)
}

fn parse_iterator_expression(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let source_node = node
        .child_by_field_name("source")
        .ok_or_else(|| ParseError::syntax("missing iterator source", Some(span_from_node(node))))?;
    let name_node = node
        .child_by_field_name("name")
        .ok_or_else(|| ParseError::syntax("missing iterator name", Some(span_from_node(node))))?;
    let op = parse_iterator_op(node_text(name_node, source)?)?;
    let vars_node = node.child_by_field_name("variables");
    let variables = vars_node
        .map(|vars| parse_iterator_variables(vars, source))
        .transpose()?
        .unwrap_or_default();
    let accumulator_node = node.child_by_field_name("accumulator");
    let accumulator = accumulator_node
        .map(|acc| parse_iterate_accumulator(acc, source))
        .transpose()?;
    if op == IteratorOp::Iterate && accumulator.is_none() {
        return Err(ParseError::syntax(
            "iterate expects an accumulator",
            Some(span_from_node(node)),
        ));
    }
    if op != IteratorOp::Iterate && accumulator.is_some() {
        return Err(ParseError::syntax(
            "accumulator is only valid for iterate",
            Some(span_from_node(node)),
        ));
    }
    let body_node = node.child_by_field_name("body").or_else(|| {
        let mut cursor = node.walk();
        let mut candidate = None;
        for child in node.named_children(&mut cursor) {
            if child.id() == source_node.id() || child.id() == name_node.id() {
                continue;
            }
            if let Some(vars) = vars_node {
                if child.id() == vars.id() {
                    continue;
                }
            }
            candidate = Some(child);
        }
        candidate
    });
    let body_expr = match body_node {
        Some(body_node) => parse_expression_node(body_node, source)?,
        None => parse_iterator_body_fallback(node, name_node, source)?,
    };

    Ok(OclExprKind::IteratorExpr {
        source: Box::new(parse_expression_node(source_node, source)?),
        operation: op,
        variables,
        accumulator,
        body: Box::new(body_expr),
    })
}

fn parse_iterate_accumulator(node: Node, source: &str) -> Result<IterateAccumulator, ParseError> {
    let name_node = node
        .child_by_field_name("name")
        .or_else(|| node.named_child(0))
        .ok_or_else(|| {
            ParseError::syntax("missing accumulator name", Some(span_from_node(node)))
        })?;
    let name = node_text(name_node, source)?.to_string();
    let type_expr = find_child_by_kind(node, "type_expression")
        .map(|ty| parse_type_expr(ty, source))
        .transpose()?;
    let init_node = node
        .child_by_field_name("init")
        .or_else(|| {
            let count = node.named_child_count();
            if count == 0 {
                None
            } else {
                node.named_child((count - 1) as u32)
            }
        })
        .ok_or_else(|| {
            ParseError::syntax("missing accumulator init", Some(span_from_node(node)))
        })?;
    let init = Box::new(parse_expression_node(init_node, source)?);
    Ok(IterateAccumulator {
        name,
        type_expr,
        init,
    })
}

fn parse_iterator_body_fallback(
    node: Node,
    name_node: Node,
    source: &str,
) -> Result<OclExpr, ParseError> {
    let body_text = extract_iterator_body_text(node, name_node, source)?;
    let body_text = body_text.trim();
    if body_text.is_empty() {
        return Err(ParseError::syntax(
            "missing iterator body",
            Some(span_from_node(node)),
        ));
    }
    let mut parser = OclParser::new()?;
    parser.parse_expression(body_text)
}

fn extract_iterator_body_text<'a>(
    node: Node,
    name_node: Node,
    source: &'a str,
) -> Result<&'a str, ParseError> {
    let node_end = node.end_byte();
    let name_end = name_node.end_byte();
    if name_end >= node_end {
        return Err(ParseError::syntax(
            "missing iterator body",
            Some(span_from_node(node)),
        ));
    }
    let tail = &source[name_end..node_end];
    let open_rel = tail
        .find('(')
        .ok_or_else(|| ParseError::syntax("missing iterator body", Some(span_from_node(node))))?;
    let open_abs = name_end + open_rel;
    let body_start = open_abs + 1;
    if body_start > node_end {
        return Err(ParseError::syntax(
            "missing iterator body",
            Some(span_from_node(node)),
        ));
    }

    let mut depth = 1usize;
    let mut in_string = false;
    let mut escape = false;
    let mut close_abs = None;
    for (offset, ch) in source[body_start..node_end].char_indices() {
        if in_string {
            if escape {
                escape = false;
                continue;
            }
            if ch == '\\' {
                escape = true;
            } else if ch == '\'' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '\'' => in_string = true,
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_abs = Some(body_start + offset);
                    break;
                }
            }
            _ => {}
        }
    }

    let close_abs = close_abs
        .ok_or_else(|| ParseError::syntax("missing iterator body", Some(span_from_node(node))))?;
    Ok(&source[body_start..close_abs])
}

fn parse_iterator_op(text: &str) -> Result<IteratorOp, ParseError> {
    let op = match text {
        "forAll" => IteratorOp::ForAll,
        "exists" => IteratorOp::Exists,
        "one" => IteratorOp::One,
        "any" => IteratorOp::Any,
        "select" => IteratorOp::Select,
        "reject" => IteratorOp::Reject,
        "collect" => IteratorOp::Collect,
        "collectNested" => IteratorOp::CollectNested,
        "isUnique" => IteratorOp::IsUnique,
        "sortedBy" => IteratorOp::SortedBy,
        "closure" => IteratorOp::Closure,
        "iterate" => IteratorOp::Iterate,
        _ => {
            return Err(ParseError::Unsupported(format!(
                "unsupported iterator: {text}"
            )))
        }
    };
    Ok(op)
}

fn parse_iterator_variables(node: Node, source: &str) -> Result<Vec<IteratorVar>, ParseError> {
    let mut vars = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "iterator_variable" {
            let name_node = child
                .child_by_field_name("identifier")
                .or_else(|| child.named_child(0))
                .ok_or_else(|| {
                    ParseError::syntax(
                        "missing iterator variable name",
                        Some(span_from_node(child)),
                    )
                })?;
            let name = node_text(name_node, source)?.to_string();
            let type_expr = find_child_by_kind(child, "type_expression")
                .map(|ty| parse_type_expr(ty, source))
                .transpose()?;
            vars.push(IteratorVar { name, type_expr });
        }
    }
    Ok(vars)
}

fn parse_argument_list(node: Node, source: &str) -> Result<Vec<OclExpr>, ParseError> {
    let mut args = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        args.push(parse_expression_node(child, source)?);
    }
    Ok(args)
}

fn parse_binary_expression(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let mut cursor = node.walk();
    let mut left_node = None;
    let mut right_node = None;
    let mut op_text = None;

    for child in node.children(&mut cursor) {
        if child.is_named() {
            if left_node.is_none() {
                left_node = Some(child);
            } else if right_node.is_none() {
                right_node = Some(child);
            }
        } else if op_text.is_none() {
            op_text = Some(node_text(child, source)?.to_string());
        }
    }

    let left_node = left_node.ok_or_else(|| {
        ParseError::syntax("missing binary left operand", Some(span_from_node(node)))
    })?;
    let right_node = right_node.ok_or_else(|| {
        ParseError::syntax("missing binary right operand", Some(span_from_node(node)))
    })?;
    let op_text = op_text
        .ok_or_else(|| ParseError::syntax("missing binary operator", Some(span_from_node(node))))?;

    let op = match op_text.as_str() {
        "implies" => BinaryOp::Implies,
        "xor" => BinaryOp::Xor,
        "or" => BinaryOp::Or,
        "and" => BinaryOp::And,
        "=" => BinaryOp::Eq,
        "<>" => BinaryOp::Neq,
        "<" => BinaryOp::Lt,
        "<=" => BinaryOp::Lte,
        ">" => BinaryOp::Gt,
        ">=" => BinaryOp::Gte,
        "+" => BinaryOp::Add,
        "-" => BinaryOp::Sub,
        "*" => BinaryOp::Mul,
        "/" => BinaryOp::Div,
        "mod" => BinaryOp::Mod,
        "div" => BinaryOp::IntDiv,
        other => {
            return Err(ParseError::Unsupported(format!(
                "unsupported binary operator: {other}"
            )))
        }
    };

    Ok(OclExprKind::BinaryOp {
        op,
        left: Box::new(parse_expression_node(left_node, source)?),
        right: Box::new(parse_expression_node(right_node, source)?),
    })
}

fn parse_unary_expression(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let mut cursor = node.walk();
    let mut op_text = None;
    let mut operand = None;

    for child in node.children(&mut cursor) {
        if child.is_named() {
            operand = Some(child);
        } else if op_text.is_none() {
            op_text = Some(node_text(child, source)?.to_string());
        }
    }

    let operand = operand
        .ok_or_else(|| ParseError::syntax("missing unary operand", Some(span_from_node(node))))?;
    let op_text = op_text
        .ok_or_else(|| ParseError::syntax("missing unary operator", Some(span_from_node(node))))?;

    let op = match op_text.as_str() {
        "not" => UnaryOp::Not,
        "-" => UnaryOp::Neg,
        other => {
            return Err(ParseError::Unsupported(format!(
                "unsupported unary operator: {other}"
            )))
        }
    };

    Ok(OclExprKind::UnaryOp {
        op,
        operand: Box::new(parse_expression_node(operand, source)?),
    })
}

fn parse_if_expression(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let condition = node
        .child_by_field_name("condition")
        .ok_or_else(|| ParseError::syntax("missing if condition", Some(span_from_node(node))))?;
    let then_expr = node
        .child_by_field_name("then")
        .ok_or_else(|| ParseError::syntax("missing then branch", Some(span_from_node(node))))?;
    let else_expr = node
        .child_by_field_name("else")
        .ok_or_else(|| ParseError::syntax("missing else branch", Some(span_from_node(node))))?;

    Ok(OclExprKind::IfExpr {
        condition: Box::new(parse_expression_node(condition, source)?),
        then_expr: Box::new(parse_expression_node(then_expr, source)?),
        else_expr: Box::new(parse_expression_node(else_expr, source)?),
    })
}

fn parse_let_expression(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let mut bindings = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "let_variable" {
            let name_node = child
                .child_by_field_name("identifier")
                .or_else(|| child.named_child(0))
                .ok_or_else(|| {
                    ParseError::syntax("missing let name", Some(span_from_node(child)))
                })?;
            let name = node_text(name_node, source)?.to_string();
            let value_node = child.child_by_field_name("value").ok_or_else(|| {
                ParseError::syntax("missing let value", Some(span_from_node(child)))
            })?;
            let type_expr = find_child_by_kind(child, "type_expression")
                .map(|ty| parse_type_expr(ty, source))
                .transpose()?;

            bindings.push(LetBinding {
                name,
                type_expr,
                value: parse_expression_node(value_node, source)?,
            });
        }
    }

    let body = node
        .child_by_field_name("body")
        .ok_or_else(|| ParseError::syntax("missing let body", Some(span_from_node(node))))?;

    Ok(OclExprKind::LetExpr {
        bindings,
        body: Box::new(parse_expression_node(body, source)?),
    })
}

fn parse_type_operation(node: Node, source: &str) -> Result<OclExprKind, ParseError> {
    let op_node = if node.kind() == "type_expression_" {
        first_named_child(node)?
    } else {
        node
    };
    let (operation, type_expr) = match op_node.kind() {
        "ocl_is_undefined" => (TypeOp::OclIsUndefined, None),
        "ocl_is_invalid" => (TypeOp::OclIsInvalid, None),
        "ocl_is_kind_of" => (
            TypeOp::OclIsKindOf,
            find_child_by_kind(op_node, "type_expression")
                .map(|ty| parse_type_expr(ty, source))
                .transpose()?,
        ),
        "ocl_is_type_of" => (
            TypeOp::OclIsTypeOf,
            find_child_by_kind(op_node, "type_expression")
                .map(|ty| parse_type_expr(ty, source))
                .transpose()?,
        ),
        "ocl_as_type" => (
            TypeOp::OclAsType,
            find_child_by_kind(op_node, "type_expression")
                .map(|ty| parse_type_expr(ty, source))
                .transpose()?,
        ),
        _ => {
            return Err(ParseError::Unsupported(format!(
                "unsupported type operation: {}",
                op_node.kind()
            )))
        }
    };

    let source_node = op_node.child_by_field_name("source").ok_or_else(|| {
        ParseError::syntax("missing type op source", Some(span_from_node(op_node)))
    })?;

    Ok(OclExprKind::TypeOp {
        source: Box::new(parse_expression_node(source_node, source)?),
        operation,
        type_expr,
    })
}

fn parse_type_expr(node: Node, source: &str) -> Result<TypeExpr, ParseError> {
    match node.kind() {
        "primitive_type" => Ok(TypeExpr::Primitive(node_text(node, source)?.to_string())),
        "collection_type" => {
            let kind_node = node
                .child_by_field_name("collection_kind")
                .or_else(|| find_child_by_kind(node, "collection_kind"))
                .ok_or_else(|| {
                    ParseError::syntax("missing collection kind", Some(span_from_node(node)))
                })?;
            let kind = parse_collection_kind(kind_node, source)?;
            let element = find_child_by_kind(node, "type_expression")
                .map(|ty| parse_type_expr(ty, source))
                .transpose()?
                .map(Box::new);
            Ok(TypeExpr::Collection { kind, element })
        }
        "tuple_type" => {
            let mut parts = Vec::new();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "tuple_type_part" {
                    let name_node = child
                        .child_by_field_name("identifier")
                        .or_else(|| child.named_child(0))
                        .ok_or_else(|| {
                            ParseError::syntax(
                                "missing tuple type name",
                                Some(span_from_node(child)),
                            )
                        })?;
                    let name = node_text(name_node, source)?.to_string();
                    let type_node =
                        find_child_by_kind(child, "type_expression").ok_or_else(|| {
                            ParseError::syntax("missing tuple type", Some(span_from_node(child)))
                        })?;
                    let type_expr = parse_type_expr(type_node, source)?;
                    parts.push((name, type_expr));
                }
            }
            Ok(TypeExpr::Tuple(parts))
        }
        "path_name" => {
            let mut parts = Vec::new();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "identifier" {
                    parts.push(node_text(child, source)?.to_string());
                }
            }
            Ok(TypeExpr::Path(parts))
        }
        "type_expression" => {
            let child = first_named_child(node)?;
            parse_type_expr(child, source)
        }
        _ => Err(ParseError::Unsupported(format!(
            "unsupported type expression: {}",
            node.kind()
        ))),
    }
}

fn first_named_child(node: Node) -> Result<Node, ParseError> {
    node.named_child(0)
        .ok_or_else(|| ParseError::syntax("missing expected child", Some(span_from_node(node))))
}

fn find_child_by_kind<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let result = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == kind);
    result
}

fn node_text<'a>(node: Node, source: &'a str) -> Result<&'a str, ParseError> {
    node.utf8_text(source.as_bytes())
        .map_err(|_| ParseError::syntax("invalid UTF-8 in source", Some(span_from_node(node))))
}

fn span_from_node(node: Node) -> Span {
    Span::new(node.start_byte(), node.end_byte())
}

fn unescape_string(text: &str) -> Result<String, String> {
    if !text.starts_with('"') && !text.starts_with('\'') {
        return Ok(text.to_string());
    }
    let stripped = text.trim_matches('"').trim_matches('\'');
    let mut result = String::new();
    let mut chars = stripped.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars.next().ok_or("unterminated escape")?;
            match next {
                'n' => result.push('\n'),
                'r' => result.push('\r'),
                't' => result.push('\t'),
                'b' => result.push('\u{0008}'),
                'f' => result.push('\u{000C}'),
                '\\' => result.push('\\'),
                '\'' => result.push('\''),
                '"' => result.push('"'),
                other => return Err(format!("invalid escape: \\{other}")),
            }
        } else {
            result.push(ch);
        }
    }
    Ok(result)
}