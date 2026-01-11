use crate::constraint::Constraint;
use crate::definition::Definition;

#[derive(Clone, Debug, Default)]
pub struct ParsedDocument {
    pub constraints: Vec<Constraint>,
    pub definitions: Vec<Definition>,
}
