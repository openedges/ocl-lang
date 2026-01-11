use ocl::{
    ConstraintContext, ConstraintKind, Metamodel, Ocl, OperationSignature, TypeExpr,
};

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

#[test]
fn parse_constraints_with_context() {
    if !tree_sitter_ocl::has_parser() {
        return;
    }

    let source = r#"
package demo
context Person
inv positiveAge: self.age > 0
context Person::age(): Integer
post ageCheck: result > 0
context Person::name : String
init: 'x'
endpackage
"#;

    let ocl = Ocl::new(EmptyMetamodel);
    let constraints = ocl.parse_constraints(source).expect("parse constraints");

    assert_eq!(constraints.len(), 3);
    assert_eq!(constraints[0].kind, ConstraintKind::Invariant);
    match &constraints[0].context {
        Some(ConstraintContext::Classifier { classifier }) => {
            assert_eq!(
                classifier,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
        }
        other => panic!("expected classifier context, got {other:?}"),
    }

    assert_eq!(constraints[1].kind, ConstraintKind::Postcondition);
    match &constraints[1].context {
        Some(ConstraintContext::Operation { owner, signature }) => {
            assert_eq!(
                owner,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
            assert_eq!(
                signature,
                &OperationSignature {
                    name: "age".to_string(),
                    params: Vec::new(),
                    return_type: Some(TypeExpr::Primitive("Integer".to_string())),
                }
            );
        }
        other => panic!("expected operation context, got {other:?}"),
    }

    assert_eq!(constraints[2].kind, ConstraintKind::Init);
    match &constraints[2].context {
        Some(ConstraintContext::Property {
            owner,
            name,
            type_expr,
        }) => {
            assert_eq!(
                owner,
                &TypeExpr::Path(vec!["demo".to_string(), "Person".to_string()])
            );
            assert_eq!(name, "name");
            assert_eq!(type_expr, &TypeExpr::Primitive("String".to_string()));
        }
        other => panic!("expected property context, got {other:?}"),
    }
}
