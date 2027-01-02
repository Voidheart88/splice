use super::NodeRef;
use super::NoiseContribution;
use super::common::{mosfet_gm_noise, mosfet_id_noise, push_noise, push_noise_if};
use super::*;
use crate::spot::Numeric;

impl super::Elements {
    /// Collect noise contributions of all devices into `out` (cleared first).
    pub(crate) fn collect_noise_contributions(
        &self,
        t_k: Numeric,
        freq: Numeric,
        op_voltages: &[Numeric],
        op_solution: &[Numeric],
        out: &mut Vec<NoiseContribution>,
    ) {
        out.clear();
        let four_kt = 4.0 * crate::spot::KB * t_k;
        let two_q = 2.0 * crate::spot::ELE_CHRG;
        let vt = crate::spot::KB * t_k / crate::spot::ELE_CHRG;
        let f = if freq > 0.0 { freq } else { 1.0 };
        let _ = op_solution;

        let node_v = |nr: NodeRef| -> Numeric {
            nr.map(|n| {
                let idx = n.get() as usize - 1;
                op_voltages.get(idx).copied().unwrap_or(0.0)
            })
            .unwrap_or(0.0)
        };

        self.resistors
            .nodes
            .iter()
            .zip(&self.resistors.values)
            .for_each(|(nodes, value)| {
                let g = 1.0 / *value;
                let si = four_kt * g;
                let p = nodes[0].map(|n| n.get() as usize - 1);
                let n = nodes[1].map(|n| n.get() as usize - 1);
                out.push(NoiseContribution { p, n, si });
            });

        self.diodes
            .nodes
            .iter()
            .zip(&self.diodes.options)
            .for_each(|(nodes, options)| {
                let p = nodes[0].map(|n| n.get() as usize - 1);
                let n = nodes[1].map(|n| n.get() as usize - 1);
                let vd = node_v(nodes[0]) - node_v(nodes[1]);
                let nvt = (options.n.max(1e-9)) * vt;
                let id = options.is * (vd / nvt).min(40.0).exp_m1();
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * id.abs().powf(af) / f;
                let si = two_q.mul_add(id.abs(), flicker).max(0.0);
                out.push(NoiseContribution { p, n, si });
                let rs = options.rs.unwrap_or(0.0);
                let rs_si = four_kt / rs;
                out.extend((rs > 0.0).then_some(NoiseContribution { p, n, si: rs_si }));
            });

        self.bjt0s
            .nodes
            .iter()
            .zip(&self.bjt0s.options)
            .for_each(|(nodes, options)| {
                let c = nodes[0].map(|n| n.get() as usize - 1);
                let b = nodes[1].map(|n| n.get() as usize - 1);
                let e = nodes[2].map(|n| n.get() as usize - 1);
                let vbe = node_v(nodes[1]) - node_v(nodes[2]);
                let vbc = node_v(nodes[1]) - node_v(nodes[0]);
                let nvt_f = (options.n.max(1e-9)) * vt;
                let nvt_r = (options.nr.max(1e-9)) * vt;
                let exp_be = (vbe / nvt_f).min(40.0).exp_m1();
                let exp_bc = (vbc / nvt_r).min(40.0).exp_m1();
                let exp_f = (vbe / nvt_f).min(40.0).exp();
                let exp_r = (vbc / nvt_r).min(40.0).exp();
                let ic = options.is * (exp_f - exp_r);
                let ib_f = options.is / options.beta.max(1e-30) * exp_be;
                let ib_r = options.is / options.br.max(1e-30) * exp_bc;
                let ib = ib_f + ib_r;
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * ib.abs().powf(af) / f;
                let si_ib = two_q.mul_add(ib.abs(), flicker).max(0.0);
                push_noise(out, c, e, (two_q * ic.abs()).max(0.0));
                push_noise(out, b, e, si_ib);
                let rb = options.rb.unwrap_or(0.0);
                let rc = options.rc.unwrap_or(0.0);
                let re = options.re.unwrap_or(0.0);
                push_noise_if(out, rb > 0.0, b, None, four_kt / rb);
                push_noise_if(out, rc > 0.0, c, None, four_kt / rc);
                push_noise_if(out, re > 0.0, e, None, four_kt / re);
            });

        self.bjt1s
            .nodes
            .iter()
            .zip(&self.bjt1s.options)
            .for_each(|(nodes, options)| {
                let c = nodes[0].map(|n| n.get() as usize - 1);
                let b = nodes[1].map(|n| n.get() as usize - 1);
                let e = nodes[2].map(|n| n.get() as usize - 1);
                let vbe = node_v(nodes[1]) - node_v(nodes[2]);
                let vbc = node_v(nodes[1]) - node_v(nodes[0]);
                let nvt_f = (options.n.max(1e-9)) * vt;
                let nvt_r = (options.nr.max(1e-9)) * vt;
                let exp_be = (vbe / nvt_f).min(40.0).exp_m1();
                let exp_bc = (vbc / nvt_r).min(40.0).exp_m1();
                let exp_f = (vbe / nvt_f).min(40.0).exp();
                let exp_r = (vbc / nvt_r).min(40.0).exp();
                let ic = options.is * (exp_f - exp_r);
                let ib_f = options.is / options.beta.max(1e-30) * exp_be;
                let ib_r = options.is / options.br.max(1e-30) * exp_bc;
                let ib = ib_f + ib_r;
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * ib.abs().powf(af) / f;
                let si_ib = two_q.mul_add(ib.abs(), flicker).max(0.0);
                push_noise(out, c, e, (two_q * ic.abs()).max(0.0));
                push_noise(out, b, e, si_ib);
                let rb = options.rbm.unwrap_or_else(|| options.rb.unwrap_or(0.0));
                let rb = rb.max(0.0);
                let rc = options.rc.unwrap_or(0.0);
                let re = options.re.unwrap_or(0.0);
                push_noise_if(out, rb > 0.0, b, None, four_kt / rb);
                push_noise_if(out, rc > 0.0, c, None, four_kt / rc);
                push_noise_if(out, re > 0.0, e, None, four_kt / re);
            });

        self.mosfets
            .nodes
            .iter()
            .zip(&self.mosfets.options)
            .for_each(|(nodes, options)| {
                let d = nodes[1].map(|n| n.get() as usize - 1);
                let s = nodes[2].map(|n| n.get() as usize - 1);
                let vd = node_v(nodes[1]);
                let vg = node_v(nodes[0]);
                let vs = node_v(nodes[2]);
                let vgs = vg - vs;
                let vds = vd - vs;
                let beta = options.kp * options.width / options.length.max(1e-9);
                let vov = vgs - options.vt0;
                let gm = mosfet_gm_noise(beta, vov, vds);
                let id = mosfet_id_noise(beta, vov, vds);
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * id.abs().powf(af) / f;
                let si = ((8.0 / 3.0) * crate::spot::KB * t_k).mul_add(gm.max(0.0), flicker);
                push_noise(out, d, s, si.max(0.0));
            });

        self.jfets
            .nodes
            .iter()
            .zip(&self.jfets.options)
            .for_each(|(nodes, options)| {
                let d = nodes[0].map(|n| n.get() as usize - 1);
                let s = nodes[2].map(|n| n.get() as usize - 1);
                let vd = node_v(nodes[0]);
                let vg = node_v(nodes[1]);
                let vs = node_v(nodes[2]);
                let vgs = vg - vs;
                let vds = vd - vs;
                let vto = options.vto;
                let beta = options.beta;
                let vgst = vgs - vto;
                let gm = mosfet_gm_noise(beta, vgst, vds);
                let id = mosfet_id_noise(beta, vgst, vds);
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * id.abs().powf(af) / f;
                let si = ((8.0 / 3.0) * crate::spot::KB * t_k).mul_add(gm.max(0.0), flicker);
                push_noise(out, d, s, si.max(0.0));
            });

        // Ideal/noiseless by model: capacitors, inductors, coupled inductors,
        // independent V/I sources, and controlled sources (E/G/F/H).
        let _ = (two_q, vt, f);
    }
}

