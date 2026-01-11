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
pub mod stdlib;
mod types;

pub use crate::ast::{OclExpr, TypeExpr};
pub use crate::constraint::{
    Constraint, ConstraintContext, ConstraintKind, OperationParam, OperationSignature,
};
pub use crate::definition::{Definition, DefinitionKind};
pub use crate::document::ParsedDocument;
pub use crate::environment::{Environment, EvalContext};
pub use crate::error::{EvalError, OclError, ParseError};
pub use crate::eval::Evaluator;
pub use crate::metamodel::{Metamodel, OclBindable};
pub use crate::query::Query;
pub use crate::types::{OclType, OclValue};

use crate::ast::CollectionKind;
use crate::environment::{AttributeDef, OperationDef, ParamDef};
use crate::parser::OclParser;

pub struct Ocl<M: Metamodel> {
    environment: Environment<M>,
}

impl<M: Metamodel> Ocl<M> {
    pub fn new(metamodel: M) -> Self {
        Self {
            environment: Environment::new(metamodel),
        }
    }

    pub fn with_environment(env: Environment<M>) -> Self {
        Self { environment: env }
    }

    pub fn create_helper(&self) -> OclHelper<M> {
        OclHelper {
            env: self.environment.child(),
            context_type: None,
            operation_context: None,
        }
    }

    pub fn create_query(&self, expr: &OclExpr) -> Query<M> {
        Query {
            env: self.environment.clone(),
            expression: expr.clone(),
            eval_env: EvalContext::new(),
        }
    }

    pub fn create_query_with_environment(&self, expr: &OclExpr, env: Environment<M>) -> Query<M> {
        Query {
            env,
            expression: expr.clone(),
            eval_env: EvalContext::new(),
        }
    }

    pub fn evaluate<T: OclBindable>(
        &self,
        expr_str: &str,
        context: &T,
    ) -> Result<OclValue, OclError> {
        let mut parser = OclParser::new()?;
        let expr = parser.parse_expression(expr_str)?;
        let query = self.create_query(&expr);
        Ok(query.evaluate(context)?)
    }

    pub fn parse_constraints(&self, source: &str) -> Result<Vec<Constraint>, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_constraints(source)
    }

    pub fn parse_document(&self, source: &str) -> Result<ParsedDocument, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_document(source)
    }

    pub fn check<T: OclBindable>(
        &self,
        constraint: &Constraint,
        context: &T,
    ) -> Result<bool, OclError> {
        let query = self.create_query(&constraint.expression);
        Ok(query.check(context)?)
    }

    pub fn environment(&self) -> &Environment<M> {
        &self.environment
    }
}

pub struct OclHelper<M: Metamodel> {
    env: Environment<M>,
    context_type: Option<M::Classifier>,
    operation_context: Option<M::Operation>,
}

impl<M: Metamodel> OclHelper<M> {
    pub fn set_context(&mut self, classifier: M::Classifier) {
        self.context_type = Some(classifier);
    }

    pub fn set_operation_context(&mut self, operation: M::Operation) {
        self.operation_context = Some(operation);
    }

    pub fn create_query(&self, expr_str: &str) -> Result<OclExpr, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_expression(expr_str)
    }

    pub fn parse_constraints(&self, source: &str) -> Result<Vec<Constraint>, ParseError> {
        let mut parser = OclParser::new()?;
        parser.parse_constraints(source)
    }

    pub fn parse_document(&mut self, source: &str) -> Result<ParsedDocument, ParseError> {
        let mut parser = OclParser::new()?;
        let document = parser.parse_document(source)?;
        self.apply_definitions(&document);
        Ok(document)
    }

    pub fn create_invariant(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(Constraint::new(ConstraintKind::Invariant, None, expr))
    }

    pub fn create_precondition(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(Constraint::new(ConstraintKind::Precondition, None, expr))
    }

    pub fn create_postcondition(&self, expr_str: &str) -> Result<Constraint, ParseError> {
        let expr = self.create_query(expr_str)?;
        Ok(Constraint::new(ConstraintKind::Postcondition, None, expr))
    }

    pub fn define_operation(&mut self, signature: &str, body: &str) -> Result<(), ParseError> {
        let operation = parse_operation_signature(signature, body)?;
        self.env.add_operation(operation);
        Ok(())
    }

    pub fn define_attribute(&mut self, signature: &str, body: &str) -> Result<(), ParseError> {
        let attribute = parse_attribute_signature(signature, body)?;
        self.env.add_attribute(attribute);
        Ok(())
    }

    pub fn environment(&self) -> &Environment<M> {
        &self.env
    }

    pub fn into_environment(self) -> Environment<M> {
        self.env
    }

    fn apply_definitions(&mut self, document: &ParsedDocument) {
        for definition in &document.definitions {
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
                        params,
                        return_type: signature.return_type.clone(),
                        body: body.clone(),
                    };
                    self.env.add_operation(op);
                }
                DefinitionKind::Attribute {
                    name,
                    type_expr,
                    body,
                } => {
                    let attr = AttributeDef {
                        name: name.clone(),
                        type_expr: Some(type_expr.clone()),
                        body: body.clone(),
                    };
                    self.env.add_attribute(attr);
                }
            }
        }
    }
}

fn parse_operation_signature(signature: &str, body: &str) -> Result<OperationDef, ParseError> {
    let signature = signature.trim();
    let open_paren = signature.find('(').ok_or_else(|| {
        ParseError::syntax("missing '(' in operation signature", None)
    })?;
    let close_paren = signature.rfind(')').ok_or_else(|| {
        ParseError::syntax("missing ')' in operation signature", None)
    })?;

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
        params,
        return_type,
        body: expr,
    })
}

fn parse_attribute_signature(signature: &str, body: &str) -> Result<AttributeDef, ParseError> {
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
        "Boolean" | "Integer" | "Real" | "String" | "UnlimitedNatural" | "OclAny" | "OclVoid" | "OclInvalid" => {
            TypeExpr::Primitive(text.to_string())
        }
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
            TypeExpr::Path(text.split("::").map(|s| s.to_string()).collect())
        }
    }
}
