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

fn main() {
    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let expr = helper.create_query("self.age + bonus").expect("parse");

    let mut query = ocl.create_query(&expr);
    query
        .evaluation_environment()
        .add("bonus", OclValue::Integer(5));

    let people = vec![Person { age: 10 }, Person { age: 20 }];
    let results = query.evaluate_all(&people).expect("evaluate");
    assert!(matches!(results[0], OclValue::Integer(15)));
    assert!(matches!(results[1], OclValue::Integer(25)));

    let check_expr = helper.create_query("self.age >= limit").expect("parse");
    let mut check_query = ocl.create_query(&check_expr);
    check_query
        .evaluation_environment()
        .add("limit", OclValue::Integer(18));

    let selected = check_query.select(&people).expect("select");
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].age, 20);
}