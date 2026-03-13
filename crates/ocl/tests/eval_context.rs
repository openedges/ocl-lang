// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use ocl::{EvalContext, OclType, OclValue};

#[test]
fn with_self_restores_previous_value() {
    let mut ctx = EvalContext::new();
    ctx.set_self(OclValue::Integer(1));

    let inner = ctx.with_self(OclValue::Integer(2), |ctx| ctx.get_self().cloned());

    assert_eq!(inner, Some(OclValue::Integer(2)));
    assert_eq!(ctx.get_self(), Some(&OclValue::Integer(1)));
}

#[test]
fn with_binding_restores_previous_binding() {
    let mut ctx = EvalContext::new();
    ctx.add("x", OclValue::Integer(10));

    let inner = ctx.with_binding("x", OclValue::Integer(20), |ctx| ctx.get("x").cloned());

    assert_eq!(inner, Some(OclValue::Integer(20)));
    assert_eq!(ctx.get("x"), Some(&OclValue::Integer(10)));

    let inner_absent = ctx.with_binding("y", OclValue::Integer(1), |ctx| ctx.get("y").cloned());
    assert_eq!(inner_absent, Some(OclValue::Integer(1)));
    assert_eq!(ctx.get("y"), None);
}

#[test]
fn with_binding_typed_restores_previous_type() {
    let mut ctx = EvalContext::new();
    ctx.add_typed("x", OclValue::String("base".to_string()), OclType::String);

    let inner_type =
        ctx.with_binding_typed("x", OclValue::Integer(1), Some(OclType::Integer), |ctx| {
            ctx.get_type("x").cloned()
        });

    assert_eq!(inner_type, Some(OclType::Integer));
    assert_eq!(ctx.get_type("x"), Some(&OclType::String));

    let inner_untyped = ctx.with_binding_typed(
        "y",
        OclValue::Boolean(true),
        Some(OclType::Boolean),
        |ctx| ctx.get_type("y").cloned(),
    );

    assert_eq!(inner_untyped, Some(OclType::Boolean));
    assert_eq!(ctx.get_type("y"), None);
}