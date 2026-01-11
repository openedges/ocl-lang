use crate::ast::OclExpr;
use crate::environment::EvalContext;
use crate::error::EvalError;
use crate::environment::Environment;
use crate::eval::Evaluator;
use crate::metamodel::Metamodel;
use crate::metamodel::OclBindable;
use crate::types::OclValue;

pub struct Query<M: Metamodel> {
    pub(crate) env: Environment<M>,
    pub(crate) expression: OclExpr,
    pub(crate) eval_env: EvalContext,
}

impl<M: Metamodel> Query<M> {
    pub fn evaluation_environment(&mut self) -> &mut EvalContext {
        &mut self.eval_env
    }

    pub fn evaluate<T: OclBindable>(&self, obj: &T) -> Result<OclValue, EvalError> {
        let mut ctx = self.eval_env.clone();
        ctx.set_self(obj.to_ocl_value());
        Evaluator::new(&self.env).evaluate(&self.expression, &mut ctx)
    }

    pub fn evaluate_all<T: OclBindable>(
        &self,
        objects: &[T],
    ) -> Result<Vec<OclValue>, EvalError> {
        let mut results = Vec::with_capacity(objects.len());
        for obj in objects {
            results.push(self.evaluate(obj)?);
        }
        Ok(results)
    }

    pub fn check<T: OclBindable>(&self, obj: &T) -> Result<bool, EvalError> {
        match self.evaluate(obj)? {
            OclValue::Boolean(value) => Ok(value),
            other => Err(EvalError::type_mismatch("Boolean", other.type_name())),
        }
    }

    pub fn check_all<T: OclBindable>(&self, objects: &[T]) -> Result<bool, EvalError> {
        for obj in objects {
            if !self.check(obj)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn select<'a, T: OclBindable>(&self, objects: &'a [T]) -> Result<Vec<&'a T>, EvalError> {
        let mut selected = Vec::new();
        for obj in objects {
            if self.check(obj)? {
                selected.push(obj);
            }
        }
        Ok(selected)
    }

    pub fn reject<'a, T: OclBindable>(&self, objects: &'a [T]) -> Result<Vec<&'a T>, EvalError> {
        let mut rejected = Vec::new();
        for obj in objects {
            if !self.check(obj)? {
                rejected.push(obj);
            }
        }
        Ok(rejected)
    }
}