impl super::Elements {
    pub fn has_inductor_named(&self, name: &str) -> bool {
        self.inductors.has_named(name)
    }

    /// Appends the frequency-independent AC triplets of every family to
    /// `out`: the linear families stamp their DC triplets as complex
    /// entries, the nonlinear families their small-signal models from the
    /// extracted AC mode.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        let mut real = Vec::new();
        self.resistors.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.diodes.ac_constant_triplets(out);
        self.mosfets.ac_constant_triplets(out);
        self.bjt0s.ac_constant_triplets(out);
        self.bjt1s.ac_constant_triplets(out);
        self.jfets.ac_constant_triplets(out);
        self.sws.ac_constant_triplets(out);
        self.csws.ac_constant_triplets(out);
        self.vsources.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vsource_sins.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vsource_steps.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vsource_pulses.constant_triplets(&mut real);
        self.vsource_pwls.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.gains.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.summers.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vcvss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vccss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.cccss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.ccvss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
    }

    /// Appends the frequency-dependent AC triplets of every reactive family
    /// to `out` at one sweep frequency.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.capacitors.ac_reactive_triplets(freq, out);
        self.inductors.ac_reactive_triplets(freq, out);
        self.coupled_inductors.ac_reactive_triplets(freq, out);
        self.integrators.ac_reactive_triplets(freq, out);
        self.diodes.ac_reactive_triplets(freq, out);
        self.jfets.ac_reactive_triplets(freq, out);
        self.mosfets.ac_reactive_triplets(freq, out);
        self.bjt0s.ac_reactive_triplets(freq, out);
        self.bjt1s.ac_reactive_triplets(freq, out);
    }

    /// Appends the AC excitation pairs of every source family to `out`.
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.vsources.ac_pairs(out);
        self.vsource_sins.ac_pairs(out);
        self.vsource_steps.ac_pairs(out);
        self.vsource_pulses.ac_pairs(out);
        self.vsource_pwls.ac_pairs(out);
        self.isource_sins.ac_pairs(out);
    }

    /// Extracts the operating-point small-signal parameters of every
    /// nonlinear family into its `ac_mode` vector - the store-side twin of
    /// the bundle pass. `op_voltages` maps variable-table indices to
    /// operating-point node voltages (zero where the variable carries no
    /// voltage), `op_solution` the raw operating-point solution (for the
    /// current-controlled switches' branch currents), `temp` the circuit
    /// temperature.
    pub(crate) fn extract_ac_modes(
        &mut self,
        op_voltages: &[Numeric],
        op_solution: &[Numeric],
        temp: Numeric,
    ) {
        self.diodes.ac_mode = self
            .diodes
            .nodes
            .iter()
            .zip(&self.diodes.options)
            .map(|(&nodes, options)| diode_ac_mode(nodes, options, op_voltages, temp))
            .collect();

        self.mosfets.ac_mode = self
            .mosfets
            .nodes
            .iter()
            .zip(&self.mosfets.options)
            .map(|(&nodes, options)| mos0_ac_mode(nodes, options, op_voltages))
            .collect();

        self.bjt0s.ac_mode = self
            .bjt0s
            .nodes
            .iter()
            .zip(&self.bjt0s.options)
            .map(|(&nodes, options)| bjt0_ac_mode(nodes, options, op_voltages, temp))
            .collect();

        self.bjt1s.ac_mode = self
            .bjt1s
            .nodes
            .iter()
            .zip(&self.bjt1s.options)
            .map(|(&nodes, options)| bjt1_ac_mode(nodes, options, op_voltages, temp))
            .collect();

        self.jfets.ac_mode = self
            .jfets
            .nodes
            .iter()
            .zip(&self.jfets.options)
            .zip(&self.jfets.channels)
            .map(|((&nodes, options), &channel)| {
                jfet0_ac_mode(nodes, options, channel, op_voltages, temp)
            })
            .collect();

        self.sws.ac_mode = self
            .sws
            .nodes
            .iter()
            .zip(&self.sws.options)
            .map(|(&nodes, options)| sw_ac_mode(nodes, options, op_voltages))
            .collect();

        self.csws.ac_mode = self
            .csws
            .nodes
            .iter()
            .zip(&self.csws.options)
            .map(|(&nodes, options)| csw_ac_mode(nodes, options, op_solution))
            .collect();
    }

    /// Clears every family's `ac_mode` - the AC pass restores the nonlinear
    /// operating mode after the sweep.
    pub(crate) fn clear_ac_modes(&mut self) {
        self.diodes.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.mosfets
            .ac_mode
            .iter_mut()
            .for_each(|slot| *slot = None);
        self.bjt0s.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.bjt1s.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.jfets.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.sws.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.csws.ac_mode.iter_mut().for_each(|slot| *slot = None);
    }
}
