// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![doc = include_str!("../README.md")]
// OCL requires numeric conversions between i64/u64/f64/usize per language spec
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]
// OCL Real equality comparison follows language specification
#![allow(clippy::float_cmp)]
// Internal library - error documentation not required
#![allow(clippy::missing_errors_doc)]
// Evaluator has complex dispatch logic inherent to language implementation
#![allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::similar_names
)]
// Match arms kept separate for clarity even when bodies are similar
#![allow(clippy::match_same_arms)]
// Option/Result wrapping and method style are API design choices
#![allow(
    clippy::unnecessary_wraps,
    clippy::unused_self,
    clippy::option_if_let_else
)]

mod ast;
mod constraint;
mod definition;
mod document;
mod environment;
mod error;
mod eval;
mod metamodel;
mod parser;
mod query;
/// Standard library helpers for OCL values.
pub mod stdlib;
mod types;

pub use crate::ast::{
    BinaryOp, CollectionElement, CollectionKind, CollectionOp, IterateAccumulator, IteratorOp,
    IteratorVar, LetBinding, MessageKind, NavigationKind, OclExpr, OclExprKind, OclLiteral, Span,
    TuplePart, TypeExpr, TypeOp, UnaryOp,
};
pub use crate::constraint::{
    Constraint, ConstraintContext, ConstraintKind, OperationParam, OperationSignature,
};
pub use crate::definition::{Definition, DefinitionKind};
pub use crate::document::ParsedDocument;
pub use crate::environment::{Environment, EvalContext};
pub use crate::error::{EvalError, OclError, ParseError};
pub use crate::eval::{EvalLimits, Evaluator};
pub use crate::metamodel::{Metamodel, OclBindable};
pub use crate::query::Query;
pub use crate::types::{OclType, OclValue};

use crate::environment::{AttributeDef, DefinitionOwner, OperationDef, ParamDef};
use crate::parser::OclParser;

/// Facade for parsing, querying, and evaluating OCL expressions.
///
/// ```rust
/// use ocl::{Metamodel, Ocl, OclBindable, OclValue};
///
/// struct EmptyMetamodel;
///
/// impl Metamodel for EmptyMetamodel {
///     type Classifier = String;
///     type Operation = String;
///     type Property = String;
///
///     fn get_classifier(&self, name: &str) -> Option<Self::Classifier> {
///         Some(name.to_string())
///     }
///     fn get_properties(&self, _classifier: &Self::Classifier) -> Vec<Self::Property> {
///         Vec::new()
///     }
///     fn get_operations(&self, _classifier: &Self::Classifier) -> Vec<Self::Operation> {
///         Vec::new()
///     }
///     fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool {
///         subtype == supertype
///     }
///     fn property_type(&self, _property: &Self::Property) -> Self::Classifier {
///         "OclAny".to_string()
///     }
///     fn operation_return_type(&self, _operation: &Self::Operation) -> Self::Classifier {
///         "OclAny".to_string()
///     }
/// }
///
/// struct EmptyContext;
///
/// impl OclBindable for EmptyContext {
///     fn to_ocl_value(&self) -> OclValue {
///         OclValue::Null
///     }
///     fn get_property(&self, _name: &str) -> Option<OclValue> {
///         None
///     }
///     fn ocl_type_name(&self) -> &str {
///         "OclVoid"
///     }
/// }
///
/// let ocl = Ocl::new(EmptyMetamodel);
/// let result = ocl.evaluate("1 + 2", &EmptyContext).unwrap();
/// assert!(matches!(result, OclValue::Integer(3)));
/// ```
pub struct Ocl<M: Metamodel> {
    environment: Environment<M>,
}

impl<M: Metamodel> Ocl<M> {
    /// Create a new OCL facade backed by the provided metamodel.
    pub fn new(metamodel: M) -> Self {
        Self {
            environment: Environment::new(metamodel),
        }
    }

    /// Wrap an existing environment as the facade root.
    #[must_use]
    pub const fn with_environment(env: Environment<M>) -> Self {
        Self { environment: env }
    }

    /// Build a context-aware helper for parsing and definitions.
    #[must_use]
    pub fn create_helper(&self) -> OclHelper<M> {
        OclHelper {
            env: self.environment.child(),
            context_type: None,
            operation_context: None,
            constraint_context: None,
        }
    }

    /// Create a reusable query from a parsed expression.
    #[must_use]
    pub fn create_query(&self, expr: &OclExpr) -> Query<M> {
        Query {
            env: self.environment.clone(),
            expression: expr.clone(),
            eval_env: EvalContext::new(),
        }
    }

