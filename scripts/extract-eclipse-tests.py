#!/usr/bin/env python3
import argparse
import json
import os
import re
from pathlib import Path

STRING_RE = re.compile(r'"((?:\\.|[^"\\])*)"')

PATTERNS = {
    "expression": re.compile(
        r"assertExpressionResults\s*\(\s*\"(?P<expected>(?:\\\\.|[^\"\\\\])*)\"\s*,\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
        re.DOTALL,
    ),
    "invalid": re.compile(
        r"assertResultInvalid\s*\(\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
        re.DOTALL,
    ),
    "null": re.compile(
        r"assertResultNull\s*\(\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
        re.DOTALL,
    ),
    "contains_all": re.compile(
        r"assertResultContainsAll\s*\(\s*\"(?P<expected>(?:\\\\.|[^\"\\\\])*)\"\s*,\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
        re.DOTALL,
    ),
    "result": re.compile(
        r"assertResult\s*\(\s*(?P<expected>[^,]+?)\s*,\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
        re.DOTALL,
    ),
}


def unescape_java(s: str) -> str:
    return bytes(s, "utf-8").decode("unicode_escape")


def parse_expected(raw: str):
    raw = raw.strip()

    if raw == "Boolean.TRUE":
        return {"type": "Boolean", "value": True}
    if raw == "Boolean.FALSE":
        return {"type": "Boolean", "value": False}

    match = re.match(r"(?:Integer|Long)\.valueOf\(([-0-9]+)\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    match = re.match(r"new\s+(?:Integer|Long)\(([-0-9]+)\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    match = re.match(r"Double\.valueOf\(([-0-9.]+)\)", raw)
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    match = re.match(r"new\s+Double\(([-0-9.]+)\)", raw)
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    if raw == "CollectionUtil.createNewBag()":
        return {"type": "Bag", "value": []}
    if raw == "CollectionUtil.createNewSet()":
        return {"type": "Set", "value": []}
    if raw == "CollectionUtil.createNewOrderedSet()":
        return {"type": "OrderedSet", "value": []}
    if raw == "CollectionUtil.createNewSequence()":
        return {"type": "Sequence", "value": []}

    if raw == "Collections.emptySet()":
        return {"type": "Set", "value": []}
    if raw == "Collections.emptyList()":
        return {"type": "Sequence", "value": []}

    if raw == "null":
        return {"type": "Null"}

    match = STRING_RE.match(raw)
    if match:
        return {"type": "String", "value": unescape_java(match.group(1))}

    return None


def strip_comments(content: str) -> str:
    result = []
    i = 0
    length = len(content)
    in_string = False
    in_char = False
    in_line_comment = False
    in_block_comment = False
    escape = False

    while i < length:
        ch = content[i]
        nxt = content[i + 1] if i + 1 < length else ""

        if in_line_comment:
            if ch == "\n":
                in_line_comment = False
                result.append(ch)
            i += 1
            continue

        if in_block_comment:
            if ch == "*" and nxt == "/":
                in_block_comment = False
                i += 2
            else:
                i += 1
            continue

        if in_string:
            result.append(ch)
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_string = False
            i += 1
            continue

        if in_char:
            result.append(ch)
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == "'":
                in_char = False
            i += 1
            continue

        if ch == "/" and nxt == "/":
            in_line_comment = True
            i += 2
            continue

        if ch == "/" and nxt == "*":
            in_block_comment = True
            i += 2
            continue

        if ch == '"':
            in_string = True
        elif ch == "'":
            in_char = True

        result.append(ch)
        i += 1

    return "".join(result)


def find_matching_brace(content: str, start: int) -> int | None:
    depth = 0
    i = start
    length = len(content)
    in_string = False
    in_char = False
    in_line_comment = False
    in_block_comment = False
    escape = False

    while i < length:
        ch = content[i]
        nxt = content[i + 1] if i + 1 < length else ""

        if in_line_comment:
            if ch == "\n":
                in_line_comment = False
            i += 1
            continue

        if in_block_comment:
            if ch == "*" and nxt == "/":
                in_block_comment = False
                i += 2
            else:
                i += 1
            continue

        if in_string:
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_string = False
            i += 1
            continue

        if in_char:
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == "'":
                in_char = False
            i += 1
            continue

        if ch == "/" and nxt == "/":
            in_line_comment = True
            i += 2
            continue

        if ch == "/" and nxt == "*":
            in_block_comment = True
            i += 2
            continue

        if ch == '"':
            in_string = True
            i += 1
            continue

        if ch == "'":
            in_char = True
            i += 1
            continue

        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1

    return None


def remove_option_methods(content: str) -> str:
    method_re = re.compile(r"\bvoid\s+test\w+\s*\([^)]*\)\s*{")
    result = []
    pos = 0
    for match in method_re.finditer(content):
        start = match.start()
        brace_start = content.find("{", match.end() - 1)
        if brace_start == -1:
            continue
        brace_end = find_matching_brace(content, brace_start)
        if brace_end is None:
            continue

        result.append(content[pos:start])
        body = content[brace_start + 1 : brace_end]
        if "EvaluationOptions.setOption" in body:
            pos = brace_end + 1
            continue
        result.append(content[start : brace_end + 1])
        pos = brace_end + 1

    result.append(content[pos:])
    return "".join(result)


def extract_tests(content: str):
    content = strip_comments(content)
    content = remove_option_methods(content)
    tests = []
    for kind, pattern in PATTERNS.items():
        for match in pattern.finditer(content):
            if kind == "expression":
                expected_expr = unescape_java(match.group("expected"))
                expr = unescape_java(match.group("expr"))
                tests.append(
                    {
                        "name": f"expression::{expr}",
                        "expression": expr,
                        "expected": {"type": "Expression", "expression": expected_expr},
                    }
                )
            elif kind == "contains_all":
                expected_expr = unescape_java(match.group("expected"))
                expr = unescape_java(match.group("expr"))
                tests.append(
                    {
                        "name": f"containsAll::{expr}",
                        "expression": expr,
                        "expected": {"type": "ContainsAll", "expression": expected_expr},
                    }
                )
            elif kind == "invalid":
                expr = unescape_java(match.group("expr"))
                tests.append(
                    {
                        "name": f"invalid::{expr}",
                        "expression": expr,
                        "expected": {"type": "Invalid"},
                    }
                )
            elif kind == "null":
                expr = unescape_java(match.group("expr"))
                tests.append(
                    {
                        "name": f"null::{expr}",
                        "expression": expr,
                        "expected": {"type": "Null"},
                    }
                )
            elif kind == "result":
                expected_raw = match.group("expected").strip()
                expr = unescape_java(match.group("expr"))
                expected = parse_expected(expected_raw)
                if expected is None:
                    continue
                tests.append(
                    {
                        "name": f"result::{expr}",
                        "expression": expr,
                        "expected": expected,
                    }
                )
    return tests


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--output", required=True)
    args = parser.parse_args()

    src_root = Path(args.source)
    out_root = Path(args.output)
    out_root.mkdir(parents=True, exist_ok=True)

    java_files = list(src_root.rglob("*Test*.java"))
    if not java_files:
        print("No Java test files found")
        return 1

    total = 0
    for path in java_files:
        content = path.read_text(encoding="utf-8", errors="ignore")
        tests = extract_tests(content)
        if not tests:
            continue
        suite = {
            "suite": path.stem,
            "tests": tests,
        }
        out_path = out_root / f"{path.stem}.json"
        out_path.write_text(json.dumps(suite, indent=2), encoding="utf-8")
        total += len(tests)

    print(f"Extracted {total} tests into {out_root}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
