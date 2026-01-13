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
    "true": re.compile(
        r"assertResultTrue\s*\(\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
        re.DOTALL,
    ),
    "false": re.compile(
        r"assertResultFalse\s*\(\s*\"(?P<expr>(?:\\\\.|[^\"\\\\])*)\"\s*\)",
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
    raw = strip_wrapped_parens(raw.strip())
    raw = strip_casts(raw)
    raw = strip_wrapped_parens(raw)

    char_value = parse_char_literal(raw)
    if char_value is not None:
        return {"type": "String", "value": char_value}

    match = re.match(r"ValueUtil\.createEnumValue\((.*)\)", raw)
    if match:
        args = split_args(match.group(1))
        if len(args) == 1:
            enum = parse_enum_literal_token(args[0])
            if enum is not None:
                return enum
        elif len(args) >= 2:
            type_name = parse_type_name(args[0])
            literal, inferred_type = parse_enum_literal_name(args[1])
            if literal is None:
                return None
            if type_name is None:
                type_name = inferred_type
            if type_name is None:
                return None
            return {"type": "EnumLiteral", "type_name": type_name, "literal": literal}

    enum = parse_enum_literal_token(raw)
    if enum is not None:
        return enum

    match = re.match(r"([A-Za-z_][A-Za-z0-9_$.]*)\.(get|getByName|getByLiteral)\((.*)\)", raw)
    if match:
        type_name = parse_type_name(match.group(1))
        if type_name is not None:
            literal, _ = parse_enum_literal_name(match.group(3).strip())
            if literal is not None:
                return {"type": "EnumLiteral", "type_name": type_name, "literal": literal}

    match = re.match(r"ValueUtil\.createTupleValue\((.*)\)", raw)
    if match:
        args = split_args(match.group(1))
        for idx in range(len(args) - 1):
            names = parse_string_list_expression(args[idx])
            if names is None:
                continue
            values = parse_list_expression(args[idx + 1])
            if values is None:
                continue
            if len(names) != len(values):
                return None
            return {"type": "Tuple", "value": dict(zip(names, values))}

    match = re.match(r"ValueUtil\.create(Boolean|Integer|Real|String)Value\((.*)\)", raw)
    if match:
        kind = match.group(1)
        inner = match.group(2).strip()
        expected = parse_expected(inner)
        if expected is None:
            return None
        if expected.get("type") == kind:
            return expected
        if kind == "Real" and expected.get("type") == "Integer":
            return {"type": "Real", "value": float(expected.get("value"))}

    match = re.match(r"(Boolean|Integer|Real|String)Value\.valueOf\((.*)\)", raw)
    if match:
        kind = match.group(1)
        expected = parse_expected(match.group(2).strip())
        if expected is None:
            return None
        if expected.get("type") == kind:
            return expected
        if kind == "Real" and expected.get("type") == "Integer":
            return {"type": "Real", "value": float(expected.get("value"))}

    match = re.match(r"Character\.valueOf\((.*)\)", raw)
    if match:
        char_value = parse_char_literal(match.group(1))
        if char_value is not None:
            return {"type": "String", "value": char_value}

    match = re.match(r"new\s+Character\((.*)\)", raw)
    if match:
        char_value = parse_char_literal(match.group(1))
        if char_value is not None:
            return {"type": "String", "value": char_value}

    match = re.match(r"ValueUtil\.createCollectionValue\(([^,]+),\s*(.*)\)", raw)
    if match:
        kind = collection_kind_from_token(match.group(1))
        if kind is None:
            return None
        inner = match.group(2).strip()
        if not inner:
            return {"type": kind, "value": []}
        args = split_args(inner)
        if len(args) == 1:
            values = parse_list_expression(args[0])
            if values is not None:
                return {"type": kind, "value": values}
        values = parse_list_items(args)
        if values is None:
            return None
        return {"type": kind, "value": values}

    match = re.match(r"Collections\.nCopies\((\d+)\s*,\s*(.*)\)", raw)
    if match:
        count = int(match.group(1))
        expected = parse_expected(match.group(2))
        if expected is None:
            return None
        value = expected_to_json(expected)
        if value is None:
            return None
        return {"type": "Sequence", "value": [value for _ in range(count)]}

    match = re.match(r"List\.(?:<[^>]+>)?of\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        items = split_args(inner) if inner else []
        values = parse_list_items(items)
        if values is None:
            return None
        return {"type": "Sequence", "value": values}
    match = re.match(r"Set\.(?:<[^>]+>)?of\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        items = split_args(inner) if inner else []
        values = parse_list_items(items)
        if values is None:
            return None
        return {"type": "Set", "value": values}

    match = re.match(r"Collections\.(?:<[^>]+>)?emptyCollection\(\)", raw)
    if match:
        return {"type": "Sequence", "value": []}
    match = re.match(r"Collections\.(?:<[^>]+>)?emptySet\(\)", raw)
    if match:
        return {"type": "Set", "value": []}
    match = re.match(r"Collections\.(?:<[^>]+>)?emptyList\(\)", raw)
    if match:
        return {"type": "Sequence", "value": []}
    if raw == "Collections.EMPTY_SET":
        return {"type": "Set", "value": []}
    if raw == "Collections.EMPTY_LIST":
        return {"type": "Sequence", "value": []}
    match = re.match(r"ECollections\.emptyEList\(\)", raw)
    if match:
        return {"type": "Sequence", "value": []}
    match = re.match(r"ECollections\.singletonEList\((.*)\)", raw)
    if match:
        values = parse_list_items([match.group(1)])
        if values is None:
            return None
        return {"type": "Sequence", "value": values}
    match = re.match(r"ECollections\.asEList\((.*)\)", raw)
    if match:
        values = parse_list_expression(match.group(1))
        if values is not None:
            return {"type": "Sequence", "value": values}
    match = re.match(r"Collections\.(?:<[^>]+>)?emptySortedSet\(\)", raw)
    if match:
        return {"type": "Set", "value": []}
    match = re.match(r"Collections\.(?:<[^>]+>)?emptyNavigableSet\(\)", raw)
    if match:
        return {"type": "Set", "value": []}

    match = re.match(r"ValueUtil\.create(Bag|Set|OrderedSet|Sequence)Value\((.*)\)", raw)
    if match:
        kind = match.group(1)
        args = split_args(match.group(2))
        if not args:
            return {"type": kind, "value": []}
        start = 1 if len(args) > 1 else 0
        tail = args[start:]
        if len(tail) == 1:
            values = parse_list_expression(tail[0])
            if values is not None:
                return {"type": kind, "value": values}
        values = parse_list_items(tail)
        if values is None:
            return None
        return {"type": kind, "value": values}

    match = re.match(
        r"new\s+(ArrayList|LinkedList|Vector)\s*(?:<[^>]*>)?\s*\((.*)\)",
        raw,
    )
    if match:
        inner = match.group(2).strip()
        if not inner:
            return {"type": "Sequence", "value": []}
        expected = parse_expected(inner)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return {"type": "Sequence", "value": expected.get("value", [])}
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": "Sequence", "value": values}

    match = re.match(
        r"new\s+(HashSet|LinkedHashSet|TreeSet)\s*(?:<[^>]*>)?\s*\((.*)\)",
        raw,
    )
    if match:
        inner = match.group(2).strip()
        if not inner:
            return {"type": "Set", "value": []}
        expected = parse_expected(inner)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return {"type": "Set", "value": expected.get("value", [])}
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": "Set", "value": values}

    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableList\((.*)\)", raw)
    if match:
        inner = match.group(1)
        expected = parse_expected(inner)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return {"type": "Sequence", "value": expected.get("value", [])}
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": "Sequence", "value": values}
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableSet\((.*)\)", raw)
    if match:
        inner = match.group(1)
        expected = parse_expected(inner)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return {"type": "Set", "value": expected.get("value", [])}
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": "Set", "value": values}
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableCollection\((.*)\)", raw)
    if match:
        inner = match.group(1)
        expected = parse_expected(inner)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return expected
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": "Sequence", "value": values}
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableSortedSet\((.*)\)", raw)
    if match:
        inner = match.group(1)
        expected = parse_expected(inner)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return {"type": "Set", "value": expected.get("value", [])}
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": "Set", "value": values}

    if raw == "Boolean.TRUE":
        return {"type": "Boolean", "value": True}
    if raw == "Boolean.FALSE":
        return {"type": "Boolean", "value": False}
    if raw in {"ValueUtil.TRUE_VALUE", "ValueUtil.TRUE", "BooleanValue.TRUE_VALUE"}:
        return {"type": "Boolean", "value": True}
    if raw in {"ValueUtil.FALSE_VALUE", "ValueUtil.FALSE", "BooleanValue.FALSE_VALUE"}:
        return {"type": "Boolean", "value": False}
    if raw in {"ValueUtil.createNullValue()", "ValueUtil.createNullValue"}:
        return {"type": "Null"}
    if raw in {"ValueUtil.createInvalidValue()", "ValueUtil.createInvalidValue"}:
        return {"type": "Invalid"}
    if raw in {"ValueUtil.NULL_VALUE"}:
        return {"type": "Null"}
    if raw in {"ValueUtil.INVALID_VALUE"}:
        return {"type": "Invalid"}
    if raw in {"ValueUtil.INTEGER_ZERO", "IntegerValue.ZERO"}:
        return {"type": "Integer", "value": 0}
    if raw in {"ValueUtil.INTEGER_ONE", "IntegerValue.ONE"}:
        return {"type": "Integer", "value": 1}
    if raw in {"ValueUtil.INTEGER_NEGATIVE_ONE", "ValueUtil.INTEGER_MINUS_ONE", "IntegerValue.MINUS_ONE"}:
        return {"type": "Integer", "value": -1}
    if raw in {"ValueUtil.REAL_ZERO"}:
        return {"type": "Real", "value": 0.0}
    if raw in {"ValueUtil.REAL_ONE"}:
        return {"type": "Real", "value": 1.0}
    if raw in {"ValueUtil.REAL_NEGATIVE_ONE", "ValueUtil.REAL_MINUS_ONE"}:
        return {"type": "Real", "value": -1.0}
    if raw in {"RealValue.ZERO", "RealValue.ONE"}:
        values = {"RealValue.ZERO": 0.0, "RealValue.ONE": 1.0}
        return {"type": "Real", "value": values[raw]}
    if raw in {"RealValue.MINUS_ONE"}:
        return {"type": "Real", "value": -1.0}
    if raw.lower() == "true":
        return {"type": "Boolean", "value": True}
    if raw.lower() == "false":
        return {"type": "Boolean", "value": False}

    match = re.match(r"Boolean\.valueOf\((true|false)\)", raw, re.IGNORECASE)
    if match:
        return {"type": "Boolean", "value": match.group(1).lower() == "true"}

    match = re.match(r"new\s+Boolean\((true|false)\)", raw, re.IGNORECASE)
    if match:
        return {"type": "Boolean", "value": match.group(1).lower() == "true"}

    match = re.match(r"(?:Integer|Long)\.valueOf\(\"?([-+0-9]+)\"?[lL]?\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    match = re.match(r"BigInteger\.valueOf\(([-+0-9]+)\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    if raw in {"BigInteger.ZERO", "BigInteger.ONE", "BigInteger.TEN"}:
        values = {"BigInteger.ZERO": 0, "BigInteger.ONE": 1, "BigInteger.TEN": 10}
        return {"type": "Integer", "value": values[raw]}

    match = re.match(r"new\s+(?:Integer|Long)\(\"?([-+0-9]+)\"?[lL]?\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    match = re.match(r"new\s+BigInteger\(\"?([-+0-9]+)\"?\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    match = re.match(r"ValueUtil\.createIntegerValue\(([-+0-9]+)[lL]?\)", raw)
    if match:
        return {"type": "Integer", "value": int(match.group(1))}

    match = re.match(r"ValueUtil\.createBooleanValue\((true|false)\)", raw, re.IGNORECASE)
    if match:
        return {"type": "Boolean", "value": match.group(1).lower() == "true"}

    match = re.match(
        r"(?:Double|Float)\.valueOf\(\"?([-+0-9.]+(?:[eE][-+]?\d+)?)\"?\s*[dDfF]?\)",
        raw,
    )
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    match = re.match(
        r"BigDecimal\.valueOf\(([-+0-9.]+(?:[eE][-+]?\d+)?)\s*[dDfF]?\)",
        raw,
    )
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    if raw in {"BigDecimal.ZERO", "BigDecimal.ONE", "BigDecimal.TEN"}:
        values = {"BigDecimal.ZERO": 0.0, "BigDecimal.ONE": 1.0, "BigDecimal.TEN": 10.0}
        return {"type": "Real", "value": values[raw]}

    match = re.match(
        r"new\s+(?:Double|Float)\(\"?([-+0-9.]+(?:[eE][-+]?\d+)?)\"?\s*[dDfF]?\)",
        raw,
    )
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    match = re.match(
        r"new\s+BigDecimal\(\"?([-+0-9.]+(?:[eE][-+]?\d+)?)\"?\)",
        raw,
    )
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    match = re.match(
        r"ValueUtil\.createRealValue\(([-+0-9.]+(?:[eE][-+]?\d+)?)\s*[dDfF]?\)",
        raw,
    )
    if match:
        return {"type": "Real", "value": float(match.group(1))}

    match = re.match(r"ValueUtil\.createStringValue\(\"((?:\\.|[^\"\\])*)\"\)", raw)
    if match:
        return {"type": "String", "value": unescape_java(match.group(1))}

    match = re.match(r"String\.valueOf\(\"((?:\\.|[^\"\\])*)\"\)", raw)
    if match:
        return {"type": "String", "value": unescape_java(match.group(1))}

    match = re.match(r"String\.valueOf\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        char_value = parse_char_literal(inner)
        if char_value is not None:
            return {"type": "String", "value": char_value}
        expected = parse_expected(inner)
        if expected is None:
            return None
        value = expected_to_string(expected)
        if value is None:
            return None
        return {"type": "String", "value": value}

    match = re.match(r"Character\.toString\((.*)\)", raw)
    if match:
        char_value = parse_char_literal(match.group(1))
        if char_value is not None:
            return {"type": "String", "value": char_value}

    match = re.match(r"new\s+String\(\"((?:\\.|[^\"\\])*)\"\)", raw)
    if match:
        return {"type": "String", "value": unescape_java(match.group(1))}

    match = re.fullmatch(r"[-+]?\d+[lL]?", raw)
    if match:
        return {"type": "Integer", "value": int(raw[:-1] if raw[-1] in "lL" else raw)}

    match = re.fullmatch(r"[-+]?(?:\d+\.\d*|\d*\.\d+|\d+)(?:[eE][-+]?\d+)?[dDfF]?", raw)
    if match:
        core = raw.rstrip("dDfF")
        if "." in core or "e" in core.lower() or raw[-1] in "dDfF":
            return {"type": "Real", "value": float(core)}

    if raw == "CollectionUtil.createNewBag()":
        return {"type": "Bag", "value": []}
    if raw == "CollectionUtil.createNewSet()":
        return {"type": "Set", "value": []}
    if raw == "CollectionUtil.createNewOrderedSet()":
        return {"type": "OrderedSet", "value": []}
    if raw == "CollectionUtil.createNewSequence()":
        return {"type": "Sequence", "value": []}

    match = re.match(r"Collections\.(?:<[^>]+>)?emptySet\(\)", raw)
    if match:
        return {"type": "Set", "value": []}
    match = re.match(r"Collections\.(?:<[^>]+>)?emptyList\(\)", raw)
    if match:
        return {"type": "Sequence", "value": []}

    if raw in {
        "ValueUtil.UNLIMITED_VALUE",
        "IntegerValue.UNLIMITED_VALUE",
        "UnlimitedNaturalValue.UNLIMITED_VALUE",
        "UnlimitedNaturalValue.UNLIMITED",
    }:
        return {"type": "UnlimitedNatural", "value": None}

    match = re.match(r"ValueUtil\.createUnlimitedNaturalValue\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        if inner in {
            "ValueUtil.UNLIMITED_VALUE",
            "IntegerValue.UNLIMITED_VALUE",
            "UnlimitedNaturalValue.UNLIMITED_VALUE",
            "UnlimitedNaturalValue.UNLIMITED",
        }:
            return {"type": "UnlimitedNatural", "value": None}
        match_value = re.match(r"[-+0-9]+", inner)
        if match_value:
            return {"type": "UnlimitedNatural", "value": int(match_value.group(0))}

    if raw == "null":
        return {"type": "Null"}

    match = re.match(r"CollectionUtil\.createNew(Set|Bag|OrderedSet|Sequence)\((.*)\)", raw)
    if match:
        kind = match.group(1)
        inner = match.group(2).strip()
        if not inner:
            return {"type": kind, "value": []}
        values = parse_list_expression(inner)
        if values is not None:
            return {"type": kind, "value": values}
        items = split_args(inner)
        values = parse_list_items(items)
        if values is None:
            return None
        return {"type": kind, "value": values}

    match = re.match(r"Collections\.(?:<[^>]+>)?singleton\((.*)\)", raw)
    if match:
        values = parse_list_items([match.group(1)])
        if values is None:
            return None
        return {"type": "Set", "value": values}

    values = parse_list_expression(raw)
    if values is not None:
        return {"type": "Sequence", "value": values}

    match = STRING_RE.match(raw)
    if match:
        return {"type": "String", "value": unescape_java(match.group(1))}

    return None


def parse_list_expression(raw: str):
    raw = raw.strip()
    values = parse_array_expression(raw)
    if values is not None:
        return values
    match = re.match(r"ValueUtil\.createCollectionValue\(([^,]+),\s*(.*)\)", raw)
    if match:
        expected = parse_expected(raw)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return expected.get("value", [])
    match = re.match(r"ValueUtil\.create(Bag|Set|OrderedSet|Sequence)Value\((.*)\)", raw)
    if match:
        expected = parse_expected(raw)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return expected.get("value", [])
    match = re.match(r"CollectionUtil\.createNew(Set|Bag|OrderedSet|Sequence)\((.*)\)", raw)
    if match:
        expected = parse_expected(raw)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return expected.get("value", [])
    match = re.match(r"Collections\.nCopies\((\d+)\s*,\s*(.*)\)", raw)
    if match:
        count = int(match.group(1))
        expected = parse_expected(match.group(2))
        if expected is None:
            return None
        value = expected_to_json(expected)
        if value is None:
            return None
        return [value for _ in range(count)]
    match = re.match(r"List\.(?:<[^>]+>)?of\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        items = split_args(inner) if inner else []
        return parse_list_items(items)
    match = re.match(r"Set\.(?:<[^>]+>)?of\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        items = split_args(inner) if inner else []
        return parse_list_items(items)
    match = re.match(r"Collections\.(?:<[^>]+>)?emptyList\(\)", raw)
    if match:
        return []
    match = re.match(r"Collections\.(?:<[^>]+>)?emptyCollection\(\)", raw)
    if match:
        return []
    match = re.match(r"Collections\.(?:<[^>]+>)?emptySet\(\)", raw)
    if match:
        return []
    if raw == "Collections.EMPTY_SET":
        return []
    if raw == "Collections.EMPTY_LIST":
        return []
    match = re.match(r"ECollections\.emptyEList\(\)", raw)
    if match:
        return []
    match = re.match(r"ECollections\.singletonEList\((.*)\)", raw)
    if match:
        return parse_list_items([match.group(1)])
    match = re.match(r"ECollections\.asEList\((.*)\)", raw)
    if match:
        return parse_list_expression(match.group(1))
    match = re.match(r"Collections\.(?:<[^>]+>)?emptySortedSet\(\)", raw)
    if match:
        return []
    match = re.match(r"Collections\.(?:<[^>]+>)?emptyNavigableSet\(\)", raw)
    if match:
        return []
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableList\((.*)\)", raw)
    if match:
        return parse_list_expression(match.group(1))
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableSet\((.*)\)", raw)
    if match:
        return parse_list_expression(match.group(1))
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableCollection\((.*)\)", raw)
    if match:
        return parse_list_expression(match.group(1))
    match = re.match(r"Collections\.(?:<[^>]+>)?unmodifiableSortedSet\((.*)\)", raw)
    if match:
        return parse_list_expression(match.group(1))
    match = re.match(
        r"new\s+(ArrayList|LinkedList|Vector)\s*(?:<[^>]*>)?\s*\((.*)\)",
        raw,
    )
    if match:
        expected = parse_expected(raw)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return expected.get("value", [])
    match = re.match(
        r"new\s+(HashSet|LinkedHashSet|TreeSet)\s*(?:<[^>]*>)?\s*\((.*)\)",
        raw,
    )
    if match:
        expected = parse_expected(raw)
        if expected is not None and expected.get("type") in {"Bag", "Set", "OrderedSet", "Sequence"}:
            return expected.get("value", [])
    match = re.match(r"Arrays\.(?:<[^>]+>)?asList\((.*)\)", raw)
    if match:
        inner = match.group(1).strip()
        values = parse_array_expression(inner)
        if values is not None:
            return values
        items = split_args(inner)
        return parse_list_items(items)
    match = re.match(r"Collections\.(?:<[^>]+>)?singletonList\((.*)\)", raw)
    if match:
        return parse_list_items([match.group(1)])
    match = re.match(r"Collections\.(?:<[^>]+>)?singleton\((.*)\)", raw)
    if match:
        return parse_list_items([match.group(1)])
    return None


def parse_array_expression(raw: str):
    match = re.match(
        r"new\s+[A-Za-z0-9_$.<>]+\s*\[\]\s*\{(.*)\}", raw, re.DOTALL
    )
    if match:
        items = split_args(match.group(1))
        return parse_list_items(items)
    return None


def strip_casts(raw: str) -> str:
    while True:
        match = re.match(
            r"\(\s*[A-Za-z_][A-Za-z0-9_$.<>\[\]]*\s*\)\s*(.+)$",
            raw,
        )
        if match:
            raw = match.group(1).strip()
            continue
        return raw


def strip_wrapped_parens(raw: str) -> str:
    while raw.startswith("(") and raw.endswith(")"):
        depth = 0
        wraps = True
        for idx, ch in enumerate(raw):
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
                if depth == 0 and idx != len(raw) - 1:
                    wraps = False
                    break
        if wraps and depth == 0:
            raw = raw[1:-1].strip()
        else:
            break
    return raw


def parse_char_literal(raw: str):
    match = re.match(r"'((?:\\.|[^'\\])*)'$", raw.strip())
    if not match:
        return None
    value = unescape_java(match.group(1))
    if len(value) != 1:
        return None
    return value


def parse_enum_literal_token(raw: str):
    match = re.match(
        r"([A-Za-z_][A-Za-z0-9_$.]*)\s*(?:\\.|::)\s*([A-Za-z_][A-Za-z0-9_]*)$",
        raw.strip(),
    )
    if match:
        type_name = parse_type_name(match.group(1))
        if type_name is None:
            return None
        literal = match.group(2)
        if literal.endswith("_LITERAL"):
            literal = literal[: -len("_LITERAL")]
        return {"type": "EnumLiteral", "type_name": type_name, "literal": literal}
    return None


def parse_enum_literal_name(token: str):
    token = token.strip()
    enum = parse_enum_literal_token(token)
    if enum is not None:
        return enum.get("literal"), enum.get("type_name")
    match = STRING_RE.match(token)
    if match:
        return unescape_java(match.group(1)), None
    match = re.match(r"([A-Za-z_][A-Za-z0-9_]*)_LITERAL$", token)
    if match:
        return match.group(1), None
    if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", token):
        return token, None
    return None, None


def parse_type_name(token: str):
    token = token.strip()
    if token.endswith(".class"):
        token = token[:-6]
    token = token.split("::")[-1]
    if not re.match(r"^[A-Za-z_][A-Za-z0-9_$.]*$", token):
        return None
    parts = token.split(".")
    if parts and parts[-1] == "Literals":
        parts = parts[:-1]
    if not parts:
        return None
    return parts[-1]


def parse_string_list_expression(raw: str):
    values = parse_list_expression(raw)
    if values is None:
        return None
    names = []
    for value in values:
        if isinstance(value, str):
            names.append(value)
        else:
            return None
    return names


def collection_kind_from_token(token: str) -> str | None:
    upper = token.upper()
    if "ORDERED_SET" in upper or "ORDEREDSET" in upper:
        return "OrderedSet"
    if "SEQUENCE" in upper:
        return "Sequence"
    if "BAG" in upper:
        return "Bag"
    if "SET" in upper:
        return "Set"
    return None


def parse_list_items(items):
    values = []
    for item in items:
        if not item:
            continue
        expected = parse_expected(item)
        if expected is None:
            return None
        value = expected_to_json(expected)
        if value is None:
            return None
        values.append(value)
    return values


def expected_to_json(expected):
    kind = expected.get("type")
    if kind in {"Boolean", "Integer", "Real", "String"}:
        return expected.get("value")
    if kind == "Null":
        return {"type": "Null"}
    if kind == "UnlimitedNatural":
        return {"type": "UnlimitedNatural", "value": expected.get("value")}
    if kind == "Invalid":
        return {"type": "Invalid"}
    if kind in {"Bag", "Set", "OrderedSet", "Sequence"}:
        return {"type": kind, "value": expected.get("value", [])}
    if kind == "Tuple":
        return {"type": "Tuple", "value": expected.get("value", {})}
    if kind == "EnumLiteral":
        return {
            "type": "EnumLiteral",
            "type_name": expected.get("type_name"),
            "literal": expected.get("literal"),
        }
    return None


def expected_to_string(expected):
    kind = expected.get("type")
    if kind == "Boolean":
        return "true" if expected.get("value") else "false"
    if kind == "Integer":
        value = expected.get("value")
        return str(value) if value is not None else None
    if kind == "Real":
        value = expected.get("value")
        return str(value) if value is not None else None
    if kind == "String":
        return expected.get("value")
    if kind == "UnlimitedNatural":
        value = expected.get("value")
        if value is None:
            return "*"
        return str(value)
    if kind == "Null":
        return "null"
    if kind == "Invalid":
        return "invalid"
    if kind == "EnumLiteral":
        return expected.get("literal")
    return None


def split_args(text: str):
    args = []
    current = []
    depth = 0
    brace_depth = 0
    bracket_depth = 0
    in_string = False
    escape = False
    for ch in text:
        if in_string:
            current.append(ch)
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_string = False
            continue

        if ch == '"':
            in_string = True
            current.append(ch)
            continue

        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        elif ch == "{":
            brace_depth += 1
        elif ch == "}":
            brace_depth = max(0, brace_depth - 1)
        elif ch == "[":
            bracket_depth += 1
        elif ch == "]":
            bracket_depth = max(0, bracket_depth - 1)

        if ch == "," and depth == 0 and brace_depth == 0 and bracket_depth == 0:
            args.append("".join(current).strip())
            current = []
            continue
        current.append(ch)

    tail = "".join(current).strip()
    if tail:
        args.append(tail)
    return args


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


def dedupe_test_names(tests):
    seen = {}
    used = set()
    for test in tests:
        name = test.get("name")
        if not isinstance(name, str):
            continue
        base = name
        count = seen.get(base, 0) + 1
        seen[base] = count
        if count > 1:
            name = f"{base}#{count}"
        while name in used:
            count += 1
            name = f"{base}#{count}"
        test["name"] = name
        used.add(name)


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
            elif kind == "true":
                expr = unescape_java(match.group("expr"))
                tests.append(
                    {
                        "name": f"result::{expr}",
                        "expression": expr,
                        "expected": {"type": "Boolean", "value": True},
                    }
                )
            elif kind == "false":
                expr = unescape_java(match.group("expr"))
                tests.append(
                    {
                        "name": f"result::{expr}",
                        "expression": expr,
                        "expected": {"type": "Boolean", "value": False},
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
    dedupe_test_names(tests)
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
