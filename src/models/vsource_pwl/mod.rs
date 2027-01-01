use super::*;
use std::sync::Arc;
pub mod constant;
pub mod help;
pub mod reactive;
pub mod serde;
pub mod spice;

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourcePwlBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    points: Vec<(Numeric, Numeric)>,
    ac_value: Option<Numeric>,
}

pub struct VSourcePwlBuilder {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    points: Vec<(Numeric, Numeric)>,
    ac_value: Option<Numeric>,
}

impl VSourcePwlBundle {
    pub const fn builder(name: Arc<str>, branch: Variable) -> VSourcePwlBuilder {
        VSourcePwlBuilder {
            name,
            branch,
            node0: None,
            node1: None,
            points: Vec::new(),
            ac_value: None,
        }
    }
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }
    pub const fn branch_idx(&self) -> usize {
        self.branch.idx()
    }
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(super::Variable::idx)
    }
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(super::Variable::idx)
    }
    pub fn points(&self) -> &[(Numeric, Numeric)] {
        &self.points
    }
}

impl VSourcePwlBuilder {
    #[must_use]
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }
    #[must_use]
    pub fn points(mut self, points: Vec<(Numeric, Numeric)>) -> Self {
        self.points = points;
        self
    }
    pub fn build(self) -> VSourcePwlBundle {
        VSourcePwlBundle {
            name: self.name,
            branch: self.branch,
            node0: self.node0,
            node1: self.node1,
            points: self.points,
            ac_value: self.ac_value,
        }
    }
}
