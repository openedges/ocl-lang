// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use ocl::{Metamodel, Ocl, OclBindable, OclValue};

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

struct EmptyContext;

impl OclBindable for EmptyContext {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Null
    }

    fn get_property(&self, _name: &str) -> Option<OclValue> {
        None
    }

    fn ocl_type_name(&self) -> &'static str {
        "OclVoid"
    }
}

#[test]
fn evaluates_basic_arithmetic() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl.evaluate("1 + 2", &EmptyContext).unwrap();
    match value {
        OclValue::Integer(v) => assert_eq!(v, 3),
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn evaluates_if_expression() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl
        .evaluate("if true then 1 else 2 endif", &EmptyContext)
        .unwrap();
    assert!(matches!(value, OclValue::Integer(1)));
}

#[test]
fn evaluates_let_expression() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl.evaluate("let x = 1 in x + 1", &EmptyContext).unwrap();
    assert!(matches!(value, OclValue::Integer(2)));
}

#[test]
fn null_if_condition_yields_invalid() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl
        .evaluate("if null then 1 else 2 endif", &EmptyContext)
        .unwrap();
    assert!(matches!(value, OclValue::Invalid));
}

#[test]
fn evaluates_unary_expressions() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl.evaluate("not false", &EmptyContext).unwrap();
    assert!(matches!(value, OclValue::Boolean(true)));

    let value = ocl.evaluate("-1", &EmptyContext).unwrap();
    assert!(matches!(value, OclValue::Integer(-1)));

    let value = ocl.evaluate("-1.5", &EmptyContext).unwrap();
    assert!(matches!(value, OclValue::Real(v) if (v + 1.5).abs() < f64::EPSILON));
}

#[test]
fn evaluates_typed_let_bindings() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl
        .evaluate("let x: Integer = 1, y = 2 in x + y", &EmptyContext)
        .unwrap();
    assert!(matches!(value, OclValue::Integer(3)));
}

#[test]
fn parse_expression_supports_query_creation() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let expr = ocl.parse_expression("1 + 2").unwrap();
    let query = ocl.create_query(&expr);
    let value = query.evaluate(&EmptyContext).unwrap();
    assert!(matches!(value, OclValue::Integer(3)));
}