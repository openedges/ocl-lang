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

#[derive(Clone)]
struct Person {
    age: i64,
}

impl OclBindable for Person {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(std::sync::Arc::new(self.clone()))
    }

    fn get_property(&self, name: &str) -> Option<OclValue> {
        match name {
            "age" => Some(OclValue::Integer(self.age)),
            _ => None,
        }
    }

    fn ocl_type_name(&self) -> &'static str {
        "Person"
    }
}

#[test]
fn evaluates_query_across_objects() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let expr = helper.create_query("self.age + 1").unwrap();
    let query = ocl.create_query(&expr);

    let people = vec![Person { age: 10 }, Person { age: 42 }];
    let results = query.evaluate_all(&people).unwrap();

    assert_eq!(results.len(), 2);
    assert!(matches!(results[0], OclValue::Integer(11)));
    assert!(matches!(results[1], OclValue::Integer(43)));
}

#[test]
fn checks_query_results() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let expr = helper.create_query("self.age > 18").unwrap();
    let query = ocl.create_query(&expr);

    let adult = Person { age: 21 };
    let teen = Person { age: 16 };

    assert!(query.check(&adult).unwrap());
    assert!(!query.check(&teen).unwrap());

    let people = vec![adult, teen];
    assert!(!query.check_all(&people).unwrap());
}

#[test]
fn selects_and_rejects_objects() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let expr = helper.create_query("self.age >= 18").unwrap();
    let query = ocl.create_query(&expr);

    let people = vec![Person { age: 10 }, Person { age: 18 }, Person { age: 25 }];

    let selected = query.select(&people).unwrap();
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0].age, 18);
    assert_eq!(selected[1].age, 25);

    let rejected = query.reject(&people).unwrap();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].age, 10);
}

#[test]
fn uses_query_bindings_for_each_evaluation() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let expr = helper.create_query("self.age + x").unwrap();
    let mut query = ocl.create_query(&expr);
    query
        .evaluation_environment()
        .add("x", OclValue::Integer(5));

    let people = vec![Person { age: 1 }, Person { age: 2 }];
    let results = query.evaluate_all(&people).unwrap();

    assert!(matches!(results[0], OclValue::Integer(6)));
    assert!(matches!(results[1], OclValue::Integer(7)));
}

#[test]
fn creates_query_from_str() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let query = ocl.create_query_from_str("self.age + 1").unwrap();

    let person = Person { age: 9 };
    let value = query.evaluate(&person).unwrap();
    assert!(matches!(value, OclValue::Integer(10)));
}

#[test]
fn creates_query_from_str_with_environment() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper.set_context("Person".to_string());
    helper
        .define_attribute("label: String", "'person'")
        .expect("define attribute");

    let env = helper.into_environment();
    let query = ocl
        .create_query_from_str_with_environment("self.label", env)
        .unwrap();

    let person = Person { age: 9 };
    let value = query.evaluate(&person).unwrap();
    assert!(matches!(value, OclValue::String(ref v) if v == "person"));
}