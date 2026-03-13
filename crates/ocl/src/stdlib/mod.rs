// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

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