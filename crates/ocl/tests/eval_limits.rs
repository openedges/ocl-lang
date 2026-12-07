// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use std::time::{Duration, Instant};

use ocl::{EvalError, EvalLimits, Metamodel, Ocl, OclBindable, OclValue};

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

struct DummyCtx;

impl OclBindable for DummyCtx {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Null
    }
    fn get_property(&self, _name: &str) -> Option<OclValue> {
        None
    }
    fn ocl_type_name(&self) -> &str {
        "OclVoid"
    }
}

#[test]
fn eval_limits_block_descending_range_and_collection_oom() {
    let ocl = Ocl::new(EmptyMetamodel);
    let limits = EvalLimits::untrusted_default();

    for expr in [
        "Sequence{100000000..1}->size()",
        "Sequence{1..100000000}->size()",
        "let a = Sequence{1..100} in a->collect(x | a)->size()",
        "Sequence{1..6}->iterate(i; acc: Sequence(Integer) = Sequence{1, 2} | acc->collect(x | acc))",
    ] {
        let q = ocl.create_query_from_str(expr).expect("parse");
        let err = q
            .evaluate_with_limits(&DummyCtx, &limits)
            .expect_err("must exceed limits");
        assert!(
            matches!(err, EvalError::BudgetExceeded(_)),
            "expected BudgetExceeded for '{expr}', got: {err}"
        );
    }
}

#[test]
fn eval_limits_block_string_doubling_and_substitute_all_oom() {
    let ocl = Ocl::new(EmptyMetamodel);
    let limits = EvalLimits::untrusted_default();

    for expr in [
        "let s0 = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', s1 = s0 + s0, s2 = s1 + s1, s3 = s2 + s2, s4 = s3 + s3, s5 = s4 + s4, s6 = s5 + s5, s7 = s6 + s6, s8 = s7 + s7, s9 = s8 + s8, s10 = s9 + s9, s11 = s10 + s10, s12 = s11 + s11 in s12.size()",
        "let s0 = 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', s1 = s0 + s0, s2 = s1 + s1, s3 = s2 + s2, s4 = s3 + s3, s5 = s4 + s4, s6 = s5 + s5, s7 = s6 + s6 in s7.substituteAll('a', s7).size()",
    ] {
        let q = ocl.create_query_from_str(expr).expect("parse");
        let err = q
            .evaluate_with_limits(&DummyCtx, &limits)
            .expect_err("must exceed string limit");
        assert!(
            matches!(err, EvalError::BudgetExceeded(_)),
            "expected BudgetExceeded for '{expr}', got: {err}"
        );
    }
}

#[test]
fn eval_limits_block_cpu_dos_and_expired_deadline() {
    let ocl = Ocl::new(EmptyMetamodel);
    let step_limits = EvalLimits {
        max_steps: Some(5_000),
        max_collection_size: Some(4_096),
        max_string_bytes: Some(65_536),
        deadline: None,
    };

    let q_cpu = ocl
        .create_query_from_str(
            "let a = Sequence{1..256} in a->forAll(x | a->forAll(y | y > 0))",
        )
        .expect("parse");
    let err = q_cpu
        .evaluate_with_limits(&DummyCtx, &step_limits)
        .expect_err("must exceed step budget");
    assert!(matches!(err, EvalError::BudgetExceeded(_)));

    let expired = EvalLimits {
        deadline: Some(Instant::now() - Duration::from_millis(1)),
        ..EvalLimits::unlimited()
    };
    let q_ok = ocl.create_query_from_str("1 + 2").expect("parse");
    let err_dl = q_ok
        .evaluate_with_limits(&DummyCtx, &expired)
        .expect_err("expired deadline must fail");
    assert!(matches!(err_dl, EvalError::BudgetExceeded(_)));
}

#[test]
fn eval_limits_allow_benign_expressions() {
    let ocl = Ocl::new(EmptyMetamodel);
    let limits = EvalLimits::untrusted_default();

    let q = ocl
        .create_query_from_str("Sequence{1..10}->iterate(x; acc: Integer = 0 | acc + x) = 55")
        .expect("parse");
    assert!(q.check_with_limits(&DummyCtx, &limits).expect("eval"));
}
