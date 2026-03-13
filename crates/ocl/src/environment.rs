// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use std::collections::HashMap;
use std::sync::Arc;

use crate::ast::{OclExpr, TypeExpr};
use crate::metamodel::Metamodel;
use crate::types::{OclType, OclValue};

/// Parse-time environment holding metamodel, variables, and definitions.
///
/// ```rust
/// use ocl::{Environment, Metamodel};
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
/// let mut env = Environment::new(EmptyMetamodel);
/// env.add_variable("x", "Integer".to_string());
/// assert_eq!(env.lookup_variable("x").unwrap(), "Integer");
/// ```
pub struct Environment<M: Metamodel> {
    metamodel: Arc<M>,
    parent: Option<Arc<Environment<M>>>,
    variables: HashMap<String, M::Classifier>,
    operations: HashMap<String, Vec<OperationDef<M>>>,
    attributes: HashMap<String, Vec<AttributeDef<M>>>,
}

impl<M: Metamodel> Clone for Environment<M> {
    fn clone(&self) -> Self {
        Self {
            metamodel: Arc::clone(&self.metamodel),
            parent: self.parent.clone(),
            variables: self.variables.clone(),
            operations: self.operations.clone(),
            attributes: self.attributes.clone(),
        }
    }
}

impl<M: Metamodel> Environment<M> {
    /// Create a new root environment from a metamodel adapter.
    pub fn new(metamodel: M) -> Self {
        Self {
            metamodel: Arc::new(metamodel),
            parent: None,
            variables: HashMap::new(),
            operations: HashMap::new(),
            attributes: HashMap::new(),
        }
    }

    /// Create a child environment that inherits from this one.
    #[must_use]
    pub fn child(&self) -> Self {
        Self {
            metamodel: Arc::clone(&self.metamodel),
            parent: Some(Arc::new(self.clone())),
            variables: HashMap::new(),
            operations: HashMap::new(),
            attributes: HashMap::new(),
        }
    }

    /// Bind a variable name to a classifier type for parsing.
    pub fn add_variable(&mut self, name: &str, type_: M::Classifier) {
        self.variables.insert(name.to_string(), type_);
    }

    /// Resolve a variable type from this environment or its parents.
    #[must_use]
    pub fn lookup_variable(&self, name: &str) -> Option<&M::Classifier> {
        if let Some(value) = self.variables.get(name) {
            return Some(value);
        }
        if let Some(parent) = &self.parent {
            return parent.lookup_variable(name);
        }
        None
    }

    /// Register an operation definition for evaluation.
    pub fn add_operation(&mut self, op: OperationDef<M>) {
        self.operations.entry(op.name.clone()).or_default().push(op);
    }

    /// Lookup the first operation definition with the given name.
    #[must_use]
    pub fn lookup_operation(&self, name: &str) -> Option<&OperationDef<M>> {
        if let Some(values) = self.operations.get(name) {
            if let Some(value) = values.first() {
                return Some(value);
            }
        }
        if let Some(parent) = &self.parent {
            return parent.lookup_operation(name);
        }
        None
    }

    /// Register an attribute definition for evaluation.
    pub fn add_attribute(&mut self, attr: AttributeDef<M>) {
        self.attributes
            .entry(attr.name.clone())
            .or_default()
            .push(attr);
    }

    /// Lookup the first attribute definition with the given name.
    #[must_use]
    pub fn lookup_attribute(&self, name: &str) -> Option<&AttributeDef<M>> {
        if let Some(values) = self.attributes.get(name) {
            if let Some(value) = values.first() {
                return Some(value);
            }
        }
        if let Some(parent) = &self.parent {
            return parent.lookup_attribute(name);
        }
        None
    }

    pub(crate) fn collect_operations<'a>(&'a self, name: &str, out: &mut Vec<&'a OperationDef<M>>) {
        if let Some(values) = self.operations.get(name) {
            out.extend(values.iter());
        }
        if let Some(parent) = &self.parent {
            parent.collect_operations(name, out);
        }
    }

    pub(crate) fn collect_attributes<'a>(&'a self, name: &str, out: &mut Vec<&'a AttributeDef<M>>) {
        if let Some(values) = self.attributes.get(name) {
            out.extend(values.iter());
        }
        if let Some(parent) = &self.parent {
            parent.collect_attributes(name, out);
        }
    }

    /// Access the underlying metamodel adapter.
    #[must_use]
    pub fn metamodel(&self) -> &M {
        &self.metamodel
    }
}

/// Owner metadata for operation/attribute definitions.
pub enum DefinitionOwner<M: Metamodel> {
    /// Owner specified as a parsed type expression.
    TypeExpr(TypeExpr),
    /// Owner specified as a concrete metamodel classifier.
    Classifier(M::Classifier),
}

/// Parsed operation definition (signature + body).
pub struct OperationDef<M: Metamodel> {
    /// Operation name.
    pub name: String,
    /// Optional owner context for resolution.
    pub owner: Option<DefinitionOwner<M>>,
    /// Operation parameter metadata.
    pub params: Vec<ParamDef>,
    /// Optional declared return type.
    pub return_type: Option<TypeExpr>,
    /// Parsed operation body expression.
    pub body: OclExpr,
}

