// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![allow(
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::manual_let_else,
    clippy::match_same_arms,
    clippy::similar_names,
    clippy::option_if_let_else,
    clippy::too_many_lines,
    clippy::match_wildcard_for_single_variants,
    clippy::needless_pass_by_value
)]
use std::env;
use std::fs;
use std::path::PathBuf;

use ocl::{Metamodel, Ocl, OclBindable, OclValue};
use serde::Deserialize;

const REAL_EPSILON: f64 = 0.001;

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

#[derive(Deserialize)]
struct TestSuite {
    suite: String,
    tests: Vec<TestCase>,
}

#[derive(Deserialize)]
struct TestCase {
    name: String,
    expression: String,
    expected: ExpectedValue,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum ExpectedValue {
    Boolean {
        value: bool,
    },
    Integer {
        value: i64,
    },
    Real {
        value: f64,
    },
    String {
        value: String,
    },
    UnlimitedNatural {
        value: Option<u64>,
    },
    Bag {
        value: Vec<serde_json::Value>,
    },
    Set {
        value: Vec<serde_json::Value>,
    },
    OrderedSet {
        value: Vec<serde_json::Value>,
    },
    Sequence {
        value: Vec<serde_json::Value>,
    },
    Tuple {
        value: std::collections::HashMap<String, serde_json::Value>,
    },
    EnumLiteral {
        #[serde(alias = "enum")]
        type_name: String,
        literal: String,
    },
    Expression {
        expression: String,
    },
    ContainsAll {
        expression: String,
    },
    Null,
    Invalid,
}

#[test]
fn conformance_suites() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let root = conformance_root();
    if !root.exists() {
        assert!(
            env::var("CONFORMANCE_DIR").is_err(),
            "conformance directory not found: {}",
            root.display()
        );
        return;
    }

    let suite_filter = env::var("CONFORMANCE_SUITE")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(|value| value.to_lowercase());

    let ocl = Ocl::new(EmptyMetamodel);
    let ctx = EmptyContext;

    let entries = collect_json_files(&root);
    let mut matched_suites = 0;
    for path in entries {
        let content = fs::read_to_string(&path).expect("failed to read conformance file");
        let suite: TestSuite = serde_json::from_str(&content).expect("invalid conformance json");

        if let Some(filter) = &suite_filter {
            if !suite.suite.to_lowercase().contains(filter) {
                continue;
            }
        }
        matched_suites += 1;

        for test in suite.tests {
            let result = ocl.evaluate(&test.expression, &ctx);
            let label = format!("{}::{}", suite.suite, test.name);
            match test.expected {
                ExpectedValue::Boolean { value } => {
                    assert_value(&label, result, OclValue::Boolean(value));
                }
                ExpectedValue::Integer { value } => {
                    assert_value(&label, result, OclValue::Integer(value));
                }
                ExpectedValue::Real { value } => {
                    assert_value(&label, result, OclValue::Real(value));
                }
                ExpectedValue::String { value } => {
                    assert_value(&label, result, OclValue::String(value));
                }
                ExpectedValue::UnlimitedNatural { value } => {
                    assert_value(&label, result, OclValue::UnlimitedNatural(value));
                }
                ExpectedValue::Bag { value } => {
                    assert_value(&label, result, OclValue::Bag(json_values(value)));
                }
                ExpectedValue::Set { value } => {
                    assert_value(&label, result, OclValue::Set(json_values(value)));
                }
                ExpectedValue::OrderedSet { value } => {
                    assert_value(&label, result, OclValue::OrderedSet(json_values(value)));
                }
                ExpectedValue::Sequence { value } => {
                    assert_value(&label, result, OclValue::Sequence(json_values(value)));
                }
                ExpectedValue::Tuple { value } => {
                    assert_value(&label, result, OclValue::Tuple(json_tuple(value)));
                }
                ExpectedValue::EnumLiteral { type_name, literal } => {
                    assert_value(&label, result, OclValue::EnumLiteral { type_name, literal });
                }
                ExpectedValue::Expression { expression } => {
                    let expected = ocl.evaluate(&expression, &ctx);
                    assert_expression_result(&label, result, expected);
                }
                ExpectedValue::ContainsAll { expression } => {
                    let expected = ocl.evaluate(&expression, &ctx);
                    assert_contains_all(&label, result, expected);
                }
                ExpectedValue::Null => {
                    assert_value(&label, result, OclValue::Null);
                }
                ExpectedValue::Invalid => {
                    assert_value(&label, result, OclValue::Invalid);
                }
            }
        }
    }

