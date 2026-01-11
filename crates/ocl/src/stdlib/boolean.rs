use crate::error::EvalError;
use crate::types::OclValue;

impl OclValue {
    pub fn not(&self) -> Result<OclValue, EvalError> {
        match self {
            OclValue::Boolean(value) => Ok(OclValue::Boolean(!value)),
            OclValue::Invalid => Ok(OclValue::Invalid),
            OclValue::Null => Ok(OclValue::Null),
            _ => Err(EvalError::type_mismatch("Boolean", self.type_name())),
        }
    }
}
