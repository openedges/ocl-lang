use crate::ast::Span;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("tree-sitter parser is not available: {0}")]
    ParserUnavailable(String),
    #[error("parse error: {message}")]
    Syntax {
        message: String,
        span: Option<Span>,
    },
    #[error("unsupported syntax: {0}")]
    Unsupported(String),
}

impl ParseError {
    pub fn syntax(message: impl Into<String>, span: Option<Span>) -> Self {
        Self::Syntax {
            message: message.into(),
            span,
        }
    }
}

#[derive(Debug, Error)]
pub enum EvalError {
    #[error("undefined variable: {0}")]
    UndefinedVariable(String),
    #[error("missing self value")]
    MissingSelf,
    #[error("type mismatch: expected {expected}, got {actual}")]
    TypeMismatch { expected: String, actual: String },
    #[error("invalid operation: {0}")]
    InvalidOperation(String),
    #[error("missing iterator variable")]
    MissingIteratorVariable,
    #[error("unsupported operation: {0}")]
    Unsupported(String),
}

impl EvalError {
    pub fn type_mismatch(expected: impl Into<String>, actual: impl Into<String>) -> Self {
        Self::TypeMismatch {
            expected: expected.into(),
            actual: actual.into(),
        }
    }
}

#[derive(Debug, Error)]
pub enum OclError {
    #[error(transparent)]
    Parse(#[from] ParseError),
    #[error(transparent)]
    Eval(#[from] EvalError),
}