    /// Parse an expression and create a reusable query.
    pub fn create_query_from_str(&self, expr_str: &str) -> Result<Query<M>, ParseError> {
        let expr = self.parse_expression(expr_str)?;
        Ok(self.create_query(&expr))
    }

    /// Create a query that uses a custom environment.
    #[must_use]
    pub fn create_query_with_environment(&self, expr: &OclExpr, env: Environment<M>) -> Query<M> {
        Query {
            env,
            expression: expr.clone(),
            eval_env: EvalContext::new(),
        }
    }

    /// Parse an expression and create a query that uses a custom environment.
    pub fn create_query_from_str_with_environment(
        &self,
        expr_str: &str,
        env: Environment<M>,
    ) -> Result<Query<M>, ParseError> {
        let expr = self.parse_expression(expr_str)?;
        Ok(self.create_query_with_environment(&expr, env))
    }

    /// Parse and evaluate a single expression against a context object.
    pub fn evaluate<T: OclBindable>(
        &self,
        expr_str: &str,
        context: &T,
    ) -> Result<OclValue, OclError> {
        let expr = self.parse_expression(expr_str)?;
        let query = self.create_query(&expr);
        Ok(query.evaluate(context)?)
    }

    /// Parse constraints from an OCL document string.
    pub fn parse_constraints(&self, source: &str) -> Result<Vec<Constraint>, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_constraints(source)
    }

    /// Parse a standalone OCL expression.
    pub fn parse_expression(&self, source: &str) -> Result<OclExpr, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_expression(source)
    }

    /// Parse a full OCL document and return its structured representation.
    pub fn parse_document(&self, source: &str) -> Result<ParsedDocument, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_document(source)
    }

    /// Apply definitions from a parsed document into the shared environment.
    pub fn apply_document(&mut self, document: &ParsedDocument) {
        apply_definitions_to_env(&mut self.environment, document);
    }

    /// Evaluate a constraint expression as a boolean check.
    pub fn check<T: OclBindable>(
        &self,
        constraint: &Constraint,
        context: &T,
    ) -> Result<bool, OclError> {
        let query = self.create_query(&constraint.expression);
        Ok(query.check(context)?)
    }

    /// Access the shared parse-time environment.
    #[must_use]
    pub const fn environment(&self) -> &Environment<M> {
        &self.environment
    }
}

/// Context-aware parser and definition helper (context scoping applies to definitions).
///
/// ```rust
/// use ocl::{ConstraintKind, Metamodel, Ocl};
///
/// struct EmptyMetamodel;
///
/// impl Metamodel for EmptyMetamodel {
///     type Classifier = String;
///     type Operation = String;
///     type Property = String;
///
///     fn get_classifier(&self, name: &str) -> Option<Self::Classifier> {
///         Some(name.to_string())
///     }
///     fn get_properties(&self, _classifier: &Self::Classifier) -> Vec<Self::Property> {
///         Vec::new()
///     }
///     fn get_operations(&self, _classifier: &Self::Classifier) -> Vec<Self::Operation> {
///         Vec::new()
///     }
///     fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool {
///         subtype == supertype
///     }
///     fn property_type(&self, _property: &Self::Property) -> Self::Classifier {
///         "OclAny".to_string()
///     }
///     fn operation_return_type(&self, _operation: &Self::Operation) -> Self::Classifier {
///         "OclAny".to_string()
///     }
/// }
///
/// let ocl = Ocl::new(EmptyMetamodel);
/// let helper = ocl.create_helper();
/// let constraint = helper.create_invariant("1 + 1 = 2").unwrap();
/// assert_eq!(constraint.kind, ConstraintKind::Invariant);
/// ```
pub struct OclHelper<M: Metamodel> {
    env: Environment<M>,
    context_type: Option<M::Classifier>,
    operation_context: Option<M::Operation>,
    constraint_context: Option<ConstraintContext>,
}

impl<M: Metamodel> OclHelper<M> {
    /// Set the classifier context used to scope helper definitions.
    pub fn set_context(&mut self, classifier: M::Classifier) {
        self.context_type = Some(classifier);
    }

    /// Clear the classifier context used to scope helper definitions.
    pub fn clear_context(&mut self) {
        self.context_type = None;
    }

    /// Record an operation context (reserved for future constraint metadata).
    pub fn set_operation_context(&mut self, operation: M::Operation) {
        self.operation_context = Some(operation);
    }

    /// Clear any stored operation context.
    pub fn clear_operation_context(&mut self) {
        self.operation_context = None;
    }

    /// Set the constraint context to attach to helper-created constraints.
    pub fn set_constraint_context(&mut self, context: ConstraintContext) {
        self.constraint_context = Some(context);
    }

