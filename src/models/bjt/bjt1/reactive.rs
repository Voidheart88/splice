//! Reactive MNA contributions of the Gummel-Poon BJT: the small-signal AC
//! model and the transient capacitance companions.
//!
//! The AC stamp is the hybrid-π linearization of the Gummel-Poon terminal
//! model at the operating point; the stated junction capacitances
//! (`CJE`/`CJC`/`TF`) add their susceptances per frequency and their C/dt
//! companions in transient (2026-12-29).

use super::Bjt1Bundle;
use crate::models::Triples;
use crate::models::bjt::BJTACParams;
use crate::models::bjt::junction_capacitance;
use crate::spot::{ComplexNumeric, NUMERIC_PI, Numeric};
use num::Complex;
use num::Zero;

/// The small-signal AC state of one Bjt1 at the operating point.
#[derive(Debug, Clone, PartialEq)]
pub struct Bjt1AcMode {
    /// Intrinsic hybrid-π parameters evaluated at the internal junctions.
    pub params: BJTACParams,
    /// Extrinsic series resistances `[RB, RC, RE]` in terminal slot order.
    /// All zero when the device has no series resistances.
    pub r_t: [Numeric; 3],
    /// XCJC-external B-C depletion capacitance stamped directly at external
    /// b-c terminals (zero when no resistances or XCJC==1).
    pub c_bc_external: Numeric,
    /// Excess-phase delay TD = (PTF*pi/180)*TF (seconds), 0 when inactive.
    pub excess_phase_td: Numeric,
}

impl Bjt1AcMode {
    /// True when extrinsic series resistances need the frequency-dependent
    /// condensation instead of the constant/reactive AC splits.
    pub const fn has_resistances(&self) -> bool {
        self.r_t[0] > 0.0 || self.r_t[1] > 0.0 || self.r_t[2] > 0.0
    }
}

/// Small-signal hybrid-π parameters from the Gummel-Poon derivatives.
///
/// The Jacobian entry of the terminal model is the sum of the two
/// junction derivatives, so `gm`/`gpi` combine them and `go` is the
/// (negated) base-collector derivative of the collector current. The
/// PNP sign cancels between voltage and current, as in the terminal
/// model.
pub fn bjt1_ac_params(
    options: &crate::models::bjt::Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    vt: Numeric,
) -> BJTACParams {
    let sign = options.transistor_type.sign();
    let gp = crate::models::bjt::bjt1::nonlinear::evaluate(options, v_be * sign, v_bc * sign, vt);
    // Depletion capacitances at each junction (PNP-normalized voltages)
    // plus the diffusion capacitance of the forward transit time.
    let c_be = super::nonlinear::effective_tf(options, v_bc * sign, gp.i_f).mul_add(
        gp.d_ife_dvbe,
        junction_capacitance(
            options.cje,
            options.vje,
            options.mje,
            options.fc,
            v_be * sign,
        ),
    );
    let c_bc_dep = junction_capacitance(
        options.cjc,
        options.vjc,
        options.mjc,
        options.fc,
        v_bc * sign,
    );
    let c_bc = options
        .tr
        .map_or_else(Numeric::zero, |tr| tr * gp.d_ire_dvbc)
        .mul_add(1.0, c_bc_dep);
    BJTACParams {
        gm: gp.d_ic_dvbe + gp.d_ic_dvbc,
        gpi: gp.d_ib_dvbe + gp.d_ib_dvbc,
        // BJTACParams::go is the positive output conductance (-dI_c/dv_bc):
        // increasing v_bc reduces the forward bias and therefore I_c, so
        // dI_c/dv_bc < 0 while the terminal Jacobian's (c,c) entry is -dI_c/dv_bc.
        go: -gp.d_ic_dvbc,
        c_be,
        c_bc,
        c_cs: 0.0,
    }
}

/// True when no junction capacitance parameter is stated, so the
/// capacitance model evaluates to exactly zero (depletion branches scale
/// `cj0`, diffusion terms scale `tf`/`tr`) and the AC susceptance stamping
/// plus the transient capacitance evaluation are dead compute (the
/// compute-savings plan's reactive-free pattern).
pub fn reactive_free(options: &crate::models::bjt::Bjt1Options) -> bool {
    let stated_zero = |cap: Option<Numeric>| cap.is_none_or(|value| value <= 0.0);
    stated_zero(options.cje)
        && stated_zero(options.cjc)
        && stated_zero(options.cjs)
        && stated_zero(options.tf)
        && stated_zero(options.tr)
}

