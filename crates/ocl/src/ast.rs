// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use std::fmt;

/// Source span for parsed nodes (byte offsets).
///
/// ```rust
/// use ocl::Span;
///
/// let span = Span::new(0, 3);
/// assert_eq!(span.start, 0);
/// assert_eq!(span.end, 3);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// Start byte offset.
    pub start: usize,
    /// End byte offset (exclusive).
    pub end: usize,
}

impl Span {
    /// Create a span from byte offsets.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// Parsed OCL expression with span metadata.
///
/// ```rust
/// use ocl::{OclExpr, OclExprKind, OclLiteral, Span};
///
/// let expr = OclExpr::new(OclExprKind::Literal(OclLiteral::Integer(1)), Span::new(0, 1));
/// assert!(matches!(expr.kind, OclExprKind::Literal(_)));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct OclExpr {
    /// Expression kind.
    pub kind: OclExprKind,
    /// Source span for the expression.
    pub span: Span,
}

impl OclExpr {
    /// Build an expression node with the provided kind and span.
    #[must_use]
    pub const fn new(kind: OclExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Expression variants for the AST.
///
/// ```rust
/// use ocl::{OclExprKind, OclLiteral};
///
/// let kind = OclExprKind::Literal(OclLiteral::Boolean(true));
/// assert!(matches!(kind, OclExprKind::Literal(_)));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum OclExprKind {
    /// Literal expression.
    Literal(OclLiteral),
    /// `self` reference.
    SelfRef,
    /// Variable reference.
    VariableRef(String),
    /// Property or operation call.
    PropertyCall {
        source: Box<OclExpr>,
        navigation: NavigationKind,
        name: String,
        args: Vec<OclExpr>,
        // True when the call used parentheses, even if no args were provided.
        has_arguments: bool,
    },
    /// Message expression (`^`/`^^`).
    MessageExpr {
        source: Box<OclExpr>,
        kind: MessageKind,
        name: String,
        args: Vec<OclExpr>,
    },
    /// Collection operation call (`->`).
    CollectionOp {
        source: Box<OclExpr>,
        operation: CollectionOp,
        args: Vec<OclExpr>,
    },
    /// Iterator expression (`->collect`, `->iterate`, etc.).
    IteratorExpr {
        source: Box<OclExpr>,
        operation: IteratorOp,
        variables: Vec<IteratorVar>,
        accumulator: Option<IterateAccumulator>,
        body: Box<OclExpr>,
    },
    /// Binary operator expression.
    BinaryOp {
        op: BinaryOp,
        left: Box<OclExpr>,
        right: Box<OclExpr>,
    },
    /// Unary operator expression.
    UnaryOp { op: UnaryOp, operand: Box<OclExpr> },
    /// `if` conditional expression.
    IfExpr {
        condition: Box<OclExpr>,
        then_expr: Box<OclExpr>,
        else_expr: Box<OclExpr>,
    },
    /// `let` binding expression.
    LetExpr {
        bindings: Vec<LetBinding>,
        body: Box<OclExpr>,
    },
    /// Type operation expression (`oclIsKindOf`, etc.).
    TypeOp {
        source: Box<OclExpr>,
        operation: TypeOp,
        type_expr: Option<TypeExpr>,
    },
    /// Collection literal expression.
    CollectionLiteral {
        kind: CollectionKind,
        elements: Vec<CollectionElement>,
    },
    /// Tuple literal expression.
    TupleLiteral(Vec<TuplePart>),
}

/// Literal values in OCL source.
///
/// ```rust
/// use ocl::OclLiteral;
///
/// let lit = OclLiteral::String("hi".to_string());
/// assert!(matches!(lit, OclLiteral::String(_)));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum OclLiteral {
    /// Boolean literal (`true`/`false`).
    Boolean(bool),
    /// Integer literal.
    Integer(i64),
    /// Real literal.
    Real(f64),
    /// String literal.
    String(String),
    /// `UnlimitedNatural` literal (`None` represents `*`).
    UnlimitedNatural(Option<u64>),
    /// Enum literal (qualified type + literal name).
    EnumLiteral { type_name: String, literal: String },
    /// Null literal (`null`).
    Null,
    /// Invalid literal (`invalid`).
    Invalid,
}

/// Navigation operator used in property calls.
///
/// ```rust
/// use ocl::NavigationKind;
///
/// let nav = NavigationKind::Dot;
/// assert!(matches!(nav, NavigationKind::Dot));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavigationKind {
    Dot,
    Arrow,
}

/// Message expression variants.
///
/// ```rust
/// use ocl::MessageKind;
///
/// let kind = MessageKind::Sent;
/// assert!(matches!(kind, MessageKind::Sent));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageKind {
    Sent,
    SentAndReturned,
}

/// Binary operator kinds.
///
/// ```rust
/// use ocl::BinaryOp;
///
/// let op = BinaryOp::Add;
/// assert!(matches!(op, BinaryOp::Add));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Implies,
    Xor,
    Or,
    And,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    Add,
    Sub,
    Mul,
    Div,
    IntDiv,
    Mod,
}

/// Unary operator kinds.
///
/// ```rust
/// use ocl::UnaryOp;
///
/// let op = UnaryOp::Not;
/// assert!(matches!(op, UnaryOp::Not));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
}

/// Collection kind identifiers used in literals and types.
///
/// ```rust
/// use ocl::CollectionKind;
///
/// let kind = CollectionKind::Set;
/// assert_eq!(kind.to_string(), "Set");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollectionKind {
    Collection,
    Set,
    OrderedSet,
    Bag,
    Sequence,
}

impl fmt::Display for CollectionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Collection => "Collection",
            Self::Set => "Set",
            Self::OrderedSet => "OrderedSet",
            Self::Bag => "Bag",
            Self::Sequence => "Sequence",
        };
        write!(f, "{name}")
    }
}

