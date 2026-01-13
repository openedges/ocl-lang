use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::error::EvalError;
use crate::metamodel::OclBindable;

/// Static OCL type representation used for typing and conformance checks.
///
/// ```rust
/// use ocl::OclType;
///
/// let ty = OclType::Set(Box::new(OclType::Integer));
/// assert_eq!(ty.name(), "Set(Integer)");
/// assert!(OclType::Integer.conforms_to_basic(&OclType::Real));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum OclType {
    /// Boolean type.
    Boolean,
    /// Integer type.
    Integer,
    /// Real (floating-point) type.
    Real,
    /// String type.
    String,
    /// UnlimitedNatural type (`*` represents infinity).
    UnlimitedNatural,
    /// Top type for all OCL values.
    OclAny,
    /// Void/null type.
    OclVoid,
    /// Invalid type.
    OclInvalid,
    /// Collection type with element type.
    Collection(Box<OclType>),
    /// Set type with element type.
    Set(Box<OclType>),
    /// OrderedSet type with element type.
    OrderedSet(Box<OclType>),
    /// Bag type with element type.
    Bag(Box<OclType>),
    /// Sequence type with element type.
    Sequence(Box<OclType>),
    /// Tuple type with named fields.
    Tuple(Vec<(String, OclType)>),
    /// Classifier type resolved via the metamodel.
    Classifier(String),
    /// Operation type signature.
    Operation {
        /// Parameter types.
        params: Vec<OclType>,
        /// Return type.
        return_type: Box<OclType>,
    },
}

impl OclType {
    /// Check basic conformance between two OCL types.
    pub fn conforms_to_basic(&self, other: &OclType) -> bool {
        match (self, other) {
            (_, OclType::OclAny) => true,
            (OclType::OclVoid, OclType::OclInvalid) => false,
            (OclType::OclVoid, _) => true,
            (OclType::Integer, OclType::Real) => true,
            (OclType::UnlimitedNatural, OclType::Integer) => true,
            (OclType::UnlimitedNatural, OclType::Real) => true,
            (OclType::Set(e1), OclType::Collection(e2)) => e1.conforms_to_basic(e2),
            (OclType::Bag(e1), OclType::Collection(e2)) => e1.conforms_to_basic(e2),
            (OclType::Sequence(e1), OclType::Collection(e2)) => e1.conforms_to_basic(e2),
            (OclType::OrderedSet(e1), OclType::Collection(e2)) => e1.conforms_to_basic(e2),
            (a, b) if a == b => true,
            _ => false,
        }
    }

