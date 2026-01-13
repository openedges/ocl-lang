# ocl

Pure Rust implementation of Object Constraint Language (OCL) 2.4 with an
Eclipse OCL compatible API.

Crates.io package name: `ocl-lang` (library crate is `ocl`).

## Cargo Dependency

```toml
[dependencies]
ocl = { package = "ocl-lang", version = "0.1" }
```

## Compatibility Levels

Level 1: Core OCL 2.4 support (expressions, collections/iterators, stdlib, constraints/defs,
null/invalid propagation, metamodel-backed property/operation resolution).

Level 2: Model integration parity (EMF/UML/Pivot + Complete OCL environments).

Level 3: Eclipse tooling parity (IDE/validation/codegen + full upstream suite and perf gates).

Current status: Level 1 is implemented. Extracted Eclipse OCL evaluation fixtures
(`tests/conformance/eclipse`) pass 100% (1,983 tests after the latest import).
Use `cargo run -p ocl-lang --bin conformance_report -- --dir tests/conformance/eclipse`
to recompute counts and pass rate.

## Usage

```rust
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
    fn ocl_type_name(&self) -> &str {
        "OclVoid"
    }
}

let mut ocl = Ocl::new(EmptyMetamodel);
let result = ocl.evaluate("1 + 2", &EmptyContext).unwrap();
assert!(matches!(result, OclValue::Integer(3)));

let expr = ocl.parse_expression("1 + 2").unwrap();
let query = ocl.create_query(&expr);
let result = query.evaluate(&EmptyContext).unwrap();
assert!(matches!(result, OclValue::Integer(3)));

let query = ocl.create_query_from_str("1 + 2").unwrap();
let result = query.evaluate(&EmptyContext).unwrap();
assert!(matches!(result, OclValue::Integer(3)));

let env = ocl.create_helper().into_environment();
let query = ocl
    .create_query_from_str_with_environment("1 + 2", env)
    .unwrap();
let result = query.evaluate(&EmptyContext).unwrap();
assert!(matches!(result, OclValue::Integer(3)));

let document = ocl
    .parse_document("context Person def: label: String = 'person'")
    .unwrap();
let mut helper = ocl.create_helper();
helper.apply_document(&document);
// Or apply definitions directly to the facade.
ocl.apply_document(&document);
```

## Query with Bindings

```rust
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
    fn ocl_type_name(&self) -> &str {
        "OclVoid"
    }
}

let ocl = Ocl::new(EmptyMetamodel);
let expr = ocl.create_helper().create_query("x + 1").unwrap();
let mut query = ocl.create_query(&expr);
query.evaluation_environment().add("x", OclValue::Integer(41));

let result = query.evaluate(&EmptyContext).unwrap();
assert!(matches!(result, OclValue::Integer(42)));
```

## Constraints

```rust
use ocl::{ConstraintContext, Metamodel, Ocl, OclBindable, OclValue, TypeExpr};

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
    fn ocl_type_name(&self) -> &str {
        "OclVoid"
    }
}

let ocl = Ocl::new(EmptyMetamodel);
let mut helper = ocl.create_helper();
helper.set_constraint_context(ConstraintContext::Classifier {
    classifier: TypeExpr::Path(vec!["Person".to_string()]),
});
let constraint = helper.create_invariant("1 + 1 = 2").unwrap();
assert!(constraint.context.is_some());

let ok = ocl.check(&constraint, &EmptyContext).unwrap();
assert!(ok);

helper.clear_constraint_context();
```

## Examples

- `cargo run -p ocl-lang --example basic`
- `cargo run -p ocl-lang --example collections`
- `cargo run -p ocl-lang --example enum_literals`
- `cargo run -p ocl-lang --example document`
- `cargo run -p ocl-lang --example definitions`
- `cargo run -p ocl-lang --example query`
- `cargo run -p ocl-lang --example constraints`

## Notes

- Parsing uses `tree-sitter-ocl`. Parser sources are committed; regenerate them
  only after grammar changes (from the workspace root, run
  `./scripts/generate-tree-sitter.sh`).
- CLI eval helper: `cargo run -p ocl-lang --bin ocl_eval -- "1 + 2"` (or `--file path/to/expr.ocl`).
- Conformance report: `cargo run -p ocl-lang --bin conformance_report` (use `--suite`, `--dir`, or `CONFORMANCE_DIR` as needed).
- Use `OclHelper::set_constraint_context` to attach context metadata to helper-created constraints.
- Use `OclHelper::clear_context` to reset definition scoping between helper definitions.
- Use `OclHelper::clear_operation_context` to reset stored operation context metadata.
- Use `OclHelper::clear_constraint_context` to reset stored constraint metadata.
- See the workspace `README.md` for more examples and scripts.
