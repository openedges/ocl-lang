use crate::ast::{OclExpr, TypeExpr};
use crate::constraint::{ConstraintContext, OperationSignature};

#[derive(Clone, Debug, PartialEq)]
pub enum DefinitionKind {
    Operation {
        signature: OperationSignature,
        body: OclExpr,
    },
    Attribute {
        name: String,
        type_expr: TypeExpr,
        body: OclExpr,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    pub name: Option<String>,
    pub context: ConstraintContext,
    pub kind: DefinitionKind,
}