    /// Render a human-readable OCL type name.
    pub fn name(&self) -> String {
        match self {
            OclType::Boolean => "Boolean".to_string(),
            OclType::Integer => "Integer".to_string(),
            OclType::Real => "Real".to_string(),
            OclType::String => "String".to_string(),
            OclType::UnlimitedNatural => "UnlimitedNatural".to_string(),
            OclType::OclAny => "OclAny".to_string(),
            OclType::OclVoid => "OclVoid".to_string(),
            OclType::OclInvalid => "OclInvalid".to_string(),
            OclType::Collection(element) => format!("Collection({})", element.name()),
            OclType::Set(element) => format!("Set({})", element.name()),
            OclType::OrderedSet(element) => format!("OrderedSet({})", element.name()),
            OclType::Bag(element) => format!("Bag({})", element.name()),
            OclType::Sequence(element) => format!("Sequence({})", element.name()),
            OclType::Tuple(parts) => {
                let parts = parts
                    .iter()
                    .map(|(name, ty)| format!("{name}:{}", ty.name()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("Tuple({parts})")
            }
            OclType::Classifier(name) => name.clone(),
            OclType::Operation { params, return_type } => {
                let params = params
                    .iter()
                    .map(|ty| ty.name())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("Operation({params}) -> {}", return_type.name())
            }
        }
    }
}

/// Runtime value representation for evaluation.
///
/// ```rust
/// use ocl::OclValue;
///
/// let value = OclValue::Integer(1);
/// assert_eq!(value.type_name(), "Integer");
/// assert!(matches!(
///     value.ocl_equals(&OclValue::Integer(1)),
///     OclValue::Boolean(true)
/// ));
/// ```
#[derive(Clone)]
pub enum OclValue {
    /// Boolean runtime value.
    Boolean(bool),
    /// Integer runtime value.
    Integer(i64),
    /// Real runtime value.
    Real(f64),
    /// String runtime value.
    String(String),
    /// UnlimitedNatural runtime value (`None` represents `*`).
    UnlimitedNatural(Option<u64>),
    /// Null value (`OclVoid`).
    Null,
    /// Invalid value (`OclInvalid`).
    Invalid,
    /// Set value (unordered, unique).
    Set(Vec<OclValue>),
    /// OrderedSet value (ordered, unique).
    OrderedSet(Vec<OclValue>),
    /// Bag value (unordered, non-unique).
    Bag(Vec<OclValue>),
    /// Sequence value (ordered, non-unique).
    Sequence(Vec<OclValue>),
    /// Tuple value keyed by field name.
    Tuple(HashMap<String, OclValue>),
    /// Metamodel-backed object value.
    Object(Arc<dyn OclBindable>),
    /// Enum literal value.
    EnumLiteral {
        /// Enum type name.
        type_name: String,
        /// Enum literal name.
        literal: String,
    },
}

impl fmt::Debug for OclValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OclValue::Boolean(v) => f.debug_tuple("Boolean").field(v).finish(),
            OclValue::Integer(v) => f.debug_tuple("Integer").field(v).finish(),
            OclValue::Real(v) => f.debug_tuple("Real").field(v).finish(),
            OclValue::String(v) => f.debug_tuple("String").field(v).finish(),
            OclValue::UnlimitedNatural(v) => f.debug_tuple("UnlimitedNatural").field(v).finish(),
            OclValue::Null => write!(f, "Null"),
            OclValue::Invalid => write!(f, "Invalid"),
            OclValue::Set(v) => f.debug_tuple("Set").field(v).finish(),
            OclValue::OrderedSet(v) => f.debug_tuple("OrderedSet").field(v).finish(),
            OclValue::Bag(v) => f.debug_tuple("Bag").field(v).finish(),
            OclValue::Sequence(v) => f.debug_tuple("Sequence").field(v).finish(),
            OclValue::Tuple(v) => f.debug_tuple("Tuple").field(v).finish(),
            OclValue::Object(_) => write!(f, "Object(<dyn OclBindable>)"),
            OclValue::EnumLiteral { type_name, literal } => f
                .debug_struct("EnumLiteral")
                .field("type_name", type_name)
                .field("literal", literal)
                .finish(),
        }
    }
}

impl PartialEq for OclValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (OclValue::Boolean(a), OclValue::Boolean(b)) => a == b,
            (OclValue::Integer(a), OclValue::Integer(b)) => a == b,
            (OclValue::Real(a), OclValue::Real(b)) => a == b,
            (OclValue::String(a), OclValue::String(b)) => a == b,
            (OclValue::UnlimitedNatural(a), OclValue::UnlimitedNatural(b)) => a == b,
            (OclValue::Null, OclValue::Null) => true,
            (OclValue::Invalid, OclValue::Invalid) => true,
            (OclValue::Set(a), OclValue::Set(b)) => compare_unordered(a, b),
            (OclValue::OrderedSet(a), OclValue::OrderedSet(b)) => a == b,
            (OclValue::Bag(a), OclValue::Bag(b)) => compare_unordered(a, b),
            (OclValue::Sequence(a), OclValue::Sequence(b)) => a == b,
            (OclValue::Tuple(a), OclValue::Tuple(b)) => a == b,
            (OclValue::Object(a), OclValue::Object(b)) => Arc::ptr_eq(a, b),
            (OclValue::EnumLiteral { type_name: at, literal: al }, OclValue::EnumLiteral { type_name: bt, literal: bl }) => {
                at == bt && al == bl
            }
            _ => false,
        }
    }
}

impl Eq for OclValue {}

impl OclValue {
    /// True when the value is Null or Invalid.
    pub fn is_undefined(&self) -> bool {
        matches!(self, OclValue::Null | OclValue::Invalid)
    }

    /// True when the value is Invalid.
    pub fn is_invalid(&self) -> bool {
        matches!(self, OclValue::Invalid)
    }

