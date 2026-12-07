// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use crate::ast::Span;
use thiserror::Error;

/// Errors produced during parsing.
///
/// ```rust
/// use ocl::{ParseError, Span};
///
/// let err = ParseError::syntax("bad token", Some(Span::new(0, 1)));
/// assert!(matches!(err, ParseError::Syntax { .. }));
/// ```
#[derive(Debug, Error)]
pub enum ParseError {
    /// tree-sitter parser sources are missing.
    #[error("tree-sitter parser is not available: {0}")]
    ParserUnavailable(String),
    /// Syntax error with optional span.
    #[error("parse error: {message}")]
    Syntax { message: String, span: Option<Span> },
    /// Grammar construct is parsed but not supported.
    #[error("unsupported syntax: {0}")]
    Unsupported(String),
}

impl ParseError {
    /// Create a syntax error with an optional source span.
    pub fn syntax(message: impl Into<String>, span: Option<Span>) -> Self {
        Self::Syntax {
            message: message.into(),
            span,
        }
    }
}

/// Errors produced during evaluation.
///
/// ```rust
/// use ocl::EvalError;
///
/// let err = EvalError::type_mismatch("Integer", "String");
/// assert!(matches!(err, EvalError::TypeMismatch { .. }));
/// ```
#[derive(Debug, Error)]
pub enum EvalError {
    /// Requested variable is not bound.
    #[error("undefined variable: {0}")]
    UndefinedVariable(String),
    /// `self` value is not available in the evaluation context.
    #[error("missing self value")]
    MissingSelf,
    /// Result has a different type than expected.
    #[error("type mismatch: expected {expected}, got {actual}")]
    TypeMismatch { expected: String, actual: String },
    /// Operation cannot be applied to the given value(s).
    #[error("invalid operation: {0}")]
    InvalidOperation(String),
    /// Iterator expression is missing a variable binding.
    #[error("missing iterator variable")]
    MissingIteratorVariable,
    /// Operation is not implemented.
    #[error("unsupported operation: {0}")]
    Unsupported(String),
    /// Evaluation exceeded a configured runtime safety limit (steps, deadline, collection/string size).
    #[error("evaluation budget exceeded: {0}")]
    BudgetExceeded(String),
}

impl EvalError {
    /// Build a type mismatch error with expected/actual labels.
    pub fn type_mismatch(expected: impl Into<String>, actual: impl Into<String>) -> Self {
        Self::TypeMismatch {
            expected: expected.into(),
            actual: actual.into(),
        }
    }
}

/// Top-level error wrapper for parsing and evaluation.
///
/// ```rust
/// use ocl::{EvalError, OclError};
///
/// let err: OclError = EvalError::MissingSelf.into();
/// assert!(matches!(err, OclError::Eval(_)));
/// ```
#[derive(Debug, Error)]
pub enum OclError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    Eval(#[from] EvalError),
}