// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use crate::ast::OclExpr;
use crate::environment::Environment;
use crate::environment::EvalContext;
use crate::error::EvalError;
use crate::eval::Evaluator;
use crate::metamodel::Metamodel;
use crate::metamodel::OclBindable;
use crate::types::OclValue;

/// Prepared query with an environment and evaluation bindings.
///
/// ```rust
/// use ocl::{Metamodel, Ocl, OclBindable, OclValue};
///
/// struct EmptyMetamodel;
///
/// impl Metamodel for EmptyMetamodel {
///     type Classifier = String;
///     type Operation = String;
///     type Property = String;
///
///     fn get_classifier(&self, name: &str) -> Option<Self::Classifier> {
///         Some(name.to_string())
///     }
///     fn get_properties(&self, _classifier: &Self::Classifier) -> Vec<Self::Property> {
///         Vec::new()
///     }
///     fn get_operations(&self, _classifier: &Self::Classifier) -> Vec<Self::Operation> {
///         Vec::new()
///     }
///     fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool {
///         subtype == supertype
///     }
///     fn property_type(&self, _property: &Self::Property) -> Self::Classifier {
///         "OclAny".to_string()
///     }
///     fn operation_return_type(&self, _operation: &Self::Operation) -> Self::Classifier {
///         "OclAny".to_string()
///     }
/// }
///
/// struct EmptyContext;
///
/// impl OclBindable for EmptyContext {
///     fn to_ocl_value(&self) -> OclValue {
///         OclValue::Null
///     }
///     fn get_property(&self, _name: &str) -> Option<OclValue> {
///         None
///     }
///     fn ocl_type_name(&self) -> &str {
///         "OclVoid"
///     }
/// }
///
/// let ocl = Ocl::new(EmptyMetamodel);
/// let query = ocl.create_query_from_str("1 + 2").unwrap();
/// let result = query.evaluate(&EmptyContext).unwrap();
/// assert!(matches!(result, OclValue::Integer(3)));
/// ```
pub struct Query<M: Metamodel> {
    /// Parse-time environment used during evaluation.
    pub(crate) env: Environment<M>,
    /// Parsed expression to evaluate.
    pub(crate) expression: OclExpr,
    /// Evaluation bindings used for `self` and local variables.
    pub(crate) eval_env: EvalContext,
}

impl<M: Metamodel> Query<M> {
    /// Access the evaluation bindings used for subsequent calls.
    ///
    /// ```rust
    /// use ocl::{Metamodel, Ocl, OclBindable, OclValue};
    ///
    /// struct EmptyMetamodel;
    ///
    /// impl Metamodel for EmptyMetamodel {
    ///     type Classifier = String;
    ///     type Operation = String;
    ///     type Property = String;
    ///
    ///     fn get_classifier(&self, name: &str) -> Option<Self::Classifier> {
    ///         Some(name.to_string())
    ///     }
    ///     fn get_properties(&self, _classifier: &Self::Classifier) -> Vec<Self::Property> {
    ///         Vec::new()
    ///     }
    ///     fn get_operations(&self, _classifier: &Self::Classifier) -> Vec<Self::Operation> {
    ///         Vec::new()
    ///     }
    ///     fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool {
    ///         subtype == supertype
    ///     }
    ///     fn property_type(&self, _property: &Self::Property) -> Self::Classifier {
    ///         "OclAny".to_string()
    ///     }
    ///     fn operation_return_type(&self, _operation: &Self::Operation) -> Self::Classifier {
    ///         "OclAny".to_string()
    ///     }
    /// }
    ///
    /// struct EmptyContext;
    ///
    /// impl OclBindable for EmptyContext {
    ///     fn to_ocl_value(&self) -> OclValue {
    ///         OclValue::Null
    ///     }
    ///     fn get_property(&self, _name: &str) -> Option<OclValue> {
    ///         None
    ///     }
    ///     fn ocl_type_name(&self) -> &str {
    ///         "OclVoid"
    ///     }
    /// }
    ///
    /// let ocl = Ocl::new(EmptyMetamodel);
    /// let mut query = ocl.create_query_from_str("x + 1").unwrap();
    /// query.evaluation_environment().add("x", OclValue::Integer(41));
    ///
    /// let result = query.evaluate(&EmptyContext).unwrap();
    /// assert!(matches!(result, OclValue::Integer(42)));
    /// ```
    pub const fn evaluation_environment(&mut self) -> &mut EvalContext {
        &mut self.eval_env
    }

    /// Evaluate the query for a single context object.
    pub fn evaluate<T: OclBindable>(&self, obj: &T) -> Result<OclValue, EvalError> {
        let mut ctx = self.eval_env.clone();
        ctx.set_self(obj.to_ocl_value());
        Evaluator::new(&self.env).evaluate(&self.expression, &mut ctx)
    }

    /// Evaluate the query for a single context object with runtime safety limits.
    pub fn evaluate_with_limits<T: OclBindable>(
        &self,
        obj: &T,
        limits: &crate::eval::EvalLimits,
    ) -> Result<OclValue, EvalError> {
        let mut ctx = self.eval_env.clone();
        ctx.set_self(obj.to_ocl_value());
        Evaluator::with_limits(&self.env, limits.clone()).evaluate(&self.expression, &mut ctx)
    }

    /// Evaluate the query with runtime safety limits and expect a boolean result.
    pub fn check_with_limits<T: OclBindable>(
        &self,
        obj: &T,
        limits: &crate::eval::EvalLimits,
    ) -> Result<bool, EvalError> {
        match self.evaluate_with_limits(obj, limits)? {
            OclValue::Boolean(value) => Ok(value),
            other => Err(EvalError::type_mismatch("Boolean", other.type_name())),
        }
    }

    /// Evaluate the query across multiple context objects.
    pub fn evaluate_all<T: OclBindable>(&self, objects: &[T]) -> Result<Vec<OclValue>, EvalError> {
        let mut results = Vec::with_capacity(objects.len());
        for obj in objects {
            results.push(self.evaluate(obj)?);
        }
        Ok(results)
    }

    /// Evaluate the query and expect a boolean result.
    pub fn check<T: OclBindable>(&self, obj: &T) -> Result<bool, EvalError> {
        match self.evaluate(obj)? {
            OclValue::Boolean(value) => Ok(value),
            other => Err(EvalError::type_mismatch("Boolean", other.type_name())),
        }
    }

    /// Evaluate the query across all objects and return false on the first failure.
    pub fn check_all<T: OclBindable>(&self, objects: &[T]) -> Result<bool, EvalError> {
        for obj in objects {
            if !self.check(obj)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Select objects where the query evaluates to true.
    pub fn select<'a, T: OclBindable>(&self, objects: &'a [T]) -> Result<Vec<&'a T>, EvalError> {
        let mut selected = Vec::new();
        for obj in objects {
            if self.check(obj)? {
                selected.push(obj);
            }
        }
        Ok(selected)
    }

    /// Reject objects where the query evaluates to true.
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