/// Parsed attribute definition (name + body).
pub struct AttributeDef<M: Metamodel> {
    /// Attribute name.
    pub name: String,
    /// Optional owner context for resolution.
    pub owner: Option<DefinitionOwner<M>>,
    /// Optional declared attribute type.
    pub type_expr: Option<TypeExpr>,
    /// Parsed attribute body expression.
    pub body: OclExpr,
}

impl<M: Metamodel> Clone for DefinitionOwner<M> {
    fn clone(&self) -> Self {
        match self {
            Self::TypeExpr(expr) => Self::TypeExpr(expr.clone()),
            Self::Classifier(classifier) => Self::Classifier(classifier.clone()),
        }
    }
}

impl<M: Metamodel> Clone for OperationDef<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            owner: self.owner.clone(),
            params: self.params.clone(),
            return_type: self.return_type.clone(),
            body: self.body.clone(),
        }
    }
}

impl<M: Metamodel> Clone for AttributeDef<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            owner: self.owner.clone(),
            type_expr: self.type_expr.clone(),
            body: self.body.clone(),
        }
    }
}

/// Parsed parameter signature metadata.
#[derive(Clone, Debug)]
pub struct ParamDef {
    /// Parameter name.
    pub name: String,
    /// Optional declared parameter type.
    pub type_expr: Option<TypeExpr>,
}

/// Runtime evaluation bindings (self, locals, optional type hints).
///
/// ```rust
/// use ocl::{EvalContext, OclType, OclValue};
///
/// let mut ctx = EvalContext::new();
/// ctx.set_self(OclValue::Integer(1));
/// ctx.add("x", OclValue::Integer(2));
/// ctx.add_typed("y", OclValue::Real(3.5), OclType::Real);
///
/// assert_eq!(ctx.get("x"), Some(&OclValue::Integer(2)));
/// assert_eq!(ctx.get_type("y"), Some(&OclType::Real));
/// ```
#[derive(Clone, Default)]
pub struct EvalContext {
    variables: HashMap<String, OclValue>,
    self_value: Option<OclValue>,
    variable_types: HashMap<String, OclType>,
}

impl EvalContext {
    /// Create an empty evaluation context.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the implicit `self` value for evaluation.
    pub fn set_self(&mut self, value: OclValue) {
        self.self_value = Some(value);
    }

    /// Temporarily replace `self` for the duration of the callback.
    pub fn with_self<F, R>(&mut self, value: OclValue, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        let previous = self.self_value.replace(value);
        let result = f(self);
        self.self_value = previous;
        result
    }

    /// Fetch the current `self` value, if any.
    #[must_use]
    pub const fn get_self(&self) -> Option<&OclValue> {
        self.self_value.as_ref()
    }

    /// Add a variable binding.
    pub fn add(&mut self, name: &str, value: OclValue) {
        self.variables.insert(name.to_string(), value);
    }

    /// Insert or replace a variable binding.
    pub fn replace(&mut self, name: &str, value: OclValue) {
        self.variables.insert(name.to_string(), value);
    }

    /// Remove a variable binding and any stored type hint.
    pub fn remove(&mut self, name: &str) {
        self.variables.remove(name);
        self.variable_types.remove(name);
    }

    /// Fetch a variable binding by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&OclValue> {
        self.variables.get(name)
    }

    /// Add a variable binding with an explicit type hint.
    pub fn add_typed(&mut self, name: &str, value: OclValue, type_: OclType) {
        self.variables.insert(name.to_string(), value);
        self.variable_types.insert(name.to_string(), type_);
    }

    /// Insert or replace a binding and its type hint.
    pub fn replace_typed(&mut self, name: &str, value: OclValue, type_: OclType) {
        self.variables.insert(name.to_string(), value);
        self.variable_types.insert(name.to_string(), type_);
    }

    /// Fetch a stored type hint for a variable.
    #[must_use]
    pub fn get_type(&self, name: &str) -> Option<&OclType> {
        self.variable_types.get(name)
    }

    /// Remove a stored type hint.
    pub fn remove_type(&mut self, name: &str) {
        self.variable_types.remove(name);
    }

    /// Temporarily bind a value for the duration of the callback.
    pub fn with_binding<F, R>(&mut self, name: &str, value: OclValue, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        let previous = self.variables.insert(name.to_string(), value);
        let result = f(self);
        match previous {
            Some(value) => {
                self.variables.insert(name.to_string(), value);
            }
            None => {
                self.variables.remove(name);
            }
        }
        result
    }

    /// Temporarily bind a value with an optional type hint for the callback.
    pub fn with_binding_typed<F, R>(
        &mut self,
        name: &str,
        value: OclValue,
        type_: Option<OclType>,
        f: F,
    ) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        let prev_value = self.variables.insert(name.to_string(), value);
        let prev_type = self.variable_types.remove(name);
        if let Some(ty) = type_ {
            self.variable_types.insert(name.to_string(), ty);
        }

        let result = f(self);

        match prev_value {
            Some(value) => {
                self.variables.insert(name.to_string(), value);
            }
            None => {
                self.variables.remove(name);
            }
        }
        match prev_type {
            Some(ty) => {
                self.variable_types.insert(name.to_string(), ty);
            }
            None => {
                self.variable_types.remove(name);
            }
        }

        result
    }
}