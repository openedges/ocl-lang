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
    let mut helper = ocl.create_helper();
    helper.set_context("Person".to_string());

    helper
        .define_operation("bump(x: Integer): Integer", "self.age + x")
        .expect("define operation");
    helper
        .define_attribute("isAdult: Boolean", "self.age >= 18")
        .expect("define attribute");
    helper.clear_context();
    helper
        .define_attribute("bonus: Integer", "5")
        .expect("define global attribute");

    let env = helper.into_environment();
    let query = ocl
        .create_query_from_str_with_environment(
            "self.bump(2) + (if self.isAdult then 10 else 0 endif) + self.bonus",
            env,
        )
        .expect("parse expression");

    let person = Person { age: 20 };
    let result = query.evaluate(&person).expect("eval failed");
    assert_eq!(result, OclValue::Integer(37));
}