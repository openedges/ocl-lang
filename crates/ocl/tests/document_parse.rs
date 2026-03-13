// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![allow(clippy::match_wildcard_for_single_variants)]
use ocl::{
    ConstraintContext, ConstraintKind, DefinitionKind, Metamodel, Ocl, OperationSignature, TypeExpr,
};

struct EmptyMetamodel;

impl Metamodel for EmptyMetamodel {
    type Classifier = String;
    type Operation = String;
    type Property = String;

    fn get_classifier(&self, name: &str) -> Option<Self::Classifier> {
        Some(name.to_string())
    }

    fn get_properties(&self, _classifier: &Self::Classifier) -> Vec<Self::Property> {
        Vec::new()
    }

    fn get_operations(&self, _classifier: &Self::Classifier) -> Vec<Self::Operation> {
        Vec::new()
    }

    fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool {
        subtype == supertype
    }

    fn property_type(&self, _property: &Self::Property) -> Self::Classifier {
        "OclAny".to_string()
    }

    fn operation_return_type(&self, _operation: &Self::Operation) -> Self::Classifier {
        "OclAny".to_string()
    }
}

#[test]
fn parse_document_collects_constraints_and_definitions() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let source = r"
package demo
context Person
inv ageOk: self.age > 0
def: label: String = 'person'
def: bump(x: Integer): Integer = x + 1
context Company
inv: 1 = 1
endpackage
";

    let ocl = Ocl::new(EmptyMetamodel);
    let document = ocl.parse_document(source).expect("parse document");

    assert_eq!(document.constraints.len(), 2);
    assert_eq!(document.definitions.len(), 2);

    assert_eq!(document.constraints[0].kind, ConstraintKind::Invariant);
    assert_eq!(document.constraints[0].name.as_deref(), Some("ageOk"));
    match &document.constraints[0].context {
        Some(ConstraintContext::Classifier { classifier }) => {
            assert_eq!(
                classifier,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
        }
        other => panic!("expected classifier context, got {other:?}"),
    }

    match &document.definitions[0].context {
        ConstraintContext::Classifier { classifier } => {
            assert_eq!(
                classifier,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
        }
        other => panic!("expected classifier context, got {other:?}"),
    }
    match &document.definitions[0].kind {
        DefinitionKind::Attribute {
            name, type_expr, ..
        } => {
            assert_eq!(name, "label");
            assert_eq!(type_expr, &TypeExpr::Primitive("String".to_string()));
        }
        other => panic!("expected attribute definition, got {other:?}"),
    }

    match &document.definitions[1].context {
        ConstraintContext::Classifier { classifier } => {
            assert_eq!(
                classifier,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
        }
        other => panic!("expected classifier context, got {other:?}"),
    }
    match &document.definitions[1].kind {
        DefinitionKind::Operation { signature, .. } => {
            assert_eq!(
                signature,
                &OperationSignature {
                    name: "bump".to_string(),
                    params: vec![ocl::OperationParam {
                        name: "x".to_string(),
                        type_expr: TypeExpr::Primitive("Integer".to_string()),
                    }],
                    return_type: Some(TypeExpr::Primitive("Integer".to_string())),
                }
            );
        }
        other => panic!("expected operation definition, got {other:?}"),
    }
}