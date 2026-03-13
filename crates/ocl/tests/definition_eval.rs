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

#[derive(Clone)]
struct Company;

impl OclBindable for Company {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(std::sync::Arc::new(self.clone()))
    }

    fn get_property(&self, _name: &str) -> Option<OclValue> {
        None
    }

    fn ocl_type_name(&self) -> &'static str {
        "Company"
    }
}

#[test]
fn evaluates_definitions_from_document() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper
        .parse_document(
            r"
context Person
def: doubleAge(x: Integer): Integer = x + x
def: ageTwice: Integer = self.age * 2
def: ping(): Integer = 1
",
        )
        .expect("parse document");

    let expr = helper
        .create_query("self.doubleAge(2) + self.ageTwice + self.ping()")
        .expect("parse query");
    let env = helper.into_environment();
    let query = ocl.create_query_with_environment(&expr, env);

    let person = Person { age: 10 };
    let value = query.evaluate(&person).unwrap();
    assert_eq!(value, OclValue::Integer(25));
}

#[test]
fn resolves_definitions_by_context_owner() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper
        .parse_document(
            r"
context Person
def: label: String = 'person'
def: bump(x: Integer): Integer = x + 1
context Company
def: label: String = 'company'
def: bump(x: Integer): Integer = x + 2
",
        )
        .expect("parse document");

    let label_expr = helper.create_query("self.label").expect("parse label");
    let bump_expr = helper.create_query("self.bump(1)").expect("parse bump");
    let env = helper.into_environment();

    let label_query = ocl.create_query_with_environment(&label_expr, env.clone());
    let bump_query = ocl.create_query_with_environment(&bump_expr, env);

    let person = Person { age: 0 };
    let company = Company;

    assert_eq!(
        label_query.evaluate(&person).unwrap(),
        OclValue::String("person".to_string())
    );
    assert_eq!(
        label_query.evaluate(&company).unwrap(),
        OclValue::String("company".to_string())
    );
    assert_eq!(bump_query.evaluate(&person).unwrap(), OclValue::Integer(2));
    assert_eq!(bump_query.evaluate(&company).unwrap(), OclValue::Integer(3));
}

#[test]
fn evaluates_definitions_on_primitive_contexts() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper
        .parse_document(
            r"
context String
def: shout(): String = self.concat('!')
",
        )
        .expect("parse document");

    let expr = helper.create_query("'hi'.shout()").expect("parse query");
    let env = helper.into_environment();
    let query = ocl.create_query_with_environment(&expr, env);

    let person = Person { age: 0 };
    let value = query.evaluate(&person).unwrap();
    assert_eq!(value, OclValue::String("hi!".to_string()));
}