// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use ocl::{
    ConstraintContext, ConstraintKind, EvalError, Metamodel, Ocl, OclBindable, OclError, OclValue,
    TypeExpr,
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
fn evaluates_constraints_with_check() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let constraint = helper.create_invariant("self.age > 0").unwrap();

    let positive = Person { age: 5 };
    let negative = Person { age: -1 };

    assert!(ocl.check(&constraint, &positive).unwrap());
    assert!(!ocl.check(&constraint, &negative).unwrap());
}

#[test]
fn check_requires_boolean_result() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let constraint = helper.create_invariant("self.age + 1").unwrap();

    let result = ocl.check(&constraint, &Person { age: 1 });
    match result {
        Err(OclError::Eval(EvalError::TypeMismatch { .. })) => {}
        other => panic!("expected type mismatch, got {other:?}"),
    }
}

#[test]
fn helper_creates_constraint_kinds() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();

    let inv = helper.create_invariant("true").unwrap();
    let pre = helper.create_precondition("true").unwrap();
    let post = helper.create_postcondition("true").unwrap();
    let body = helper.create_body("true").unwrap();
    let init = helper.create_init("true").unwrap();
    let derive = helper.create_derive("true").unwrap();

    assert_eq!(inv.kind, ConstraintKind::Invariant);
    assert_eq!(pre.kind, ConstraintKind::Precondition);
    assert_eq!(post.kind, ConstraintKind::Postcondition);
    assert_eq!(body.kind, ConstraintKind::Body);
    assert_eq!(init.kind, ConstraintKind::Init);
    assert_eq!(derive.kind, ConstraintKind::Derive);
}

#[test]
fn helper_attaches_constraint_context() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper.set_constraint_context(ConstraintContext::Classifier {
        classifier: TypeExpr::Path(vec!["Person".to_string()]),
    });

    let constraint = helper.create_invariant("true").unwrap();
    match constraint.context {
        Some(ConstraintContext::Classifier { classifier }) => {
            assert_eq!(classifier, TypeExpr::Path(vec!["Person".to_string()]));
        }
        other => panic!("expected classifier context, got {other:?}"),
    }
}

#[test]
fn helper_clears_constraint_context() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper.set_constraint_context(ConstraintContext::Classifier {
        classifier: TypeExpr::Path(vec!["Person".to_string()]),
    });
    helper.clear_constraint_context();

    let constraint = helper.create_invariant("true").unwrap();
    assert!(constraint.context.is_none());
}