use std::collections::HashMap;
use std::sync::Arc;

use crate::ast::{OclExpr, TypeExpr};
use crate::metamodel::Metamodel;
use crate::types::{OclType, OclValue};

pub struct Environment<M: Metamodel> {
    metamodel: Arc<M>,
    parent: Option<Arc<Environment<M>>>,
    variables: HashMap<String, M::Classifier>,
    operations: HashMap<String, OperationDef>,
    attributes: HashMap<String, AttributeDef>,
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
    pub fn new(metamodel: M) -> Self {
        Self {
            metamodel: Arc::new(metamodel),
            parent: None,
            variables: HashMap::new(),
            operations: HashMap::new(),
            attributes: HashMap::new(),
        }
    }

    pub fn child(&self) -> Self {
        Self {
            metamodel: Arc::clone(&self.metamodel),
            parent: Some(Arc::new(self.clone())),
            variables: HashMap::new(),
            operations: HashMap::new(),
            attributes: HashMap::new(),
        }
    }

    pub fn add_variable(&mut self, name: &str, type_: M::Classifier) {
        self.variables.insert(name.to_string(), type_);
    }

    pub fn lookup_variable(&self, name: &str) -> Option<&M::Classifier> {
        if let Some(value) = self.variables.get(name) {
            return Some(value);
        }
        if let Some(parent) = &self.parent {
            return parent.lookup_variable(name);
        }
        None
    }

    pub fn add_operation(&mut self, op: OperationDef) {
        self.operations.insert(op.name.clone(), op);
    }

    pub fn lookup_operation(&self, name: &str) -> Option<&OperationDef> {
        if let Some(value) = self.operations.get(name) {
            return Some(value);
        }
        if let Some(parent) = &self.parent {
            return parent.lookup_operation(name);
        }
        None
    }

    pub fn add_attribute(&mut self, attr: AttributeDef) {
        self.attributes.insert(attr.name.clone(), attr);
    }

    pub fn lookup_attribute(&self, name: &str) -> Option<&AttributeDef> {
        if let Some(value) = self.attributes.get(name) {
            return Some(value);
        }
        if let Some(parent) = &self.parent {
            return parent.lookup_attribute(name);
        }
        None
    }

    pub fn metamodel(&self) -> &M {
        &self.metamodel
    }
}

#[derive(Clone, Debug)]
pub struct OperationDef {
    pub name: String,
    pub params: Vec<ParamDef>,
    pub return_type: Option<TypeExpr>,
    pub body: OclExpr,
}

#[derive(Clone, Debug)]
pub struct AttributeDef {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
    pub body: OclExpr,
}

#[derive(Clone, Debug)]
pub struct ParamDef {
    pub name: String,
    pub type_expr: Option<TypeExpr>,
}

#[derive(Clone, Default)]
pub struct EvalContext {
    variables: HashMap<String, OclValue>,
    self_value: Option<OclValue>,
    variable_types: HashMap<String, OclType>,
}

impl EvalContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_self(&mut self, value: OclValue) {
        self.self_value = Some(value);
    }

    pub fn with_self<F, R>(&mut self, value: OclValue, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        let previous = self.self_value.replace(value);
        let result = f(self);
        self.self_value = previous;
        result
    }

    pub fn get_self(&self) -> Option<&OclValue> {
        self.self_value.as_ref()
    }

    pub fn add(&mut self, name: &str, value: OclValue) {
        self.variables.insert(name.to_string(), value);
    }

    pub fn replace(&mut self, name: &str, value: OclValue) {
        self.variables.insert(name.to_string(), value);
    }

    pub fn remove(&mut self, name: &str) {
        self.variables.remove(name);
        self.variable_types.remove(name);
    }

    pub fn get(&self, name: &str) -> Option<&OclValue> {
        self.variables.get(name)
    }

    pub fn add_typed(&mut self, name: &str, value: OclValue, type_: OclType) {
        self.variables.insert(name.to_string(), value);
        self.variable_types.insert(name.to_string(), type_);
    }

    pub fn replace_typed(&mut self, name: &str, value: OclValue, type_: OclType) {
        self.variables.insert(name.to_string(), value);
        self.variable_types.insert(name.to_string(), type_);
    }

    pub fn get_type(&self, name: &str) -> Option<&OclType> {
        self.variable_types.get(name)
    }

    pub fn remove_type(&mut self, name: &str) {
        self.variable_types.remove(name);
    }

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