/// Reactive AC stamps: the junction susceptances `jωC` at the operating
/// point stored in AC mode.
pub fn bjt1_ac_reactive_triplets(
    b_idx: Option<usize>,
    c_idx: Option<usize>,
    e_idx: Option<usize>,
    params: &BJTACParams,
    freq: Numeric,
) -> crate::models::triples::Triples<ComplexNumeric, 16> {
    let omega = 2.0 * NUMERIC_PI * freq;
    let susceptance = |c: Numeric| Complex::new(Numeric::zero(), omega * c);

    let mut entries = Vec::new();
    push_admittance(&mut entries, b_idx, e_idx, susceptance(params.c_be));
    push_admittance(&mut entries, b_idx, c_idx, susceptance(params.c_bc));
    push_admittance(&mut entries, c_idx, None, susceptance(params.c_cs));
    crate::models::triples::Triples::new(&entries)
}

/// Adds an admittance between two nodes, accumulating repeated entries.
fn push_admittance(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    node_a: Option<usize>,
    node_b: Option<usize>,
    value: ComplexNumeric,
) {
    match (node_a, node_b) {
        (Some(a), Some(b)) => {
            accumulate(entries, a, a, value);
            accumulate(entries, b, b, value);
            accumulate(entries, a, b, -value);
            accumulate(entries, b, a, -value);
        }
        (Some(a), None) => accumulate(entries, a, a, value),
        (None, Some(b)) => accumulate(entries, b, b, value),
        (None, None) => {}
    }
}

/// Adds `value` to the entry at `(row, col)`, appending it when new.
fn accumulate(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    row: usize,
    col: usize,
    value: ComplexNumeric,
) {
    match entries.iter_mut().find(|(r, c, _)| *r == row && *c == col) {
        Some(entry) => entry.2 += value,
        None => entries.push((row, col, value)),
    }
}

/// Full condensed AC admittance stamps of a resistive Bjt1 at one frequency.
///
/// The intrinsic hybrid-π network plus the junction susceptances sits behind
/// the series resistances `R_t = diag(RB, RC, RE)`, so the admittance seen at
/// the external terminals is `Y_term = (I + Y_int·R_t)⁻¹·Y_int`. This is the
/// AC counterpart of the DC condensation in [`super::nonlinear`]; the real
/// and reactive parts cannot be stamped separately because the condensation
/// mixes them. Grounded terminals are dropped from the 3x3 matrix.
pub fn bjt1_ac_condensed_triplets(
    b_idx: Option<usize>,
    c_idx: Option<usize>,
    e_idx: Option<usize>,
    mode: &Bjt1AcMode,
    freq: Numeric,
) -> Triples<ComplexNumeric, 9> {
    let p = &mode.params;
    let omega = 2.0 * NUMERIC_PI * freq;
    let y_be = Complex::new(0.0, omega * p.c_be);
    let y_bc = Complex::new(0.0, omega * p.c_bc);
    let y_cs = Complex::new(0.0, omega * p.c_cs);
    let zero = Complex::new(0.0, 0.0);
    let one = Complex::new(1.0, 0.0);
    let real = |v: Numeric| Complex::new(v, 0.0);

    // Intrinsic nodal admittance: hybrid-pi conductances plus junction
    // susceptances, in (base, collector, emitter) slot order.
    let (gm_eff, xgm) = excess_phase_gm(p.gm, p.go, mode.excess_phase_td, omega);
    let y_int = [
        [real(p.gpi) + y_be + y_bc, -y_bc, -real(p.gpi) - y_be],
        [
            real(gm_eff) - y_bc + Complex::new(0.0, xgm),
            real(p.go) + y_bc + y_cs,
            -real(gm_eff + p.go) - Complex::new(0.0, xgm),
        ],
        [
            -real(p.gpi + gm_eff) - y_be - Complex::new(0.0, xgm),
            -real(p.go),
            real(p.gpi + gm_eff + p.go) + y_be + Complex::new(0.0, xgm),
        ],
    ];

    // M = I + Y_int·R_t (R_t scales the columns of Y_int).
    let mut m = [[zero; 3]; 3];
    (0..3).for_each(|row| {
        (0..3).for_each(|col| {
            m[row][col] =
                if row == col { one } else { zero } + y_int[row][col] * real(mode.r_t[col]);
        });
    });
    let mut y_term = solve3_complex(&m, &y_int);
    // XCJC-external B-C depletion cap sits between external base and
    // collector terminals (not behind RB), so it adds directly in parallel.
    let y_bc_ext = Complex::new(0.0, omega * mode.c_bc_external);
    if y_bc_ext.im != 0.0 {
        y_term[0][0] += y_bc_ext;
        y_term[1][1] += y_bc_ext;
        y_term[0][1] -= y_bc_ext;
        y_term[1][0] -= y_bc_ext;
    }

    let terminals = [b_idx, c_idx, e_idx];
    let mut entries = [(0usize, 0usize, zero); 9];
    let mut n = 0usize;
    (0..9).for_each(|i| {
        let (row, col) = (i / 3, i % 3);
        if let (Some(r), Some(c)) = (terminals[row], terminals[col]) {
            entries[n] = (r, c, y_term[row][col]);
            n += 1;
        }
    });
    Triples::new(&entries[..n])
}

