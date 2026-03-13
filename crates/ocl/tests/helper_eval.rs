// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use ocl::{Metamodel, Ocl, OclBindable, OclValue, ParseError};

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
struct Widget;

impl OclBindable for Widget {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(std::sync::Arc::new(self.clone()))
    }

    fn get_property(&self, _name: &str) -> Option<OclValue> {
        None
    }

    fn ocl_type_name(&self) -> &'static str {
        "Widget"
    }
}

#[test]
fn defines_operations_and_attributes() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper.set_context("Person".to_string());
    helper
        .define_operation("bump(x: Integer): Integer", "self.age + x")
        .expect("define operation");
    helper
        .define_attribute("label: String", "'person'")
        .expect("define attribute");

    let bump_expr = helper.create_query("self.bump(2)").expect("parse bump");
    let label_expr = helper.create_query("self.label").expect("parse label");
    let env = helper.into_environment();

    let bump_query = ocl.create_query_with_environment(&bump_expr, env.clone());
    let label_query = ocl.create_query_with_environment(&label_expr, env);

    let person = Person { age: 10 };
    assert_eq!(bump_query.evaluate(&person).unwrap(), OclValue::Integer(12));
    assert_eq!(
        label_query.evaluate(&person).unwrap(),
        OclValue::String("person".to_string())
    );
}

#[test]
fn clears_context_for_definitions() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper.set_context("Person".to_string());
    helper
        .define_attribute("label: String", "'person'")
        .expect("define person label");
    helper.clear_context();
    helper
        .define_attribute("label: String", "'global'")
        .expect("define global label");

    let label_expr = helper.create_query("self.label").expect("parse label");
    let env = helper.into_environment();

    let label_query = ocl.create_query_with_environment(&label_expr, env);

    let person = Person { age: 10 };
    let widget = Widget;
    assert_eq!(
        label_query.evaluate(&person).unwrap(),
        OclValue::String("person".to_string())
    );
    assert_eq!(
        label_query.evaluate(&widget).unwrap(),
        OclValue::String("global".to_string())
    );
}

#[test]
fn rejects_context_declarations_in_expression_parse() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let err = helper
        .create_query("context Person inv: self.age > 0")
        .expect_err("context should be rejected");

    match err {
        ParseError::Unsupported(message) => {
            assert!(message.contains("context declarations"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn applies_document_definitions() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let source = r"
context Person
def: bump(x: Integer): Integer = self.age + x
def: label: String = 'person'
";

    let ocl = Ocl::new(EmptyMetamodel);
    let document = ocl.parse_document(source).expect("parse document");

    let mut helper = ocl.create_helper();
    helper.apply_document(&document);

    let bump_expr = helper.create_query("self.bump(2)").expect("parse bump");
    let label_expr = helper.create_query("self.label").expect("parse label");
    let env = helper.into_environment();

    let bump_query = ocl.create_query_with_environment(&bump_expr, env.clone());
    let label_query = ocl.create_query_with_environment(&label_expr, env);

    let person = Person { age: 10 };
    assert_eq!(bump_query.evaluate(&person).unwrap(), OclValue::Integer(12));
    assert_eq!(
        label_query.evaluate(&person).unwrap(),
        OclValue::String("person".to_string())
    );
}

#[test]
fn applies_document_definitions_to_ocl_env() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let source = r"
context Person
def: label: String = 'person'
";

    let mut ocl = Ocl::new(EmptyMetamodel);
    let document = ocl.parse_document(source).expect("parse document");
    ocl.apply_document(&document);

    let query = ocl
        .create_query_from_str("self.label")
        .expect("parse label");

    let person = Person { age: 10 };
    let result = query.evaluate(&person).expect("eval label");
    assert_eq!(result, OclValue::String("person".to_string()));
}