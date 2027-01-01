use super::*;
use std::sync::Arc;

/// Two-terminal thermal capacitor (J/K) between two thermal nodes.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct ThermalCapacitorBundle {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    value: Numeric,
}

impl ThermalCapacitorBundle {
    pub const fn new(
        name: Arc<str>,
        node0: Option<Variable>,
        node1: Option<Variable>,
        value: Numeric,
    ) -> Self {
        Self {
            name,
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
    pub const fn value(&self) -> Numeric {
        self.value
    }
}