    /// Clear any stored constraint context.
    pub fn clear_constraint_context(&mut self) {
        self.constraint_context = None;
    }

    /// Parse an expression string into an AST.
    pub fn create_query(&self, expr_str: &str) -> Result<OclExpr, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_expression(expr_str)
    }

    /// Parse constraints in the helper context.
    pub fn parse_constraints(&self, source: &str) -> Result<Vec<Constraint>, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_constraints(source)
    }

    /// Parse a document and apply any definitions into the helper environment.
    pub fn parse_document(&mut self, source: &str) -> Result<ParsedDocument, ParseError> {
        let mut parser = OclParser::new()?;
        let document = parser.parse_document(source)?;
        self.apply_document(&document);
        Ok(document)
    }

    /// Apply definitions from a previously parsed document into the helper environment.
    pub fn apply_document(&mut self, document: &ParsedDocument) {
        apply_definitions_to_env(&mut self.env, document);
    }

    /// Create an invariant constraint from an expression string.
    pub fn create_invariant(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(match &self.constraint_context {
            Some(context) => {
                Constraint::with_context(ConstraintKind::Invariant, None, context.clone(), expr)
            }
            None => Constraint::new(ConstraintKind::Invariant, None, expr),
        })
    }

    /// Create a precondition constraint from an expression string.
    pub fn create_precondition(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(match &self.constraint_context {
            Some(context) => {
                Constraint::with_context(ConstraintKind::Precondition, None, context.clone(), expr)
            }
            None => Constraint::new(ConstraintKind::Precondition, None, expr),
        })
    }

    /// Create a postcondition constraint from an expression string.
    pub fn create_postcondition(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(match &self.constraint_context {
            Some(context) => {
                Constraint::with_context(ConstraintKind::Postcondition, None, context.clone(), expr)
            }
            None => Constraint::new(ConstraintKind::Postcondition, None, expr),
        })
    }

    /// Create a body constraint from an expression string.
    pub fn create_body(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(match &self.constraint_context {
            Some(context) => {
                Constraint::with_context(ConstraintKind::Body, None, context.clone(), expr)
            }
            None => Constraint::new(ConstraintKind::Body, None, expr),
        })
    }

    /// Create an init constraint from an expression string.
    pub fn create_init(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(match &self.constraint_context {
            Some(context) => {
                Constraint::with_context(ConstraintKind::Init, None, context.clone(), expr)
            }
            None => Constraint::new(ConstraintKind::Init, None, expr),
        })
    }

    /// Create a derive constraint from an expression string.
    pub fn create_derive(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(match &self.constraint_context {
            Some(context) => {
                Constraint::with_context(ConstraintKind::Derive, None, context.clone(), expr)
            }
            None => Constraint::new(ConstraintKind::Derive, None, expr),
        })
    }

    /// Define an operation in the helper environment.
    pub fn define_operation(&mut self, signature: &str, body: &str) -> Result<(), ParseError> {
        let mut operation = parse_operation_signature::<M>(signature, body)?;
        operation.owner = self.helper_owner();
        self.env.add_operation(operation);
        Ok(())
    }

    /// Define an attribute in the helper environment.
    pub fn define_attribute(&mut self, signature: &str, body: &str) -> Result<(), ParseError> {
        let mut attribute = parse_attribute_signature::<M>(signature, body)?;
        attribute.owner = self.helper_owner();
        self.env.add_attribute(attribute);
        Ok(())
    }

    /// Access the helper environment.
    pub const fn environment(&self) -> &Environment<M> {
        &self.env
    }

    /// Consume the helper and return its environment.
    pub fn into_environment(self) -> Environment<M> {
        self.env
    }

    fn helper_owner(&self) -> Option<DefinitionOwner<M>> {
        self.context_type
            .as_ref()
            .map(|classifier| DefinitionOwner::Classifier(classifier.clone()))
    }
}

fn parse_operation_signature<M: Metamodel>(
    signature: &str,
    body: &str,
) -> Result<OperationDef<M>, ParseError> {
    let signature = signature.trim();
    let open_paren = signature
        .find('(')
        .ok_or_else(|| ParseError::syntax("missing '(' in operation signature", None))?;
    let close_paren = signature
        .rfind(')')
        .ok_or_else(|| ParseError::syntax("missing ')' in operation signature", None))?;

    let name = signature[..open_paren].trim();
    if name.is_empty() {
        return Err(ParseError::syntax("missing operation name", None));
    }

    let params_str = &signature[open_paren + 1..close_paren];
    let params = parse_params(params_str)?;

    let return_type = signature[close_paren + 1..]
        .trim()
        .strip_prefix(':')
        .map(|ty| parse_type_expr_inline(ty.trim()));

    let mut parser = OclParser::new()?;
    let expr = parser.parse_expression(body)?;

    Ok(OperationDef {
        name: name.to_string(),
        owner: None,
        params,
        return_type,
        body: expr,
    })
}

