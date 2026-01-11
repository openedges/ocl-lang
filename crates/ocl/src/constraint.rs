use crate::ast::{OclExpr, TypeExpr};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    Invariant,
    Precondition,
    Postcondition,
    Body,
    Init,
    Derive,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OperationParam {
    pub name: String,
    pub type_expr: TypeExpr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OperationSignature {
    pub name: String,
    pub params: Vec<OperationParam>,
    pub return_type: Option<TypeExpr>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConstraintContext {
    Classifier { classifier: TypeExpr },
    Operation {
        owner: TypeExpr,
        signature: OperationSignature,
    },
    Property {
        owner: TypeExpr,
        name: String,
        type_expr: TypeExpr,
    },
}

#[derive(Clone, Debug)]
pub struct Constraint {
    pub kind: ConstraintKind,
    pub name: Option<String>,
    pub context: Option<ConstraintContext>,
    pub expression: OclExpr,
}

impl Constraint {
    pub fn new(kind: ConstraintKind, name: Option<String>, expression: OclExpr) -> Self {
        Self {
            kind,
            name,
            context: None,
            expression,
        }
    }

    pub fn with_context(
        kind: ConstraintKind,
        name: Option<String>,
        context: ConstraintContext,
        expression: OclExpr,
    ) -> Self {
        Self {
            kind,
            name,
            context: Some(context),
            expression,
        }
    }
}
