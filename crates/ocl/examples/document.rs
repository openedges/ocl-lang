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
    name: Option<String>,
    age: i64,
}

impl OclBindable for Person {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(std::sync::Arc::new(self.clone()))
    }

    fn get_property(&self, name: &str) -> Option<OclValue> {
        match name {
            "name" => self
                .name
                .as_ref()
                .map(|value| OclValue::String(value.clone()))
                .or(Some(OclValue::Null)),
            "age" => Some(OclValue::Integer(self.age)),
            _ => None,
        }
    }

    fn ocl_type_name(&self) -> &'static str {
        "Person"
    }
}

fn main() {
    let mut ocl = Ocl::new(EmptyMetamodel);
    let source = r"
package Demo
  context Person
    inv validName: self.name <> null
    def: isAdult(): Boolean = self.age >= 18
endpackage
";

    let document = ocl.parse_document(source).expect("parse failed");
    assert_eq!(document.constraints.len(), 1);
    assert_eq!(document.definitions.len(), 1);

    ocl.apply_document(&document);

    let query = ocl
        .create_query_from_str("self.isAdult()")
        .expect("parse query");

    let person = Person {
        name: Some("Ada".to_string()),
        age: 20,
    };
    let result = query.evaluate(&person).expect("eval failed");
    assert!(matches!(result, OclValue::Boolean(true)));
}