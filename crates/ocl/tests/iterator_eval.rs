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
fn evaluates_sorted_by_iterator() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl
        .evaluate("Sequence{3, 1, 2}->sortedBy(x | x)", &EmptyContext)
        .unwrap();
    match value {
        OclValue::Sequence(values) => {
            assert_eq!(values.len(), 3);
            assert!(matches!(values[0], OclValue::Integer(1)));
            assert!(matches!(values[1], OclValue::Integer(2)));
            assert!(matches!(values[2], OclValue::Integer(3)));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn evaluates_closure() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let expr = "Set{1}->closure(x | if x < 3 then Set{x + 1} else Set{} endif)";
    let value = ocl.evaluate(expr, &EmptyContext).unwrap();
    match value {
        OclValue::Set(values) => {
            let mut ints = values
                .into_iter()
                .filter_map(|value| match value {
                    OclValue::Integer(v) => Some(v),
                    _ => None,
                })
                .collect::<Vec<_>>();
            ints.sort_unstable();
            assert_eq!(ints, vec![1, 2, 3]);
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn evaluates_iterate() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let value = ocl
        .evaluate(
            "Sequence{1, 2, 3}->iterate(x; acc = 0 | acc + x)",
            &EmptyContext,
        )
        .unwrap();
    match value {
        OclValue::Integer(v) => assert_eq!(v, 6),
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn collect_flattens_collections() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let expr = "Sequence{Sequence{1, 2}, Sequence{3}}->collect(x | x)";
    let value = ocl.evaluate(expr, &EmptyContext).unwrap();
    match value {
        OclValue::Sequence(values) => {
            assert_eq!(values.len(), 3);
            assert!(matches!(values[0], OclValue::Integer(1)));
            assert!(matches!(values[1], OclValue::Integer(2)));
            assert!(matches!(values[2], OclValue::Integer(3)));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[test]
fn implicit_collect_flattens() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let expr = "Sequence{Tuple{a=Sequence{1, 2}}, Tuple{a=Sequence{3}}}.a";
    let value = ocl.evaluate(expr, &EmptyContext).unwrap();
    match value {
        OclValue::Sequence(values) => {
            assert_eq!(values.len(), 3);
            assert!(matches!(values[0], OclValue::Integer(1)));
            assert!(matches!(values[1], OclValue::Integer(2)));
            assert!(matches!(values[2], OclValue::Integer(3)));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}