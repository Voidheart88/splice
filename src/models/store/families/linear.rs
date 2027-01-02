use super::super::*;

impl ResistorFamily {
    /// Appends one resistor from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ResistorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// Appends the constant MNA stamps of every resistor to `out`:
    /// the 4-entry conductance stamp between two nodes, the single diagonal
    /// for a grounded connection, nothing for a fully grounded device.
    ///
    /// The (row, col) pairs are recomputed from the 4-byte node references
    /// per call - cheap arithmetic; the pattern precomputation is a later
    /// phase.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| Self::constant_triplets_one(out, nodes, value));
    }

    /// The constant MNA stamps of one resistor.
    pub(in crate::models::store) fn constant_triplets_one(
        out: &mut Vec<(usize, usize, Numeric)>,
        nodes: [NodeRef; 2],
        value: Numeric,
    ) {
        let conductance = 1.0 / value;
        let a = nodes[0].map(|node| node.get() as usize - 1);
        let c = nodes[1].map(|node| node.get() as usize - 1);
        match (a, c) {
            (Some(a), Some(c)) => {
                out.push((a, a, conductance));
                out.push((c, c, conductance));
                out.push((a, c, -conductance));
                out.push((c, a, -conductance));
            }
            (Some(idx), None) | (None, Some(idx)) => {
                out.push((idx, idx, conductance));
            }
            (None, None) => {}
        }
    }
}

impl ThermalResistorFamily {
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ResistorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.thermal.push(element.thermal_node_idx().map(node_ref));
        self.r0.push(element.value());
        self.tc1.push(element.tc1());
        self.tc2.push(element.tc2());
        self.names.push(element.name());
    }

    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        tnom: Numeric,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes.iter().enumerate().for_each(|(i, &nodes)| {
            self.stamp_one(i, nodes, x_vec, tnom, triplets, pairs);
        });
    }

    pub(in crate::models::store) fn stamp_one(
        &self,
        i: usize,
        nodes: [NodeRef; 2],
        x_vec: &[Numeric],
        tnom: Numeric,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        let n0 = nodes[0].map(|n| n.get() as usize - 1);
        let n1 = nodes[1].map(|n| n.get() as usize - 1);
        let tj_idx = self.thermal[i].map(|n| n.get() as usize - 1);
        let r0 = self.r0[i];
        let tc1 = self.tc1[i];
        let tc2 = self.tc2[i];
        let v0 = n0.map_or(0.0, |idx| x_vec[idx]);
        let v1 = n1.map_or(0.0, |idx| x_vec[idx]);
        let v = v0 - v1;
        let tj_raw = tj_idx.map_or(tnom, |idx| x_vec[idx]);
        let tj = tj_raw.clamp(1.0, 1.0e9);
        let dt = tj - tnom;
        let factor_raw = tc2.mul_add(dt * dt, tc1.mul_add(dt, 1.0));
        let factor = factor_raw.max(1e-3);
        let r = (r0 * factor).max(1e-9);
        let g = 1.0 / r;
        stamp_two_node_conductance(n0, n1, g, triplets);
        let Some(tidx) = tj_idx else {
            return;
        };
        let p = v * v * g;
        let drdt = r0 * (2.0 * tc2).mul_add(dt, tc1);
        let dpdt = -(v * v) / (r * r) * drdt;
        let dpdv = 2.0 * v * g;
        pairs.push((tidx, dpdt.mul_add(-tj, dpdv.mul_add(-v, p))));
        triplets.push((tidx, tidx, -dpdt));
        n0.inspect(|&a| triplets.push((tidx, a, -dpdv)));
        n1.inspect(|&b| triplets.push((tidx, b, dpdv)));
        let didt = -v / (r * r) * drdt;
        if let Some(a) = n0 {
            triplets.push((a, tidx, didt));
            pairs.push((a, didt * tj));
        }
        if let Some(b) = n1 {
            triplets.push((b, tidx, -didt));
            pairs.push((b, -didt * tj));
        }
    }
}