/// Collection operation identifiers.
///
/// ```rust
/// use ocl::CollectionOp;
///
/// let op = CollectionOp::Size;
/// assert!(matches!(op, CollectionOp::Size));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollectionOp {
    Size,
    IsEmpty,
    NotEmpty,
    Count,
    Includes,
    Excludes,
    IncludesAll,
    ExcludesAll,
    Sum,
    Min,
    Max,
    Product,
    SelectByKind,
    SelectByType,
    First,
    Last,
    At,
    IndexOf,
    AsSet,
    AsOrderedSet,
    AsBag,
    AsSequence,
    Flatten,
    Union,
    Intersection,
    Including,
    Excluding,
    SymmetricDifference,
    Append,
    Prepend,
    InsertAt,
    SubSequence,
    SubOrderedSet,
    Reverse,
    SortedBy,
}

/// Iterator operation identifiers.
///
/// ```rust
/// use ocl::IteratorOp;
///
/// let op = IteratorOp::Collect;
/// assert!(matches!(op, IteratorOp::Collect));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IteratorOp {
    ForAll,
    Exists,
    One,
    Any,
    Select,
    Reject,
    Collect,
    CollectNested,
    IsUnique,
    SortedBy,
    Closure,
    Iterate,
}

/// Type operation forms (oclIsKindOf, oclAsType, etc.).
///
/// ```rust
/// use ocl::TypeOp;
///
/// let op = TypeOp::OclAsType;
/// assert!(matches!(op, TypeOp::OclAsType));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeOp {
    OclIsUndefined,
    OclIsInvalid,
    OclIsKindOf,
    OclIsTypeOf,
    OclAsType,
}

/// Let binding entry.
///
/// ```rust
/// use ocl::{LetBinding, OclExpr, OclExprKind, OclLiteral, Span, TypeExpr};
///
/// let binding = LetBinding {
///     name: "x".to_string(),
///     type_expr: Some(TypeExpr::Primitive("Integer".to_string())),
///     value: OclExpr::new(
///         OclExprKind::Literal(OclLiteral::Integer(1)),
///         Span::new(0, 1),
///     ),
/// };
/// assert_eq!(binding.name, "x");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct LetBinding {
    /// Binding name.
    pub name: String,
    /// Optional type annotation.
    pub type_expr: Option<TypeExpr>,
    /// Bound value expression.
    pub value: OclExpr,
}

/// Iterator variable definition.
///
/// ```rust
/// use ocl::IteratorVar;
///
/// let var = IteratorVar {
///     name: "x".to_string(),
///     type_expr: None,
/// };
/// assert_eq!(var.name, "x");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct IteratorVar {
    /// Iterator variable name.
    pub name: String,
    /// Optional iterator variable type.
    pub type_expr: Option<TypeExpr>,
}

/// Accumulator binding for iterate expressions.
///
/// ```rust
/// use ocl::{IterateAccumulator, OclExpr, OclExprKind, OclLiteral, Span, TypeExpr};
///
/// let acc = IterateAccumulator {
///     name: "sum".to_string(),
///     type_expr: Some(TypeExpr::Primitive("Integer".to_string())),
///     init: Box::new(OclExpr::new(
///         OclExprKind::Literal(OclLiteral::Integer(0)),
///         Span::new(0, 1),
///     )),
/// };
/// assert_eq!(acc.name, "sum");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct IterateAccumulator {
    /// Accumulator name.
    pub name: String,
    /// Optional accumulator type.
    pub type_expr: Option<TypeExpr>,
    /// Initial accumulator expression.
    pub init: Box<OclExpr>,
}

/// Collection literal element.
///
/// ```rust
/// use ocl::{CollectionElement, OclExpr, OclExprKind, OclLiteral, Span};
///
/// let element = CollectionElement::Item(OclExpr::new(
///     OclExprKind::Literal(OclLiteral::Integer(1)),
///     Span::new(0, 1),
/// ));
/// assert!(matches!(element, CollectionElement::Item(_)));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum CollectionElement {
    /// Single element expression.
    Item(OclExpr),
    /// Range expression (`start..end`).
    Range { start: OclExpr, end: OclExpr },
}

/// Tuple literal entry.
///
/// ```rust
/// use ocl::{OclExpr, OclExprKind, OclLiteral, Span, TuplePart, TypeExpr};
///
/// let part = TuplePart {
///     name: "x".to_string(),
///     type_expr: Some(TypeExpr::Primitive("Integer".to_string())),
///     value: OclExpr::new(
///         OclExprKind::Literal(OclLiteral::Integer(1)),
///         Span::new(0, 1),
///     ),
/// };
/// assert_eq!(part.name, "x");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct TuplePart {
    /// Field name.
    pub name: String,
    /// Optional field type annotation.
    pub type_expr: Option<TypeExpr>,
    /// Field value expression.
    pub value: OclExpr,
}

/// Type expression nodes used in constraints and signatures.
///
/// ```rust
/// use ocl::{TypeExpr, CollectionKind};
///
/// let ty = TypeExpr::Collection {
///     kind: CollectionKind::Set,
///     element: Some(Box::new(TypeExpr::Primitive("Integer".to_string()))),
/// };
/// assert!(matches!(ty, TypeExpr::Collection { .. }));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum TypeExpr {
    /// Primitive type name (e.g., `Integer`).
    Primitive(String),
    /// Collection type with optional element type.
    Collection {
        kind: CollectionKind,
        element: Option<Box<TypeExpr>>,
    },
    /// Tuple type with named fields.
    Tuple(Vec<(String, TypeExpr)>),
    /// Qualified name path (`pkg::Type`).
    Path(Vec<String>),
}