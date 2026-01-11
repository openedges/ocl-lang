use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OclExpr {
    pub kind: OclExprKind,
    pub span: Span,
}

impl OclExpr {
    pub fn new(kind: OclExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum OclExprKind {
    Literal(OclLiteral),
    SelfRef,
    VariableRef(String),
    PropertyCall {
        source: Box<OclExpr>,
        navigation: NavigationKind,
        name: String,
        args: Vec<OclExpr>,
    },
    MessageExpr {
        source: Box<OclExpr>,
        kind: MessageKind,
        name: String,
        args: Vec<OclExpr>,
    },
    CollectionOp {
        source: Box<OclExpr>,
        operation: CollectionOp,
        args: Vec<OclExpr>,
    },
    IteratorExpr {
        source: Box<OclExpr>,
        operation: IteratorOp,
        variables: Vec<IteratorVar>,
        accumulator: Option<IterateAccumulator>,
        body: Box<OclExpr>,
    },
    BinaryOp {
        op: BinaryOp,
        left: Box<OclExpr>,
        right: Box<OclExpr>,
    },
    UnaryOp {
        op: UnaryOp,
        operand: Box<OclExpr>,
    },
    IfExpr {
        condition: Box<OclExpr>,
        then_expr: Box<OclExpr>,
        else_expr: Box<OclExpr>,
    },
    LetExpr {
        bindings: Vec<LetBinding>,
        body: Box<OclExpr>,
    },
    TypeOp {
        source: Box<OclExpr>,
        operation: TypeOp,
        type_expr: Option<TypeExpr>,
    },
    CollectionLiteral {
        kind: CollectionKind,
        elements: Vec<CollectionElement>,
    },
    TupleLiteral(Vec<TuplePart>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum OclLiteral {
    Boolean(bool),
    Integer(i64),
    Real(f64),
    String(String),
    UnlimitedNatural(Option<u64>),
    Null,
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavigationKind {
    Dot,
    Arrow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageKind {
    Sent,
    SentAndReturned,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
}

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
            CollectionKind::Collection => "Collection",
            CollectionKind::Set => "Set",
            CollectionKind::OrderedSet => "OrderedSet",
            CollectionKind::Bag => "Bag",
            CollectionKind::Sequence => "Sequence",
        };
        write!(f, "{name}")
    }
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeOp {
    OclIsUndefined,
    OclIsInvalid,
    OclIsKindOf,
    OclIsTypeOf,
    OclAsType,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LetBinding {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
    pub value: OclExpr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IteratorVar {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IterateAccumulator {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
    pub init: Box<OclExpr>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CollectionElement {
    Item(OclExpr),
    Range { start: OclExpr, end: OclExpr },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TuplePart {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
    pub value: OclExpr,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TypeExpr {
    Primitive(String),
    Collection {
        kind: CollectionKind,
        element: Option<Box<TypeExpr>>,
    },
    Tuple(Vec<(String, TypeExpr)>),
    Path(Vec<String>),
}