    if let Some(filter) = suite_filter {
        assert!(
            (matched_suites != 0),
            "no conformance suites matched filter: {filter}"
        );
    }
}

fn conformance_root() -> PathBuf {
    if let Ok(dir) = env::var("CONFORMANCE_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root.push("../..");
    root.push("tests");
    root.push("conformance");
    root
}

fn collect_json_files(root: &PathBuf) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return files,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(collect_json_files(&path));
        } else if path.extension().and_then(|s| s.to_str()) == Some("json") {
            files.push(path);
        }
    }
    files
}

fn json_values(values: Vec<serde_json::Value>) -> Vec<OclValue> {
    values.into_iter().map(json_to_value).collect()
}

fn json_tuple(
    values: std::collections::HashMap<String, serde_json::Value>,
) -> std::collections::HashMap<String, OclValue> {
    values
        .into_iter()
        .map(|(key, value)| (key, json_to_value(value)))
        .collect()
}

fn json_to_value(value: serde_json::Value) -> OclValue {
    match value {
        serde_json::Value::Bool(v) => OclValue::Boolean(v),
        serde_json::Value::Number(num) => {
            if let Some(v) = num.as_i64() {
                OclValue::Integer(v)
            } else if let Some(v) = num.as_f64() {
                OclValue::Real(v)
            } else {
                OclValue::Invalid
            }
        }
        serde_json::Value::String(v) => OclValue::String(v),
        serde_json::Value::Null => OclValue::Null,
        serde_json::Value::Object(mut map) => {
            if let Some(serde_json::Value::String(kind)) = map.remove("type") {
                match kind.as_str() {
                    "Boolean" => {
                        if let Some(serde_json::Value::Bool(value)) = map.remove("value") {
                            return OclValue::Boolean(value);
                        }
                    }
                    "Integer" => {
                        if let Some(serde_json::Value::Number(num)) = map.remove("value") {
                            if let Some(value) = num.as_i64() {
                                return OclValue::Integer(value);
                            }
                        }
                    }
                    "Real" => {
                        if let Some(serde_json::Value::Number(num)) = map.remove("value") {
                            if let Some(value) = num.as_f64() {
                                return OclValue::Real(value);
                            }
                        }
                    }
                    "String" => {
                        if let Some(serde_json::Value::String(value)) = map.remove("value") {
                            return OclValue::String(value);
                        }
                    }
                    "Null" => return OclValue::Null,
                    "Invalid" => return OclValue::Invalid,
                    "Bag" | "Set" | "OrderedSet" | "Sequence" => {
                        if let Some(serde_json::Value::Array(values)) = map.remove("value") {
                            let values = values.into_iter().map(json_to_value).collect();
                            return match kind.as_str() {
                                "Bag" => OclValue::Bag(values),
                                "Set" => OclValue::Set(values),
                                "OrderedSet" => OclValue::OrderedSet(values),
                                "Sequence" => OclValue::Sequence(values),
                                _ => OclValue::Invalid,
                            };
                        }
                    }
                    "Tuple" => {
                        if let Some(serde_json::Value::Object(values)) = map.remove("value") {
                            let values = values
                                .into_iter()
                                .map(|(key, value)| (key, json_to_value(value)))
                                .collect();
                            return OclValue::Tuple(values);
                        }
                    }
                    "EnumLiteral" => {
                        let type_name = match map.remove("type_name").or_else(|| map.remove("enum"))
                        {
                            Some(serde_json::Value::String(value)) => Some(value),
                            _ => None,
                        };
                        let literal = match map.remove("literal") {
                            Some(serde_json::Value::String(value)) => Some(value),
                            _ => None,
                        };
                        if let (Some(type_name), Some(literal)) = (type_name, literal) {
                            return OclValue::EnumLiteral { type_name, literal };
                        }
                    }
                    _ => {}
                }
                if kind == "UnlimitedNatural" {
                    let value = match map.remove("value") {
                        Some(serde_json::Value::Number(num)) => num.as_u64(),
                        Some(serde_json::Value::Null) | None => None,
                        _ => None,
                    };
                    return OclValue::UnlimitedNatural(value);
                }
            }
            OclValue::Invalid
        }
        _ => OclValue::Invalid,
    }
}

