// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use crate::ast::{OclExpr, TypeExpr};

/// Supported constraint kinds.
///
/// ```rust
/// use ocl::ConstraintKind;
///
/// let kind = ConstraintKind::Precondition;
/// assert!(matches!(kind, ConstraintKind::Precondition));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    /// Classifier invariant (`inv`).
    Invariant,
    /// Operation precondition (`pre`).
    Precondition,
    /// Operation postcondition (`post`).
    Postcondition,
    /// Operation body specification (`body`).
    Body,
    /// Property init specification (`init`).
    Init,
    /// Property derive specification (`derive`).
    Derive,
}

/// Operation signature metadata for operation constraints.
///
/// ```rust
/// use ocl::{OperationParam, TypeExpr};
///
/// let param = OperationParam {
///     name: "value".to_string(),
///     type_expr: TypeExpr::Primitive("Integer".to_string()),
/// };
/// assert_eq!(param.name, "value");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct OperationParam {
    /// Parameter name.
    pub name: String,
    /// Parameter type expression.
    pub type_expr: TypeExpr,
}

/// Operation signature metadata for operation constraints.
///
/// ```rust
/// use ocl::{OperationParam, OperationSignature, TypeExpr};
///
/// let param = OperationParam {
///     name: "x".to_string(),
///     type_expr: TypeExpr::Primitive("Integer".to_string()),
/// };
/// let signature = OperationSignature {
///     name: "add".to_string(),
///     params: vec![param],
///     return_type: Some(TypeExpr::Primitive("Integer".to_string())),
/// };
/// assert_eq!(signature.name, "add");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct OperationSignature {
    /// Operation name.
    pub name: String,
    /// Operation parameter list.
    pub params: Vec<OperationParam>,
    /// Optional return type expression.
    pub return_type: Option<TypeExpr>,
}

/// Constraint context metadata (classifier/operation/property).
///
/// ```rust
/// use ocl::{ConstraintContext, TypeExpr};
///
/// let ctx = ConstraintContext::Classifier {
///     classifier: TypeExpr::Path(vec!["Person".to_string()]),
/// };
///
/// assert!(matches!(ctx, ConstraintContext::Classifier { .. }));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum ConstraintContext {
    /// Classifier-level constraint context.
    Classifier {
        /// Context classifier type expression.
        classifier: TypeExpr,
    },
    Operation {
        /// Owning classifier type expression.
        owner: TypeExpr,
        /// Operation signature metadata.
        signature: OperationSignature,
    },
    Property {
        /// Owning classifier type expression.
        owner: TypeExpr,
        /// Property name.
        name: String,
        /// Property type expression.
        type_expr: TypeExpr,
    },
}

/// Parsed constraint with optional context and name.
///
/// ```rust
/// use ocl::{Constraint, ConstraintKind, OclExpr, OclExprKind, OclLiteral, Span};
///
/// let expr = OclExpr::new(OclExprKind::Literal(OclLiteral::Boolean(true)), Span::new(0, 4));
/// let constraint = Constraint::new(ConstraintKind::Invariant, Some("ok".to_string()), expr);
/// assert_eq!(constraint.name.as_deref(), Some("ok"));
/// assert!(matches!(constraint.kind, ConstraintKind::Invariant));
/// ```
#[derive(Clone, Debug)]
pub struct Constraint {
    /// Constraint kind (inv/pre/post/etc.).
    pub kind: ConstraintKind,
    /// Optional name label for tooling and diagnostics.
    pub name: Option<String>,
    /// Optional context metadata (classifier/operation/property).
    pub context: Option<ConstraintContext>,
    /// Parsed constraint expression.
    pub expression: OclExpr,
}

impl Constraint {
    /// Create a constraint without context metadata.
    #[must_use]
    pub const fn new(kind: ConstraintKind, name: Option<String>, expression: OclExpr) -> Self {
        Self {
            kind,
            name,
            context: None,
            expression,
        }
    }

    /// Create a constraint with explicit context metadata.
    #[must_use]
    pub const fn with_context(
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