//! Boolean helper operations for `OclValue`.
//!
//! ```rust
//! use ocl::OclValue;
//!
//! let value = OclValue::Boolean(true);
//! let negated = value.not().unwrap();
//! assert!(matches!(negated, OclValue::Boolean(false)));
//! ```

use crate::error::EvalError;
use crate::types::OclValue;

impl OclValue {
    /// Return the boolean negation.
    ///
    /// ```rust
    /// use ocl::OclValue;
    ///
    /// let value = OclValue::Boolean(true);
    /// let negated = value.not().unwrap();
    /// assert!(matches!(negated, OclValue::Boolean(false)));
    /// ```
    pub fn not(&self) -> Result<Self, EvalError> {
        match self {
            Self::Boolean(value) => Ok(Self::Boolean(!value)),
            Self::Invalid => Ok(Self::Invalid),
            Self::Null => Ok(Self::Null),
            _ => Err(EvalError::type_mismatch("Boolean", self.type_name())),
        }
    }
}