fn assert_value(label: &str, result: Result<OclValue, ocl::OclError>, expected: OclValue) {
    match result {
        Ok(actual) => {
            assert!(
                compare_values(&expected, &actual),
                "{label} expected {expected:?} but got {actual:?}"
            );
        }
        Err(err) => panic!("{label} expected {expected:?} but got error {err:?}"),
    }
}

fn assert_expression_result(
    label: &str,
    result: Result<OclValue, ocl::OclError>,
    expected: Result<OclValue, ocl::OclError>,
) {
    match (result, expected) {
        (Ok(actual), Ok(expected)) => {
            assert!(
                compare_values(&expected, &actual),
                "{label} expected {expected:?} but got {actual:?}"
            );
        }
        (Err(err), _) => panic!("{label} expected expression result but got error {err:?}"),
        (_, Err(err)) => panic!("{label} failed to evaluate expected expression: {err:?}"),
    }
}

fn assert_contains_all(
    label: &str,
    result: Result<OclValue, ocl::OclError>,
    expected: Result<OclValue, ocl::OclError>,
) {
    let expected = match expected {
        Ok(value) => value,
        Err(err) => panic!("{label} failed to evaluate expected collection: {err:?}"),
    };
    let actual = match result {
        Ok(value) => value,
        Err(err) => panic!("{label} expected collection result but got error {err:?}"),
    };
    let (expected_kind, expected_values) = match collection_parts(&expected) {
        Some(parts) => parts,
        None => panic!("{label} expected collection but got {expected:?}"),
    };
    let (actual_kind, actual_values) = match collection_parts(&actual) {
        Some(parts) => parts,
        None => panic!("{label} expected collection but got {actual:?}"),
    };
    assert!(
        (expected_kind == actual_kind),
        "{label} expected {expected_kind} but got {actual_kind}"
    );
    assert!(
        compare_multiset(expected_values, actual_values),
        "{label} expected {expected_kind} to match elements"
    );
}

const fn collection_parts(value: &OclValue) -> Option<(&'static str, &[OclValue])> {
    match value {
        OclValue::Set(values) => Some(("Set", values.as_slice())),
        OclValue::OrderedSet(values) => Some(("OrderedSet", values.as_slice())),
        OclValue::Bag(values) => Some(("Bag", values.as_slice())),
        OclValue::Sequence(values) => Some(("Sequence", values.as_slice())),
        _ => None,
    }
}

fn compare_values(expected: &OclValue, actual: &OclValue) -> bool {
    match (expected, actual) {
        (OclValue::Real(a), OclValue::Real(b)) => (a - b).abs() <= REAL_EPSILON,
        (OclValue::Real(a), OclValue::Integer(b)) => (a - *b as f64).abs() <= REAL_EPSILON,
        (OclValue::Integer(a), OclValue::Real(b)) => (*a as f64 - b).abs() <= REAL_EPSILON,
        (OclValue::Set(a), OclValue::Set(b)) => compare_multiset(a, b),
        (OclValue::Bag(a), OclValue::Bag(b)) => compare_multiset(a, b),
        (OclValue::OrderedSet(a), OclValue::OrderedSet(b)) => compare_sequence(a, b),
        (OclValue::Sequence(a), OclValue::Sequence(b)) => compare_sequence(a, b),
        (OclValue::Tuple(a), OclValue::Tuple(b)) => compare_tuple(a, b),
        _ => expected == actual,
    }
}

fn compare_sequence(expected: &[OclValue], actual: &[OclValue]) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    expected
        .iter()
        .zip(actual.iter())
        .all(|(a, b)| compare_values(a, b))
}

fn compare_multiset(expected: &[OclValue], actual: &[OclValue]) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    let mut matched = vec![false; actual.len()];
    for expected_value in expected {
        let mut found = false;
        for (idx, actual_value) in actual.iter().enumerate() {
            if matched[idx] {
                continue;
            }
            if compare_values(expected_value, actual_value) {
                matched[idx] = true;
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

fn compare_tuple(
    expected: &std::collections::HashMap<String, OclValue>,
    actual: &std::collections::HashMap<String, OclValue>,
) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    expected.iter().all(|(key, expected_value)| {
        actual
            .get(key)
            .is_some_and(|actual_value| compare_values(expected_value, actual_value))
    })
}