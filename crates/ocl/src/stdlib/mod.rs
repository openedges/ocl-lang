//! Standard library helpers for OCL values.
//!
//! ```rust
//! use ocl::OclValue;
//!
//! let values = OclValue::Sequence(vec![OclValue::Integer(1), OclValue::Integer(2)]);
//! let size = values.size().unwrap();
//! assert!(matches!(size, OclValue::Integer(2)));
//!
//! let flag = OclValue::Boolean(false);
//! let negated = flag.not().unwrap();
//! assert!(matches!(negated, OclValue::Boolean(true)));
//! ```

/// Boolean operations for OCL values.
pub mod boolean;
/// Collection operations for OCL values.
pub mod collection;
