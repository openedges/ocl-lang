// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![allow(
    clippy::cast_precision_loss,
    clippy::option_if_let_else,
    clippy::manual_let_else,
    clippy::match_same_arms,
    clippy::similar_names,
    clippy::match_wildcard_for_single_variants,
    clippy::needless_pass_by_value
)]
//! CLI tool to report conformance pass rates for JSON fixtures.
//!
//! Reads fixtures from `tests/conformance` by default; override with `--dir` or
//! `CONFORMANCE_DIR`. Use `--suite` or `CONFORMANCE_SUITE` to filter suites,
//! and `--json` for machine-readable output.

use std::collections::HashMap;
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
        value: HashMap<String, serde_json::Value>,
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

#[derive(Clone, Copy)]
enum OutputFormat {
    Text,
    Json,
}

struct Options {
    format: OutputFormat,
    fail_limit: usize,
    suite_filter: Option<String>,
    conformance_dir: Option<PathBuf>,
}

struct Failure {
    label: String,
    reason: String,
}

#[derive(Clone)]
struct SuiteSummary {
    name: String,
    total: usize,
    passed: usize,
    failed: usize,
}

fn main() {
    let options = parse_args();
    let root = conformance_root(options.conformance_dir);
    if !root.exists() {
        eprintln!("conformance directory not found: {}", root.display());
        std::process::exit(1);
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let ctx = EmptyContext;

    let entries = collect_json_files(&root);
    if entries.is_empty() {
        eprintln!("no conformance JSON files found in {}", root.display());
        std::process::exit(1);
    }
    let mut summaries = Vec::new();
    let mut failures = Vec::new();

    for path in entries {
        let content = fs::read_to_string(&path).expect("failed to read conformance file");
        let suite: TestSuite = match serde_json::from_str(&content) {
            Ok(suite) => suite,
            Err(err) => {
                eprintln!("invalid conformance json: {} ({})", path.display(), err);
                std::process::exit(1);
            }
        };

        if let Some(filter) = &options.suite_filter {
            let filter = filter.to_lowercase();
            if !suite.suite.to_lowercase().contains(&filter) {
                continue;
            }
        }

        let mut passed = 0;
        let mut failed = 0;
        for test in suite.tests {
            let label = format!("{}::{}", suite.suite, test.name);
            match evaluate_test(&ocl, &ctx, &test) {
                Ok(()) => passed += 1,
                Err(reason) => {
                    failed += 1;
                    failures.push(Failure { label, reason });
                }
            }
        }

        summaries.push(SuiteSummary {
            name: suite.suite,
            total: passed + failed,
            passed,
            failed,
        });
    }

    if let Some(filter) = &options.suite_filter {
        if summaries.is_empty() {
            eprintln!("no conformance suites matched filter: {filter}");
            std::process::exit(1);
        }
    }

    match options.format {
        OutputFormat::Text => print_text_summary(&summaries, &failures, options.fail_limit),
        OutputFormat::Json => print_json_summary(&summaries, &failures, options.fail_limit),
    }
}

fn parse_args() -> Options {
    let mut format = OutputFormat::Text;
    let mut fail_limit = 20;
    let mut suite_filter: Option<String> = None;
    let mut conformance_dir: Option<PathBuf> = None;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => format = OutputFormat::Json,
            "--fail-limit" => {
                let value = args.next().unwrap_or_else(|| {
                    eprintln!("missing value for --fail-limit");
                    usage();
                    std::process::exit(1);
                });
                fail_limit = value.parse().unwrap_or_else(|_| {
                    eprintln!("invalid --fail-limit value: {value}");
                    std::process::exit(1);
                });
            }
            "--suite" => {
                let value = args.next().unwrap_or_else(|| {
                    eprintln!("missing value for --suite");
                    usage();
                    std::process::exit(1);
                });
                suite_filter = Some(value);
            }
            "--dir" => {
                let value = args.next().unwrap_or_else(|| {
                    eprintln!("missing value for --dir");
                    usage();
                    std::process::exit(1);
                });
                conformance_dir = Some(PathBuf::from(value));
            }
            "-h" | "--help" => {
                usage();
                std::process::exit(0);
            }
            _ => {
                eprintln!("unknown argument: {arg}");
                usage();
                std::process::exit(1);
            }
        }
    }

    Options {
        format,
        fail_limit,
        suite_filter: suite_filter.or_else(|| {
            env::var("CONFORMANCE_SUITE")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        }),
        conformance_dir,
    }
}

