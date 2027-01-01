use super::*;
use std::sync::Arc;
pub mod constant;
pub mod help;
pub mod reactive;
pub mod serde;
pub mod spice;

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct ISourcePwlBundle {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    points: Vec<(Numeric, Numeric)>,
}

pub struct ISourcePwlBuilder {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    points: Vec<(Numeric, Numeric)>,
}

impl ISourcePwlBundle {
    pub const fn builder(name: Arc<str>) -> ISourcePwlBuilder {
        ISourcePwlBuilder {
            name,
            node0: None,
            node1: None,
            points: Vec::new(),
        }
    }
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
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

impl ISourcePwlBuilder {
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
    pub fn build(self) -> ISourcePwlBundle {
        ISourcePwlBundle {
            name: self.name,
            node0: self.node0,
            node1: self.node1,
            points: self.points,
        }
    }
}
