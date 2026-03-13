// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![allow(clippy::option_if_let_else)]
//! CLI helper for evaluating OCL expressions.
//!
//! Provide an expression as arguments, pass `--file` to read from disk, or pipe
//! stdin. Use `--iterations` for repeated evaluation and `--quiet` to suppress
//! output.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::process;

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

fn usage() {
    eprintln!(
        "Usage: ocl_eval [OPTIONS] <expression>\n\
Options:\n\
  --file <PATH>        Read the expression from a file\n\
  -n, --iterations <N>  Evaluate the expression N times (default: 1)\n\
  --quiet, --no-output  Suppress output\n\
  -h, --help            Show this help message"
    );
}

fn read_stdin() -> io::Result<String> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    Ok(input)
}

fn main() {
    let mut args = env::args().skip(1);
    let mut iterations: usize = 1;
    let mut quiet = false;
    let mut expr_parts = Vec::new();
    let mut expr_file: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--file" => {
                let value = args.next().unwrap_or_else(|| {
                    eprintln!("missing value for {arg}");
                    usage();
                    process::exit(1);
                });
                expr_file = Some(value);
            }
            "-n" | "--iterations" => {
                let value = args.next().unwrap_or_else(|| {
                    eprintln!("missing value for {arg}");
                    usage();
                    process::exit(1);
                });
                iterations = value.parse().unwrap_or_else(|_| {
                    eprintln!("invalid iterations value: {value}");
                    process::exit(1);
                });
                if iterations == 0 {
                    eprintln!("iterations must be >= 1");
                    process::exit(1);
                }
            }
            "--quiet" | "--no-output" => quiet = true,
            "-h" | "--help" => {
                usage();
                return;
            }
            "--" => {
                expr_parts.extend(args);
                break;
            }
            _ => expr_parts.push(arg),
        }
    }

    if expr_file.is_some() && !expr_parts.is_empty() {
        eprintln!("expression argument provided with --file");
        usage();
        process::exit(1);
    }

    let expr = if let Some(path) = expr_file {
        match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(err) => {
                eprintln!("failed to read file {path}: {err}");
                process::exit(1);
            }
        }
    } else if expr_parts.is_empty() {
        match read_stdin() {
            Ok(input) => input,
            Err(err) => {
                eprintln!("failed to read stdin: {err}");
                process::exit(1);
            }
        }
    } else {
        expr_parts.join(" ")
    };

    let expr = expr.trim();
    if expr.is_empty() {
        usage();
        process::exit(1);
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let helper = ocl.create_helper();
    let expr_ast = match helper.create_query(expr) {
        Ok(expr) => expr,
        Err(err) => {
            eprintln!("parse error: {err}");
            process::exit(1);
        }
    };
    let query = ocl.create_query(&expr_ast);
    let ctx = EmptyContext;
    let mut last = OclValue::Null;
    for _ in 0..iterations {
        match query.evaluate(&ctx) {
            Ok(value) => last = value,
            Err(err) => {
                eprintln!("eval error: {err}");
                process::exit(1);
            }
        }
    }

    if !quiet {
        println!("{last:?}");
    }
}