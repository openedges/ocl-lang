// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use crate::types::OclValue;

/// Adapter trait for metamodel-specific type and feature lookup.
///
/// ```rust
/// use ocl::Metamodel;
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
/// let model = EmptyMetamodel;
/// assert_eq!(model.get_classifier("Person"), Some("Person".to_string()));
/// ```
pub trait Metamodel {
    /// Concrete classifier type (e.g., a metamodel-specific type handle).
    type Classifier: Clone + PartialEq;
    /// Concrete operation type (e.g., a metamodel-specific operation handle).
    type Operation: Clone;
    /// Concrete property type (e.g., a metamodel-specific property handle).
    type Property: Clone;

    /// Resolve a classifier by name (e.g. "Person").
    fn get_classifier(&self, name: &str) -> Option<Self::Classifier>;
    /// Enumerate properties available on a classifier.
    fn get_properties(&self, classifier: &Self::Classifier) -> Vec<Self::Property>;
    /// Enumerate operations available on a classifier.
    fn get_operations(&self, classifier: &Self::Classifier) -> Vec<Self::Operation>;
    /// Determine subtype/supertype conformance.
    fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool;
    /// Resolve the result type of a property access.
    fn property_type(&self, property: &Self::Property) -> Self::Classifier;
    /// Resolve the return type of an operation call.
    fn operation_return_type(&self, operation: &Self::Operation) -> Self::Classifier;
}

/// Runtime value provider for evaluation contexts.
///
/// ```rust
/// use ocl::{OclBindable, OclValue};
///
/// struct User {
///     name: String,
/// }
///
/// impl OclBindable for User {
///     fn to_ocl_value(&self) -> OclValue {
///         OclValue::Null
///     }
///     fn get_property(&self, name: &str) -> Option<OclValue> {
///         match name {
///             "name" => Some(OclValue::String(self.name.clone())),
///             _ => None,
///         }
///     }
///     fn ocl_type_name(&self) -> &str {
///         "User"
///     }
/// }
///
/// let user = User {
///     name: "Ada".to_string(),
/// };
/// assert!(matches!(
///     user.get_property("name"),
///     Some(OclValue::String(_))
/// ));
/// ```
pub trait OclBindable: Send + Sync {
    /// Convert the value into an OCL runtime value.
    fn to_ocl_value(&self) -> OclValue;
    /// Read a property value by name.
    fn get_property(&self, name: &str) -> Option<OclValue>;
    /// Return the OCL type name for this value.
    fn ocl_type_name(&self) -> &str;
}