fn usage() {
    eprintln!(
        "Usage: conformance_report [--json] [--fail-limit N] [--suite NAME] [--dir PATH]\n\
Options:\n\
  --json           Output JSON summary\n\
  --fail-limit N   Limit number of failure details (default: 20)\n\
  --suite NAME     Only run suites matching NAME\n\
  --dir PATH       Override conformance fixture root (or use CONFORMANCE_DIR)\n\
Environment:\n\
  CONFORMANCE_DIR=/path/to/conformance\n\
  CONFORMANCE_SUITE=NAME\n\
  -h, --help       Show this help message"
    );
}

fn conformance_root(override_dir: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir;
    }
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
    files.sort();
    files
}

fn evaluate_test(
    ocl: &Ocl<EmptyMetamodel>,
    ctx: &EmptyContext,
    test: &TestCase,
) -> Result<(), String> {
    let result = ocl.evaluate(&test.expression, ctx);
    let expected = &test.expected;
    match expected {
        ExpectedValue::Boolean { value } => assert_value(result, OclValue::Boolean(*value)),
        ExpectedValue::Integer { value } => assert_value(result, OclValue::Integer(*value)),
        ExpectedValue::Real { value } => assert_value(result, OclValue::Real(*value)),
        ExpectedValue::String { value } => assert_value(result, OclValue::String(value.clone())),
        ExpectedValue::UnlimitedNatural { value } => {
            assert_value(result, OclValue::UnlimitedNatural(*value))
        }
        ExpectedValue::Bag { value } => {
            assert_value(result, OclValue::Bag(json_values(value.clone())))
        }
        ExpectedValue::Set { value } => {
            assert_value(result, OclValue::Set(json_values(value.clone())))
        }
        ExpectedValue::OrderedSet { value } => {
            assert_value(result, OclValue::OrderedSet(json_values(value.clone())))
        }
        ExpectedValue::Sequence { value } => {
            assert_value(result, OclValue::Sequence(json_values(value.clone())))
        }
        ExpectedValue::Tuple { value } => {
            assert_value(result, OclValue::Tuple(json_tuple(value.clone())))
        }
        ExpectedValue::EnumLiteral { type_name, literal } => assert_value(
            result,
            OclValue::EnumLiteral {
                type_name: type_name.clone(),
                literal: literal.clone(),
            },
        ),
        ExpectedValue::Expression { expression } => {
            let expected = ocl.evaluate(expression, ctx);
            assert_expression_result(result, expected)
        }
        ExpectedValue::ContainsAll { expression } => {
            let expected = ocl.evaluate(expression, ctx);
            assert_contains_all(result, expected)
        }
        ExpectedValue::Null => assert_value(result, OclValue::Null),
        ExpectedValue::Invalid => assert_value(result, OclValue::Invalid),
    }
}

fn json_values(values: Vec<serde_json::Value>) -> Vec<OclValue> {
    values.into_iter().map(json_to_value).collect()
}