fn parse_attribute_signature<M: Metamodel>(
    signature: &str,
    body: &str,
) -> Result<AttributeDef<M>, ParseError> {
    let mut parts = signature.split(':');
    let name = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ParseError::syntax("missing attribute name", None))?;
    let type_part = parts.next().map(str::trim).filter(|s| !s.is_empty());
    if parts.next().is_some() {
        return Err(ParseError::syntax("invalid attribute signature", None));
    }

    let type_expr = type_part.map(parse_type_expr_inline);
    let mut parser = OclParser::new()?;
    let expr = parser.parse_expression(body)?;

    Ok(AttributeDef {
        name: name.to_string(),
        owner: None,
        type_expr,
        body: expr,
    })
}

fn parse_params(params_str: &str) -> Result<Vec<ParamDef>, ParseError> {
    let params_str = params_str.trim();
    if params_str.is_empty() {
        return Ok(Vec::new());
    }

    let mut params = Vec::new();
    for part in params_str.split(',') {
        let mut pieces = part.split(':');
        let name = pieces
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ParseError::syntax("missing parameter name", None))?;
        let type_part = pieces
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ParseError::syntax("missing parameter type", None))?;
        if pieces.next().is_some() {
            return Err(ParseError::syntax("invalid parameter signature", None));
        }
        params.push(ParamDef {
            name: name.to_string(),
            type_expr: Some(parse_type_expr_inline(type_part)),
        });
    }

    Ok(params)
}

fn parse_type_expr_inline(text: &str) -> TypeExpr {
    let text = text.trim();
    match text {
        "Boolean" | "Integer" | "Real" | "String" | "UnlimitedNatural" | "OclAny" | "OclVoid"
        | "OclInvalid" => TypeExpr::Primitive(text.to_string()),
        _ => {
            if let Some(open) = text.find('(') {
                if text.ends_with(')') {
                    let kind = &text[..open];
                    let inner = &text[open + 1..text.len() - 1];
                    let kind = match kind {
                        "Collection" => CollectionKind::Collection,
                        "Set" => CollectionKind::Set,
                        "OrderedSet" => CollectionKind::OrderedSet,
                        "Bag" => CollectionKind::Bag,
                        "Sequence" => CollectionKind::Sequence,
                        _ => CollectionKind::Collection,
                    };
                    let inner_expr = if inner.trim().is_empty() {
                        None
                    } else {
                        Some(Box::new(parse_type_expr_inline(inner)))
                    };
                    return TypeExpr::Collection {
                        kind,
                        element: inner_expr,
                    };
                }
            }
            TypeExpr::Path(
                text.split("::")
                    .map(std::string::ToString::to_string)
                    .collect(),
            )
        }
    }
}

fn definition_owner_from_context<M: Metamodel>(
    context: &ConstraintContext,
) -> Option<DefinitionOwner<M>> {
    match context {
        ConstraintContext::Classifier { classifier } => {
            Some(DefinitionOwner::TypeExpr(classifier.clone()))
        }
        ConstraintContext::Operation { owner, .. } => {
            Some(DefinitionOwner::TypeExpr(owner.clone()))
        }
        ConstraintContext::Property { owner, .. } => Some(DefinitionOwner::TypeExpr(owner.clone())),
    }
}

fn apply_definitions_to_env<M: Metamodel>(env: &mut Environment<M>, document: &ParsedDocument) {
    for definition in &document.definitions {
        let owner = definition_owner_from_context::<M>(&definition.context);
        match &definition.kind {
            DefinitionKind::Operation { signature, body } => {
                let params = signature
                    .params
                    .iter()
                    .map(|param| ParamDef {
                        name: param.name.clone(),
                        type_expr: Some(param.type_expr.clone()),
                    })
                    .collect();
                let op = OperationDef {
                    name: signature.name.clone(),
                    owner: owner.clone(),
                    params,
                    return_type: signature.return_type.clone(),
                    body: body.clone(),
                };
                env.add_operation(op);
            }
            DefinitionKind::Attribute {
                name,
                type_expr,
                body,
            } => {
                let attr = AttributeDef {
                    name: name.clone(),
                    owner: owner.clone(),
                    type_expr: Some(type_expr.clone()),
                    body: body.clone(),
                };
                env.add_attribute(attr);
            }
        }
    }
}