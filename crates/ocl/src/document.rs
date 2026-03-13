// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use crate::constraint::Constraint;
use crate::definition::Definition;

/// Parsed OCL document containing constraints and definitions.
///
/// ```rust
/// use ocl::{Metamodel, Ocl};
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
/// let ocl = Ocl::new(EmptyMetamodel);
/// let doc = ocl
///     .parse_document("context Person inv: 1 + 1 = 2")
///     .unwrap();
/// assert_eq!(doc.constraints.len(), 1);
/// assert!(doc.definitions.is_empty());
/// ```
#[derive(Clone, Debug, Default)]
pub struct ParsedDocument {
    /// Parsed constraint entries in source order.
    pub constraints: Vec<Constraint>,
    /// Parsed definition entries in source order.
    pub definitions: Vec<Definition>,
}