    /// True when the value is a collection kind.
    pub fn is_collection(&self) -> bool {
        matches!(
            self,
            OclValue::Set(_) | OclValue::OrderedSet(_) | OclValue::Bag(_) | OclValue::Sequence(_)
        )
    }

    /// Extract a boolean value if the variant matches.
    pub fn as_bool(&self) -> Option<bool> {
        if let OclValue::Boolean(value) = self {
            Some(*value)
        } else {
            None
        }
    }

    /// Borrow the underlying collection elements.
    pub fn as_collection(&self) -> Result<&[OclValue], EvalError> {
        match self {
            OclValue::Set(v)
            | OclValue::OrderedSet(v)
            | OclValue::Bag(v)
            | OclValue::Sequence(v) => Ok(v.as_slice()),
            OclValue::Invalid => Err(EvalError::InvalidOperation("value is invalid".to_string())),
            OclValue::Null => Err(EvalError::InvalidOperation("value is null".to_string())),
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    /// Rebuild a collection with the same kind as `self`.
    pub fn with_elements(&self, elements: Vec<OclValue>) -> OclValue {
        match self {
            OclValue::Set(_) => OclValue::Set(elements),
            OclValue::OrderedSet(_) => OclValue::OrderedSet(elements),
            OclValue::Bag(_) => OclValue::Bag(elements),
            OclValue::Sequence(_) => OclValue::Sequence(elements),
            _ => OclValue::Sequence(elements),
        }
    }

    /// Derive the OCL type for this runtime value.
    pub fn ocl_type(&self) -> OclType {
        match self {
            OclValue::Boolean(_) => OclType::Boolean,
            OclValue::Integer(_) => OclType::Integer,
            OclValue::Real(_) => OclType::Real,
            OclValue::String(_) => OclType::String,
            OclValue::UnlimitedNatural(_) => OclType::UnlimitedNatural,
            OclValue::Null => OclType::OclVoid,
            OclValue::Invalid => OclType::OclInvalid,
            OclValue::Set(_) => OclType::Set(Box::new(OclType::OclAny)),
            OclValue::OrderedSet(_) => OclType::OrderedSet(Box::new(OclType::OclAny)),
            OclValue::Bag(_) => OclType::Bag(Box::new(OclType::OclAny)),
            OclValue::Sequence(_) => OclType::Sequence(Box::new(OclType::OclAny)),
            OclValue::Tuple(parts) => OclType::Tuple(
                parts
                    .iter()
                    .map(|(k, v)| (k.clone(), v.ocl_type()))
                    .collect(),
            ),
            OclValue::Object(obj) => OclType::Classifier(obj.ocl_type_name().to_string()),
            OclValue::EnumLiteral { type_name, .. } => OclType::Classifier(type_name.clone()),
        }
    }

    /// Apply OCL equality semantics and return a Boolean/Null/Invalid.
    pub fn ocl_equals(&self, other: &OclValue) -> OclValue {
        if self.is_invalid() || other.is_invalid() {
            return OclValue::Invalid;
        }

        if matches!(self, OclValue::Null) && matches!(other, OclValue::Null) {
            return OclValue::Boolean(true);
        }
        if matches!(self, OclValue::Null) || matches!(other, OclValue::Null) {
            return OclValue::Boolean(false);
        }

        let result = match (self, other) {
            (OclValue::Boolean(a), OclValue::Boolean(b)) => a == b,
            (OclValue::Integer(a), OclValue::Integer(b)) => a == b,
            (OclValue::Real(a), OclValue::Real(b)) => a == b,
            (OclValue::Integer(a), OclValue::Real(b)) => (*a as f64) == *b,
            (OclValue::Real(a), OclValue::Integer(b)) => *a == (*b as f64),
            (OclValue::String(a), OclValue::String(b)) => a == b,
            (OclValue::UnlimitedNatural(a), OclValue::UnlimitedNatural(b)) => a == b,
            (OclValue::UnlimitedNatural(Some(a)), OclValue::Integer(b)) => (*a as i64) == *b,
            (OclValue::Integer(a), OclValue::UnlimitedNatural(Some(b))) => *a == (*b as i64),
            (OclValue::UnlimitedNatural(Some(a)), OclValue::Real(b)) => (*a as f64) == *b,
            (OclValue::Real(a), OclValue::UnlimitedNatural(Some(b))) => *a == (*b as f64),
            (OclValue::EnumLiteral { type_name: at, literal: al }, OclValue::EnumLiteral { type_name: bt, literal: bl }) => {
                at == bt && al == bl
            }
            (OclValue::Tuple(a), OclValue::Tuple(b)) => a == b,
            (OclValue::Set(a), OclValue::Set(b)) => compare_unordered(a, b),
            (OclValue::Bag(a), OclValue::Bag(b)) => compare_unordered(a, b),
            (OclValue::OrderedSet(a), OclValue::OrderedSet(b)) => a == b,
            (OclValue::Sequence(a), OclValue::Sequence(b)) => a == b,
            (OclValue::Object(a), OclValue::Object(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };

        OclValue::Boolean(result)
    }

    /// Render the runtime type name for this value.
    pub fn type_name(&self) -> String {
        match self {
            OclValue::Boolean(_) => "Boolean".to_string(),
            OclValue::Integer(_) => "Integer".to_string(),
            OclValue::Real(_) => "Real".to_string(),
            OclValue::String(_) => "String".to_string(),
            OclValue::UnlimitedNatural(_) => "UnlimitedNatural".to_string(),
            OclValue::Null => "OclVoid".to_string(),
            OclValue::Invalid => "OclInvalid".to_string(),
            OclValue::Set(_) => "Set".to_string(),
            OclValue::OrderedSet(_) => "OrderedSet".to_string(),
            OclValue::Bag(_) => "Bag".to_string(),
            OclValue::Sequence(_) => "Sequence".to_string(),
            OclValue::Tuple(_) => "Tuple".to_string(),
            OclValue::Object(obj) => obj.ocl_type_name().to_string(),
            OclValue::EnumLiteral { type_name, .. } => type_name.clone(),
        }
    }

    /// Stable string key used for hash-based collection operations.
    pub fn hash_key(&self) -> String {
        match self {
            OclValue::Boolean(v) => format!("Boolean:{v}"),
            OclValue::Integer(v) => format!("Integer:{v}"),
            OclValue::Real(v) => format!("Real:{v}"),
            OclValue::String(v) => format!("String:{v}"),
            OclValue::UnlimitedNatural(Some(v)) => format!("UnlimitedNatural:{v}"),
            OclValue::UnlimitedNatural(None) => "UnlimitedNatural:*".to_string(),
            OclValue::Null => "Null".to_string(),
            OclValue::Invalid => "Invalid".to_string(),
            OclValue::Set(v) => {
                let mut keys: Vec<String> = v.iter().map(|e| e.hash_key()).collect();
                keys.sort();
                format!("Set:{keys:?}")
            }
            OclValue::OrderedSet(v) => format!("OrderedSet:{:?}", v.iter().map(|e| e.hash_key()).collect::<Vec<_>>()),
            OclValue::Bag(v) => {
                let mut keys: Vec<String> = v.iter().map(|e| e.hash_key()).collect();
                keys.sort();
                format!("Bag:{keys:?}")
            }
            OclValue::Sequence(v) => format!("Sequence:{:?}", v.iter().map(|e| e.hash_key()).collect::<Vec<_>>()),
            OclValue::Tuple(v) => {
                let mut keys: Vec<String> = v
                    .iter()
                    .map(|(k, v)| format!("{k}={}", v.hash_key()))
                    .collect();
                keys.sort();
                format!("Tuple:{keys:?}")
            }
            OclValue::Object(obj) => format!("Object:{:p}", Arc::as_ptr(obj)),
            OclValue::EnumLiteral { type_name, literal } => format!("Enum:{type_name}:{literal}"),
        }
    }
}

fn compare_unordered(a: &[OclValue], b: &[OclValue]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut a_keys: Vec<_> = a.iter().map(|v| v.hash_key()).collect();
    let mut b_keys: Vec<_> = b.iter().map(|v| v.hash_key()).collect();
    a_keys.sort();
    b_keys.sort();
    a_keys == b_keys
}
