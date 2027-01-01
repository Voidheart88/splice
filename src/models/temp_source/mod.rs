use super::*;
use std::sync::Arc;

/// Fixed temperature source (Kelvin) between two thermal nodes.
/// MNA: V(n+) - V(n-) = value, with branch current unknown.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct TempSourceBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    value: Numeric,
}

impl TempSourceBundle {
    pub const fn new(
        name: Arc<str>,
        branch: Variable,
        node0: Option<Variable>,
        node1: Option<Variable>,
        value: Numeric,
    ) -> Self {
        Self {
            name,
            branch,
            node0,
            node1,
            value,
        }
    }

    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }
    pub const fn node0_idx(&self) -> Option<usize> {
        match &self.node0 {
            Some(v) => Some(v.idx()),
            None => None,
        }
    }
    pub const fn node1_idx(&self) -> Option<usize> {
        match &self.node1 {
            Some(v) => Some(v.idx()),
            None => None,
        }
    }
    pub const fn node0(&self) -> Option<&Variable> {
        self.node0.as_ref()
    }
    pub const fn node1(&self) -> Option<&Variable> {
        self.node1.as_ref()
    }
    pub const fn branch_idx(&self) -> usize {
        self.branch.idx()
    }
    pub const fn branch(&self) -> &Variable {
        &self.branch
    }
    pub const fn value(&self) -> Numeric {
        self.value
    }
}
