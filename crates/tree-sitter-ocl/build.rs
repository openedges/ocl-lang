// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=grammar.js");
    println!("cargo:rerun-if-changed=src/parser.c");
    println!("cargo:rerun-if-changed=src/scanner.c");
    println!("cargo:rerun-if-changed=src/grammar.json");
    println!("cargo:rerun-if-changed=src/node-types.json");
    println!("cargo:rustc-check-cfg=cfg(ts_has_parser)");
    println!("cargo:rustc-check-cfg=cfg(ts_missing_parser)");

    let parser_path = Path::new("src/parser.c");
    let scanner_path = Path::new("src/scanner.c");

    if parser_path.exists() {
        println!("cargo:rustc-cfg=ts_has_parser");
        let mut build = cc::Build::new();
        build.file(parser_path).include("src");
        if scanner_path.exists() {
            build.file(scanner_path);
        }
        build.compile("tree-sitter-ocl");
    } else {
        println!("cargo:rustc-cfg=ts_missing_parser");
        println!("cargo:warning=tree-sitter-ocl parser.c missing. Run `tree-sitter generate` in crates/tree-sitter-ocl.");
    }
}