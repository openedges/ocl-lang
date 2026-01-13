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
    pub fn not(&self) -> Result<OclValue, EvalError> {
        match self {
            OclValue::Boolean(value) => Ok(OclValue::Boolean(!value)),
            OclValue::Invalid => Ok(OclValue::Invalid),
            OclValue::Null => Ok(OclValue::Null),
            _ => Err(EvalError::type_mismatch("Boolean", self.type_name())),
        }
    }
}
