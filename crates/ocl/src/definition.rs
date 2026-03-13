// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use crate::ast::{OclExpr, TypeExpr};
use crate::constraint::{ConstraintContext, OperationSignature};

/// Definition variants inside OCL documents.
///
/// ```rust
/// use ocl::{DefinitionKind, Metamodel, Ocl};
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
///     .parse_document("context Person def: label: String = 'p'")
///     .unwrap();
/// let definition = &doc.definitions[0];
/// match &definition.kind {
///     DefinitionKind::Attribute { name, .. } => assert_eq!(name, "label"),
///     _ => panic!("expected attribute definition"),
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum DefinitionKind {
    Operation {
        /// Operation signature metadata.
        signature: OperationSignature,
        /// Operation body expression.
        body: OclExpr,
    },
    Attribute {
        /// Attribute name.
        name: String,
        /// Attribute type expression.
        type_expr: TypeExpr,
        /// Attribute body expression.
        body: OclExpr,
    },
}

/// Parsed definition with context metadata.
///
/// ```rust
/// use ocl::{ConstraintContext, Metamodel, Ocl};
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
///     .parse_document("context Person def: label: String = 'p'")
///     .unwrap();
/// let definition = &doc.definitions[0];
/// assert!(matches!(
///     definition.context,
///     ConstraintContext::Classifier { .. }
/// ));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Definition {
    /// Optional name label for the definition.
    pub name: Option<String>,
    /// Context metadata that scopes the definition.
    pub context: ConstraintContext,
    /// Definition kind and body.
    pub kind: DefinitionKind,
}