fn excess_phase_gm(gm: Numeric, go: Numeric, td: Numeric, omega: Numeric) -> (Numeric, Numeric) {
    if td == 0.0 {
        return (gm, 0.0);
    }
    let arg = td * omega;
    let g = gm + go;
    (g.mul_add(arg.cos(), -go), -(g * arg.sin()))
}

/// Solves `m·x = rhs` for the three columns of `rhs` (3x3 Gaussian
/// elimination with partial pivoting; allocation-free).
fn solve3_complex(
    m: &[[ComplexNumeric; 3]; 3],
    rhs: &[[ComplexNumeric; 3]; 3],
) -> [[ComplexNumeric; 3]; 3] {
    let mut a = *m;
    let mut b = *rhs;
    let zero = Complex::new(0.0, 0.0);
    let mut col = 0usize;
    while col < 3 {
        let pivot = (col..3).fold(col, |best, row| {
            if a[row][col].norm_sqr() > a[best][col].norm_sqr() {
                row
            } else {
                best
            }
        });
        if pivot != col {
            a.swap(pivot, col);
            b.swap(pivot, col);
        }
        let d = a[col][col];
        if d.norm_sqr() <= 1e-300 {
            break;
        }
        let mut row = 0usize;
        while row < 3 {
            if row != col {
                eliminate_row_complex(&mut a, &mut b, col, row, d);
            }
            row += 1;
        }
        col += 1;
    }
    let mut x = [[zero; 3]; 3];
    (0..3).for_each(|row| {
        let d = a[row][row];
        if d.norm_sqr() > 1e-300 {
            (0..3).for_each(|k| x[row][k] = b[row][k] / d);
        }
    });
    x
}

/// Applies one complex Gaussian elimination row step (pivot column `col`).
fn eliminate_row_complex(
    a: &mut [[ComplexNumeric; 3]; 3],
    b: &mut [[ComplexNumeric; 3]; 3],
    col: usize,
    row: usize,
    d: ComplexNumeric,
) {
    let factor = a[row][col] / d;
    a[row][col] = Complex::new(0.0, 0.0);
    (0..3).for_each(|k| {
        if k > col {
            a[row][k] -= factor * a[col][k];
        }
        b[row][k] -= factor * b[col][k];
    });
}

impl Bjt1Bundle {
    /// Set small-signal AC mode parameters
    pub const fn set_ac_mode(&mut self, params: BJTACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, returning to nonlinear operation
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if the BJT is in AC mode
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Small-signal hybrid-π parameters from the Gummel-Poon derivatives.
    ///
    /// The Jacobian entry of the terminal model is the sum of the two
    /// junction derivatives, so `gm`/`gpi` combine them and `go` is the
    /// (negated) base-collector derivative of the collector current. The
    /// PNP sign cancels between voltage and current, as in the terminal
    /// model.
    pub fn ac_params(&self, v_be: Numeric, v_bc: Numeric, vt: Numeric) -> BJTACParams {
        bjt1_ac_params(&self.value, v_be, v_bc, vt)
    }
}
