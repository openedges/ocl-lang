// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use std::fs;
use std::path::PathBuf;
use std::str::FromStr;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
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

#[derive(Clone, Copy)]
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

fn eval_bench(c: &mut Criterion) {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let ctx = EmptyContext;
    let helper = ocl.create_helper();
    let expressions = load_expressions();
    let mut group = c.benchmark_group("expression_eval");
    for (idx, expr) in expressions.into_iter().enumerate() {
        let ast = helper
            .create_query(&expr)
            .unwrap_or_else(|err| panic!("failed to parse benchmark {idx}: {expr} ({err})"));
        let query = ocl.create_query(&ast);
        group.bench_function(BenchmarkId::new("expr", idx), move |b| {
            b.iter(|| {
                let _ = query.evaluate(&ctx).unwrap();
            });
        });
    }
    group.finish();
}

fn load_expressions() -> Vec<String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let expressions_path = std::env::var("OCL_BENCH_FILE")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map_or_else(
            || manifest_dir.join("../../benchmarks/expressions.txt"),
            PathBuf::from,
        );
    let contents = match fs::read_to_string(&expressions_path) {
        Ok(contents) => contents,
        Err(err) => {
            eprintln!(
                "failed to read {}: {err}; using default expression",
                expressions_path.display()
            );
            return vec!["(1 + 2) * 3".to_string()];
        }
    };
    let mut expressions: Vec<String> = contents
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect();
    let bench_filter = std::env::var("OCL_BENCH_FILTER")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if let Some(filter) = bench_filter.as_deref() {
        expressions.retain(|expr| expr.contains(filter));
    }
    if expressions.is_empty() {
        if let Some(filter) = bench_filter.as_deref() {
            eprintln!(
                "no benchmark expressions matched OCL_BENCH_FILTER={filter:?}; using default expression"
            );
        }
        expressions.push("(1 + 2) * 3".to_string());
    }
    if let Some(limit) = std::env::var("OCL_BENCH_LIMIT")
        .ok()
        .and_then(|value| usize::from_str(&value).ok())
        .filter(|limit| *limit > 0)
    {
        if expressions.len() > limit {
            expressions.truncate(limit);
        }
    }
    expressions
}

criterion_group!(benches, eval_bench);
criterion_main!(benches);