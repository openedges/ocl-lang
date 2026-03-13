// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![allow(clippy::too_many_lines)]
use ocl::{ConstraintContext, ConstraintKind, Metamodel, Ocl, OperationSignature, TypeExpr};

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
fn parse_constraints_with_context() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let source = r"
package demo
context Person
inv positiveAge: self.age > 0
context Person::age(x: Integer): Integer
post ageCheck: result > 0
body: 1
context Person::name : String
init: 'x'
derive: 'y'
endpackage
";

    let ocl = Ocl::new(EmptyMetamodel);
    let constraints = ocl.parse_constraints(source).expect("parse constraints");

    assert_eq!(constraints.len(), 5);
    assert_eq!(constraints[0].kind, ConstraintKind::Invariant);
    match &constraints[0].context {
        Some(ConstraintContext::Classifier { classifier }) => {
            assert_eq!(
                classifier,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
        }
        other => panic!("expected classifier context, got {other:?}"),
    }

    assert_eq!(constraints[1].kind, ConstraintKind::Postcondition);
    match &constraints[1].context {
        Some(ConstraintContext::Operation { owner, signature }) => {
            assert_eq!(
                owner,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
            assert_eq!(
                signature,
                &OperationSignature {
                    name: "age".to_string(),
                    params: vec![ocl::OperationParam {
                        name: "x".to_string(),
                        type_expr: TypeExpr::Primitive("Integer".to_string()),
                    }],
                    return_type: Some(TypeExpr::Primitive("Integer".to_string())),
                }
            );
        }
        other => panic!("expected operation context, got {other:?}"),
    }

    assert_eq!(constraints[2].kind, ConstraintKind::Body);
    match &constraints[2].context {
        Some(ConstraintContext::Operation { owner, signature }) => {
            assert_eq!(
                owner,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
            assert_eq!(
                signature,
                &OperationSignature {
                    name: "age".to_string(),
                    params: vec![ocl::OperationParam {
                        name: "x".to_string(),
                        type_expr: TypeExpr::Primitive("Integer".to_string()),
                    }],
                    return_type: Some(TypeExpr::Primitive("Integer".to_string())),
                }
            );
        }
        other => panic!("expected operation context, got {other:?}"),
    }

    assert_eq!(constraints[3].kind, ConstraintKind::Init);
    match &constraints[3].context {
        Some(ConstraintContext::Property {
            owner,
            name,
            type_expr,
        }) => {
            assert_eq!(
                owner,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
            assert_eq!(name, "name");
            assert_eq!(type_expr, &TypeExpr::Primitive("String".to_string()));
        }
        other => panic!("expected property context, got {other:?}"),
    }

    assert_eq!(constraints[4].kind, ConstraintKind::Derive);
    match &constraints[4].context {
        Some(ConstraintContext::Property {
            owner,
            name,
            type_expr,
        }) => {
            assert_eq!(
                owner,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
            assert_eq!(name, "name");
            assert_eq!(type_expr, &TypeExpr::Primitive("String".to_string()));
        }
        other => panic!("expected property context, got {other:?}"),
    }
}

#[test]
fn parse_operation_context_without_return_type() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let source = r"
context Person::age(x: Integer)
pre: true
";

    let ocl = Ocl::new(EmptyMetamodel);
    let constraints = ocl.parse_constraints(source).expect("parse constraints");

    assert_eq!(constraints.len(), 1);
    assert_eq!(constraints[0].kind, ConstraintKind::Precondition);
    match &constraints[0].context {
        Some(ConstraintContext::Operation { owner, signature }) => {
            assert_eq!(owner, &TypeExpr::Path(vec!["Person".to_string()]));
            assert_eq!(signature.name, "age");
            assert_eq!(
                signature.params,
                vec![ocl::OperationParam {
                    name: "x".to_string(),
                    type_expr: TypeExpr::Primitive("Integer".to_string()),
                }]
            );
            assert!(signature.return_type.is_none());
        }
        other => panic!("expected operation context, got {other:?}"),
    }
}