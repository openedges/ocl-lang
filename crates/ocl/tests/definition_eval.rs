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

#[derive(Clone)]
struct Person {
    age: i64,
}

impl OclBindable for Person {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(std::sync::Arc::new(self.clone()))
    }

    fn get_property(&self, name: &str) -> Option<OclValue> {
        match name {
            "age" => Some(OclValue::Integer(self.age)),
            _ => None,
        }
    }

    fn ocl_type_name(&self) -> &str {
        "Person"
    }
}

#[test]
fn evaluates_definitions_from_document() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let ocl = Ocl::new(EmptyMetamodel);
    let mut helper = ocl.create_helper();
    helper
        .parse_document(
            r#"
context Person
def: doubleAge(x: Integer): Integer = x + x
def: ageTwice: Integer = self.age * 2
"#,
        )
        .expect("parse document");

    let expr = helper
        .create_query("self.doubleAge(2) + self.ageTwice")
        .expect("parse query");
    let env = helper.into_environment();
    let query = ocl.create_query_with_environment(&expr, env);

    let person = Person { age: 10 };
    let value = query.evaluate(&person).unwrap();
    assert_eq!(value, OclValue::Integer(24));
}
