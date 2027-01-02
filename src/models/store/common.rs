use std::collections::HashMap;
use std::sync::Arc;

use crate::spot::Numeric;

use super::NoiseContribution;

/// Resolves a controlling voltage source name to its branch variable index.
pub(super) fn control_branch_index(
    source: Option<&Arc<str>>,
    branch_indices: &HashMap<Arc<str>, usize>,
) -> Option<usize> {
    let branch_name = format!("{}#branch", source?);
    branch_indices.get(branch_name.as_str()).copied()
}

pub(super) fn push_noise(
    out: &mut Vec<NoiseContribution>,
    p: Option<usize>,
    n: Option<usize>,
    si: Numeric,
) {
    out.push(NoiseContribution { p, n, si });
}

pub(super) fn push_noise_if(
    out: &mut Vec<NoiseContribution>,
    cond: bool,
    p: Option<usize>,
    n: Option<usize>,
    si: Numeric,
) {
    if cond {
        push_noise(out, p, n, si);
    }
}

pub(super) fn mosfet_gm_noise(beta: Numeric, vov: Numeric, vds: Numeric) -> Numeric {
    if vov <= 0.0 {
        return 0.0;
    }
    if vds.abs() < vov {
        return (beta * vds).abs();
    }
    (beta * vov).abs()
}

pub(super) fn mosfet_id_noise(beta: Numeric, vov: Numeric, vds: Numeric) -> Numeric {
    if vov <= 0.0 {
        return 0.0;
    }
    if vds.abs() < vov {
        return beta * (0.5 * vds).mul_add(-vds, vov * vds);
    }
    0.5 * beta * vov * vov
}
