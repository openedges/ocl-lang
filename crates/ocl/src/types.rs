// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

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
    /// `UnlimitedNatural` type (`*` represents infinity).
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
    /// `OrderedSet` type with element type.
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
    #[must_use]
    pub fn conforms_to_basic(&self, other: &Self) -> bool {
        match (self, other) {
            (_, Self::OclAny) => true,
            (Self::OclVoid, Self::OclInvalid) => false,
            (Self::OclVoid, _) => true,
            (Self::Integer, Self::Real) => true,
            (Self::UnlimitedNatural, Self::Integer) => true,
            (Self::UnlimitedNatural, Self::Real) => true,
            (Self::Set(e1), Self::Collection(e2)) => e1.conforms_to_basic(e2),
            (Self::Bag(e1), Self::Collection(e2)) => e1.conforms_to_basic(e2),
            (Self::Sequence(e1), Self::Collection(e2)) => e1.conforms_to_basic(e2),
            (Self::OrderedSet(e1), Self::Collection(e2)) => e1.conforms_to_basic(e2),
            (a, b) if a == b => true,
            _ => false,
        }
    }

    /// Render a human-readable OCL type name.
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Boolean => "Boolean".to_string(),
            Self::Integer => "Integer".to_string(),
            Self::Real => "Real".to_string(),
            Self::String => "String".to_string(),
            Self::UnlimitedNatural => "UnlimitedNatural".to_string(),
            Self::OclAny => "OclAny".to_string(),
            Self::OclVoid => "OclVoid".to_string(),
            Self::OclInvalid => "OclInvalid".to_string(),
            Self::Collection(element) => format!("Collection({})", element.name()),
            Self::Set(element) => format!("Set({})", element.name()),
            Self::OrderedSet(element) => format!("OrderedSet({})", element.name()),
            Self::Bag(element) => format!("Bag({})", element.name()),
            Self::Sequence(element) => format!("Sequence({})", element.name()),
            Self::Tuple(parts) => {
                let parts = parts
                    .iter()
                    .map(|(name, ty)| format!("{name}:{}", ty.name()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("Tuple({parts})")
            }
            Self::Classifier(name) => name.clone(),
            Self::Operation {
                params,
                return_type,
            } => {
                let params = params.iter().map(Self::name).collect::<Vec<_>>().join(", ");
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
    /// `UnlimitedNatural` runtime value (`None` represents `*`).
    UnlimitedNatural(Option<u64>),
    /// Null value (`OclVoid`).
    Null,
    /// Invalid value (`OclInvalid`).
    Invalid,
    /// Set value (unordered, unique).
    Set(Vec<OclValue>),
    /// `OrderedSet` value (ordered, unique).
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
            Self::Boolean(v) => f.debug_tuple("Boolean").field(v).finish(),
            Self::Integer(v) => f.debug_tuple("Integer").field(v).finish(),
            Self::Real(v) => f.debug_tuple("Real").field(v).finish(),
            Self::String(v) => f.debug_tuple("String").field(v).finish(),
            Self::UnlimitedNatural(v) => f.debug_tuple("UnlimitedNatural").field(v).finish(),
            Self::Null => write!(f, "Null"),
            Self::Invalid => write!(f, "Invalid"),
            Self::Set(v) => f.debug_tuple("Set").field(v).finish(),
            Self::OrderedSet(v) => f.debug_tuple("OrderedSet").field(v).finish(),
            Self::Bag(v) => f.debug_tuple("Bag").field(v).finish(),
            Self::Sequence(v) => f.debug_tuple("Sequence").field(v).finish(),
            Self::Tuple(v) => f.debug_tuple("Tuple").field(v).finish(),
            Self::Object(_) => write!(f, "Object(<dyn OclBindable>)"),
            Self::EnumLiteral { type_name, literal } => f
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
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Real(a), Self::Real(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::UnlimitedNatural(a), Self::UnlimitedNatural(b)) => a == b,
            (Self::Null, Self::Null) => true,
            (Self::Invalid, Self::Invalid) => true,
            (Self::Set(a), Self::Set(b)) => compare_unordered(a, b),
            (Self::OrderedSet(a), Self::OrderedSet(b)) => a == b,
            (Self::Bag(a), Self::Bag(b)) => compare_unordered(a, b),
            (Self::Sequence(a), Self::Sequence(b)) => a == b,
            (Self::Tuple(a), Self::Tuple(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => Arc::ptr_eq(a, b),
            (
                Self::EnumLiteral {
                    type_name: at,
                    literal: al,
                },
                Self::EnumLiteral {
                    type_name: bt,
                    literal: bl,
                },
            ) => at == bt && al == bl,
            _ => false,
        }
    }
}

impl Eq for OclValue {}

impl OclValue {
    /// True when the value is Null or Invalid.
    #[must_use]
    pub const fn is_undefined(&self) -> bool {
        matches!(self, Self::Null | Self::Invalid)
    }

    /// True when the value is Invalid.
    #[must_use]
    pub const fn is_invalid(&self) -> bool {
        matches!(self, Self::Invalid)
    }

    /// True when the value is a collection kind.
    #[must_use]
    pub const fn is_collection(&self) -> bool {
        matches!(
            self,
            Self::Set(_) | Self::OrderedSet(_) | Self::Bag(_) | Self::Sequence(_)
        )
    }

    /// Extract a boolean value if the variant matches.
    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        if let Self::Boolean(value) = self {
            Some(*value)
        } else {
            None
        }
    }

    /// Borrow the underlying collection elements.
    pub fn as_collection(&self) -> Result<&[Self], EvalError> {
        match self {
            Self::Set(v) | Self::OrderedSet(v) | Self::Bag(v) | Self::Sequence(v) => {
                Ok(v.as_slice())
            }
            Self::Invalid => Err(EvalError::InvalidOperation("value is invalid".to_string())),
            Self::Null => Err(EvalError::InvalidOperation("value is null".to_string())),
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    /// Rebuild a collection with the same kind as `self`.
    #[must_use]
    pub const fn with_elements(&self, elements: Vec<Self>) -> Self {
        match self {
            Self::Set(_) => Self::Set(elements),
            Self::OrderedSet(_) => Self::OrderedSet(elements),
            Self::Bag(_) => Self::Bag(elements),
            Self::Sequence(_) => Self::Sequence(elements),
            _ => Self::Sequence(elements),
        }
    }

    /// Derive the OCL type for this runtime value.
    #[must_use]
    pub fn ocl_type(&self) -> OclType {
        match self {
            Self::Boolean(_) => OclType::Boolean,
            Self::Integer(_) => OclType::Integer,
            Self::Real(_) => OclType::Real,
            Self::String(_) => OclType::String,
            Self::UnlimitedNatural(_) => OclType::UnlimitedNatural,
            Self::Null => OclType::OclVoid,
            Self::Invalid => OclType::OclInvalid,
            Self::Set(_) => OclType::Set(Box::new(OclType::OclAny)),
            Self::OrderedSet(_) => OclType::OrderedSet(Box::new(OclType::OclAny)),
            Self::Bag(_) => OclType::Bag(Box::new(OclType::OclAny)),
            Self::Sequence(_) => OclType::Sequence(Box::new(OclType::OclAny)),
            Self::Tuple(parts) => OclType::Tuple(
                parts
                    .iter()
                    .map(|(k, v)| (k.clone(), v.ocl_type()))
                    .collect(),
            ),
            Self::Object(obj) => OclType::Classifier(obj.ocl_type_name().to_string()),
            Self::EnumLiteral { type_name, .. } => OclType::Classifier(type_name.clone()),
        }
    }

    /// Apply OCL equality semantics and return a Boolean/Null/Invalid.
    #[must_use]
    pub fn ocl_equals(&self, other: &Self) -> Self {
        if self.is_invalid() || other.is_invalid() {
            return Self::Invalid;
        }

        if matches!(self, Self::Null) && matches!(other, Self::Null) {
            return Self::Boolean(true);
        }
        if matches!(self, Self::Null) || matches!(other, Self::Null) {
            return Self::Boolean(false);
        }

        let result = match (self, other) {
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Real(a), Self::Real(b)) => a == b,
            (Self::Integer(a), Self::Real(b)) => (*a as f64) == *b,
            (Self::Real(a), Self::Integer(b)) => *a == (*b as f64),
            (Self::String(a), Self::String(b)) => a == b,
            (Self::UnlimitedNatural(a), Self::UnlimitedNatural(b)) => a == b,
            (Self::UnlimitedNatural(Some(a)), Self::Integer(b)) => (*a as i64) == *b,
            (Self::Integer(a), Self::UnlimitedNatural(Some(b))) => *a == (*b as i64),
            (Self::UnlimitedNatural(Some(a)), Self::Real(b)) => (*a as f64) == *b,
            (Self::Real(a), Self::UnlimitedNatural(Some(b))) => *a == (*b as f64),
            (
                Self::EnumLiteral {
                    type_name: at,
                    literal: al,
                },
                Self::EnumLiteral {
                    type_name: bt,
                    literal: bl,
                },
            ) => at == bt && al == bl,
            (Self::Tuple(a), Self::Tuple(b)) => a == b,
            (Self::Set(a), Self::Set(b)) => compare_unordered(a, b),
            (Self::Bag(a), Self::Bag(b)) => compare_unordered(a, b),
            (Self::OrderedSet(a), Self::OrderedSet(b)) => a == b,
            (Self::Sequence(a), Self::Sequence(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };

        Self::Boolean(result)
    }

    /// Render the runtime type name for this value.
    #[must_use]
    pub fn type_name(&self) -> String {
        match self {
            Self::Boolean(_) => "Boolean".to_string(),
            Self::Integer(_) => "Integer".to_string(),
            Self::Real(_) => "Real".to_string(),
            Self::String(_) => "String".to_string(),
            Self::UnlimitedNatural(_) => "UnlimitedNatural".to_string(),
            Self::Null => "OclVoid".to_string(),
            Self::Invalid => "OclInvalid".to_string(),
            Self::Set(_) => "Set".to_string(),
            Self::OrderedSet(_) => "OrderedSet".to_string(),
            Self::Bag(_) => "Bag".to_string(),
            Self::Sequence(_) => "Sequence".to_string(),
            Self::Tuple(_) => "Tuple".to_string(),
            Self::Object(obj) => obj.ocl_type_name().to_string(),
            Self::EnumLiteral { type_name, .. } => type_name.clone(),
        }
    }

    /// Stable string key used for hash-based collection operations.
    #[must_use]
    pub fn hash_key(&self) -> String {
        match self {
            Self::Boolean(v) => format!("Boolean:{v}"),
            Self::Integer(v) => format!("Integer:{v}"),
            Self::Real(v) => format!("Real:{v}"),
            Self::String(v) => format!("String:{v}"),
            Self::UnlimitedNatural(Some(v)) => format!("UnlimitedNatural:{v}"),
            Self::UnlimitedNatural(None) => "UnlimitedNatural:*".to_string(),
            Self::Null => "Null".to_string(),
            Self::Invalid => "Invalid".to_string(),
            Self::Set(v) => {
                let mut keys: Vec<String> = v.iter().map(Self::hash_key).collect();
                keys.sort();
                format!("Set:{keys:?}")
            }
            Self::OrderedSet(v) => format!(
                "OrderedSet:{:?}",
                v.iter().map(Self::hash_key).collect::<Vec<_>>()
            ),
            Self::Bag(v) => {
                let mut keys: Vec<String> = v.iter().map(Self::hash_key).collect();
                keys.sort();
                format!("Bag:{keys:?}")
            }
            Self::Sequence(v) => format!(
                "Sequence:{:?}",
                v.iter().map(Self::hash_key).collect::<Vec<_>>()
            ),
            Self::Tuple(v) => {
                let mut keys: Vec<String> = v
                    .iter()
                    .map(|(k, v)| format!("{k}={}", v.hash_key()))
                    .collect();
                keys.sort();
                format!("Tuple:{keys:?}")
            }
            Self::Object(obj) => format!("Object:{:p}", Arc::as_ptr(obj)),
            Self::EnumLiteral { type_name, literal } => format!("Enum:{type_name}:{literal}"),
        }
    }
}

fn compare_unordered(a: &[OclValue], b: &[OclValue]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut a_keys: Vec<_> = a.iter().map(OclValue::hash_key).collect();
    let mut b_keys: Vec<_> = b.iter().map(OclValue::hash_key).collect();
    a_keys.sort();
    b_keys.sort();
    a_keys == b_keys
}