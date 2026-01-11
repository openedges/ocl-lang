use crate::types::OclValue;

pub trait Metamodel {
    type Classifier: Clone + PartialEq;
    type Operation: Clone;
    type Property: Clone;

    fn get_classifier(&self, name: &str) -> Option<Self::Classifier>;
    fn get_properties(&self, classifier: &Self::Classifier) -> Vec<Self::Property>;
    fn get_operations(&self, classifier: &Self::Classifier) -> Vec<Self::Operation>;
    fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool;
    fn property_type(&self, property: &Self::Property) -> Self::Classifier;
    fn operation_return_type(&self, operation: &Self::Operation) -> Self::Classifier;
}

pub trait OclBindable: Send + Sync {
    fn to_ocl_value(&self) -> OclValue;
    fn get_property(&self, name: &str) -> Option<OclValue>;
    fn ocl_type_name(&self) -> &str;
}