fn json_tuple(values: HashMap<String, serde_json::Value>) -> HashMap<String, OclValue> {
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

fn assert_value(result: Result<OclValue, ocl::OclError>, expected: OclValue) -> Result<(), String> {
    match result {
        Ok(actual) => {
            if compare_values(&expected, &actual) {
                Ok(())
            } else {
                Err(format!("expected {expected:?} but got {actual:?}"))
            }
        }
        Err(err) => Err(format!("expected {expected:?} but got error {err:?}")),
    }
}

fn assert_expression_result(
    result: Result<OclValue, ocl::OclError>,
    expected: Result<OclValue, ocl::OclError>,
) -> Result<(), String> {
    match (result, expected) {
        (Ok(actual), Ok(expected)) => {
            if compare_values(&expected, &actual) {
                Ok(())
            } else {
                Err(format!("expected {expected:?} but got {actual:?}"))
            }
        }
        (Err(err), _) => Err(format!("expected expression result but got error {err:?}")),
        (_, Err(err)) => Err(format!("failed to evaluate expected expression: {err:?}")),
    }
}

fn assert_contains_all(
    result: Result<OclValue, ocl::OclError>,
    expected: Result<OclValue, ocl::OclError>,
) -> Result<(), String> {
    let expected = match expected {
        Ok(value) => value,
        Err(err) => return Err(format!("failed to evaluate expected collection: {err:?}")),
    };
    let actual = match result {
        Ok(value) => value,
        Err(err) => return Err(format!("expected collection result but got error {err:?}")),
    };
    let (expected_kind, expected_values) = match collection_parts(&expected) {
        Some(parts) => parts,
        None => return Err(format!("expected collection but got {expected:?}")),
    };
    let (actual_kind, actual_values) = match collection_parts(&actual) {
        Some(parts) => parts,
        None => return Err(format!("expected collection but got {actual:?}")),
    };
    if expected_kind != actual_kind {
        return Err(format!("expected {expected_kind} but got {actual_kind}"));
    }
    if compare_multiset(expected_values, actual_values) {
        Ok(())
    } else {
        Err(format!("expected {expected_kind} to match elements"))
    }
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

fn print_text_summary(summaries: &[SuiteSummary], failures: &[Failure], limit: usize) {
    let total_tests: usize = summaries.iter().map(|s| s.total).sum();
    let total_passed: usize = summaries.iter().map(|s| s.passed).sum();
    let total_failed: usize = summaries.iter().map(|s| s.failed).sum();

    let name_width = summaries
        .iter()
        .map(|s| s.name.len())
        .max()
        .unwrap_or(5)
        .max("Suite".len());

    println!(
        "{:<width$}  {:>6}  {:>6}  {:>6}  {:>6}",
        "Suite",
        "Total",
        "Pass",
        "Fail",
        "Rate",
        width = name_width
    );
    println!(
        "{:<width$}  {:>6}  {:>6}  {:>6}  {:>6}",
        "-".repeat(name_width),
        "------",
        "------",
        "------",
        "------",
        width = name_width
    );

    let mut sorted = summaries.to_vec();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    for suite in sorted {
        let rate = if suite.total == 0 {
            0.0
        } else {
            (suite.passed as f64 / suite.total as f64) * 100.0
        };
        println!(
            "{:<width$}  {:>6}  {:>6}  {:>6}  {:>5.1}%",
            suite.name,
            suite.total,
            suite.passed,
            suite.failed,
            rate,
            width = name_width
        );
    }

    let overall_rate = if total_tests == 0 {
        0.0
    } else {
        (total_passed as f64 / total_tests as f64) * 100.0
    };
    println!();
    println!(
        "Total: {total_tests}  Passed: {total_passed}  Failed: {total_failed}  Rate: {overall_rate:.1}%"
    );

    if total_failed > 0 && limit > 0 {
        println!();
        println!("Failures (showing up to {limit}):");
        for failure in failures.iter().take(limit) {
            println!("- {}: {}", failure.label, failure.reason);
        }
    }
}

fn print_json_summary(summaries: &[SuiteSummary], failures: &[Failure], limit: usize) {
    let total_tests: usize = summaries.iter().map(|s| s.total).sum();
    let total_passed: usize = summaries.iter().map(|s| s.passed).sum();
    let total_failed: usize = summaries.iter().map(|s| s.failed).sum();
    let overall_rate = if total_tests == 0 {
        0.0
    } else {
        (total_passed as f64 / total_tests as f64) * 100.0
    };

    let suites: Vec<serde_json::Value> = summaries
        .iter()
        .map(|suite| {
            let rate = if suite.total == 0 {
                0.0
            } else {
                (suite.passed as f64 / suite.total as f64) * 100.0
            };
            serde_json::json!({
                "suite": suite.name,
                "total": suite.total,
                "passed": suite.passed,
                "failed": suite.failed,
                "rate": rate,
            })
        })
        .collect();

    let failure_values: Vec<serde_json::Value> = failures
        .iter()
        .take(limit)
        .map(|failure| {
            serde_json::json!({
                "label": failure.label,
                "reason": failure.reason,
            })
        })
        .collect();

    let payload = serde_json::json!({
        "total": total_tests,
        "passed": total_passed,
        "failed": total_failed,
        "rate": overall_rate,
        "suites": suites,
        "failures": failure_values,
    });

    println!("{payload}");
}