use super::*;

/// Tags: [contract,models]
#[test]
fn diode_ac_stamps_pin_the_admittance_at_a_known_bias() {
    use crate::models::diode::total_capacitance;
    use crate::spot::ELE_CHRG;
    use crate::spot::KB;

    let temp = 300.0;
    let vt = KB * temp / ELE_CHRG;
    let is = 1e-14;
    let n = 1.0;
    let v_bias = n * vt * 2.0_f64.ln();
    let options = DiodeOptions {
        is,
        n,
        ..Default::default()
    };
    // Both terminals float - the case the vendor deck never reaches.
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(options.clone()),
        None,
    ));
    let mut store = Elements::from_elements(&[diode]);

    // The operating point: anode at the bias, cathode at ground.
    let op_voltages = vec![v_bias, 0.0];
    store.extract_ac_modes(&op_voltages, &[], temp);

    // AC constant: the real conductance g = i_d/Vt = Is/Vt at the bias.
    let mut constant = Vec::new();
    store.diodes.ac_constant_triplets(&mut constant);
    let g = is / vt;
    assert_eq!(
        constant.len(),
        4,
        "the floating diode stamps all four positions"
    );
    let positions: Vec<(usize, usize)> = constant.iter().map(|&(r, c, _)| (r, c)).collect();
    assert_eq!(positions, vec![(0, 0), (1, 1), (0, 1), (1, 0)]);
    constant.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { g } else { -g };
        assert!(
            (y.re - expected).abs() < 1e-9f64.mul_add(expected.abs(), 1e-24) && y.im.abs() < 1e-24,
            "at ({r}, {c}): expected real {expected}, got {y:?}"
        );
    });

    // AC reactive: j*omega*C_d, purely imaginary, same pattern.
    let freq = 1000.0;
    let mut reactive = Vec::new();
    store.diodes.ac_reactive_triplets(freq, &mut reactive);
    let c_d = total_capacitance(v_bias, &options, vt);
    let omega_c = 2.0 * std::f64::consts::PI * freq * c_d;
    assert_eq!(reactive.len(), 4);
    reactive.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { omega_c } else { -omega_c };
        assert!(
            y.re.abs() < 1e-24 && (y.im - expected).abs() < 1e-9f64.mul_add(expected.abs(), 1e-24),
            "at ({r}, {c}): expected imaginary {expected}, got {y:?}"
        );
    });
}

/// Switch AC Stamps Pin The Frozen Conductance At Both States
///
/// **Given** a voltage-controlled switch (ron 100, roff 1meg, vt 1V) and
/// a current-controlled switch (ron 50, roff 1meg, threshold 1mA), both
/// linearized at an operating point that turns them on
/// **When** their AC constant triplets are emitted, then re-extracted at
/// an off operating point
/// **Then** the frozen conductance is exactly 1/ron when on and 1/roff
/// when off, in the 4-entry conductance pattern
///
/// **Characterization**
/// - The sharp-transition switch frozen at the operating point,
///   hand-computed; store-direct. The triage gap (no in-suite SW/CSW AC
///   value verification) closes here.
///
/// Tags: [contract,models]
#[test]
fn switch_ac_stamps_pin_the_frozen_conductance() {
    let mut sw = SwBundle::new(
        Arc::from("S1"),
        None,
        SwitchOptions {
            on_resistance: 100.0,
            off_resistance: 1e6,
            vt: 1.0,
            vh: 0.0,
        },
    );
    sw.node1 = Some(var("1", 0));
    sw.node2 = Some(var("2", 1));
    sw.ctrl_p = Some(var("3", 2));
    sw.ctrl_n = Some(var("4", 3));
    let mut csw = CswBundle::new(
        Arc::from("W1"),
        None,
        SwitchOptions {
            on_resistance: 50.0,
            off_resistance: 1e6,
            vt: 1e-3,
            vh: 0.0,
        },
    );
    csw.node1 = Some(var("1", 0));
    csw.node2 = Some(var("2", 1));
    csw.control_branch_idx = Some(5);

    let mut store = Elements::from_elements(&[Element::Sw(sw), Element::Csw(csw)]);

    // ON operating point: SW control 2V > vt, CSW control current 10mA.
    let mut op_voltages = vec![0.0; 6];
    op_voltages[2] = 2.0;
    let mut op_solution = vec![0.0; 6];
    op_solution[5] = 0.01;
    store.extract_ac_modes(&op_voltages, &op_solution, 300.0);

    let pattern = |g: Numeric| {
        vec![
            (0, 0, ComplexNumeric::new(g, 0.0)),
            (0, 1, ComplexNumeric::new(-g, 0.0)),
            (1, 0, ComplexNumeric::new(-g, 0.0)),
            (1, 1, ComplexNumeric::new(g, 0.0)),
        ]
    };

    let mut sw_ac = Vec::new();
    store.sws.ac_constant_triplets(&mut sw_ac);
    assert_eq!(sw_ac, pattern(1.0 / 100.0), "the on SW freezes 1/ron");

    let mut csw_ac = Vec::new();
    store.csws.ac_constant_triplets(&mut csw_ac);
    assert_eq!(csw_ac, pattern(1.0 / 50.0), "the on CSW freezes 1/ron");

    // OFF operating point: SW control 0.5V < vt, CSW control 0.1mA.
    op_voltages[2] = 0.5;
    op_solution[5] = 1e-4;
    store.extract_ac_modes(&op_voltages, &op_solution, 300.0);

    let mut sw_off = Vec::new();
    store.sws.ac_constant_triplets(&mut sw_off);
    assert_eq!(sw_off, pattern(1.0 / 1e6), "the off SW freezes 1/roff");

    let mut csw_off = Vec::new();
    store.csws.ac_constant_triplets(&mut csw_off);
    assert_eq!(csw_off, pattern(1.0 / 1e6), "the off CSW freezes 1/roff");
}

/// Capacitor And Inductor AC Reactive Stamps Pin The Susceptance
///
/// **Given** a 1uF capacitor and a 1mH inductor floating across vars 0-1
/// **When** their AC reactive triplets are emitted at 1 kHz
/// **Then** the capacitor stamps the purely imaginary j*omega*C and the
/// inductor the purely imaginary -j/(omega*L), each in the 4-entry
/// two-terminal pattern
///
/// **Characterization**
/// - The textbook AC admittances j*omega*C and 1/(j*omega*L),
///   hand-computed; store-direct.
///
/// Tags: [contract,models]
#[test]
fn capacitor_and_inductor_ac_reactive_pins() {
    let elements = [
        Element::Capacitor(CapacitorBundle::new(
            Arc::from("C1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-6,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-3,
        )),
    ];
    let store = Elements::from_elements(&elements);
    let freq = 1000.0;
    let omega = 2.0 * std::f64::consts::PI * freq;

    let mut cap = Vec::new();
    store.capacitors.ac_reactive_triplets(freq, &mut cap);
    let y_c = omega * 1e-6;
    assert_eq!(cap.len(), 4);
    let cap_positions: Vec<(usize, usize)> = cap.iter().map(|&(r, c, _)| (r, c)).collect();
    assert_eq!(cap_positions, vec![(0, 0), (1, 1), (0, 1), (1, 0)]);
    cap.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { y_c } else { -y_c };
        assert!(
            y.re.abs() < 1e-24 && (y.im - expected).abs() < 1e-12 * expected.abs(),
            "capacitor at ({r}, {c}): expected imaginary {expected}, got {y:?}"
        );
    });

    let mut ind = Vec::new();
    store.inductors.ac_reactive_triplets(freq, &mut ind);
    let y_l = -1.0 / (omega * 1e-3);
    assert_eq!(ind.len(), 4);
    ind.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { y_l } else { -y_l };
        assert!(
            y.re.abs() < 1e-24 && (y.im - expected).abs() < 1e-12 * expected.abs(),
            "inductor at ({r}, {c}): expected imaginary {expected}, got {y:?}"
        );
    });
}

/// Waveform Source AC Pairs Pin The AC Excitation
///
/// **Given** a sine source with AC excitation 2.0, a step source without
/// and a pulse source with AC excitation 0.5
/// **When** their AC pairs are emitted
/// **Then** only the excited sources stamp, each (branch, ac + 0j)
///
/// **Characterization**
/// - The AC excitation rides the branch row of excited sources only;
///   store-direct.
///
/// Tags: [contract,models]
#[test]
fn waveform_ac_pairs_pin_the_ac_excitation() {
    let sin_source = VSourceSinBundle::builder(
        Arc::from("VS"),
        Variable::new(Arc::from("VS#branch"), Unit::Ampere, 5),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .ac_value(Some(2.0))
    .build();
    let step_source = VSourceStepBundle::builder(
        Arc::from("VST"),
        Variable::new(Arc::from("VST#branch"), Unit::Ampere, 6),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .initial_value(0.0)
    .final_value(5.0)
    .step_time(1e-3)
    .build();
    let pulse_source = VSourcePulseBundle::builder(
        Arc::from("VP"),
        Variable::new(Arc::from("VP#branch"), Unit::Ampere, 7),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .initial_value(0.0)
    .pulsed_value(5.0)
    .delay_time(1e-3)
    .rise_time(1e-4)
    .fall_time(1e-4)
    .pulse_width(1e-3)
    .period(0.0)
    .ac_value(Some(0.5))
    .build();

    let store = Elements::from_elements(&[
        Element::VSourceSin(sin_source),
        Element::VSourceStep(step_source),
        Element::VSourcePulse(pulse_source),
    ]);

    let mut sin_pairs = Vec::new();
    store.vsource_sins.ac_pairs(&mut sin_pairs);
    assert_eq!(
        sin_pairs,
        vec![(5, ComplexNumeric::new(2.0, 0.0))],
        "the excited sine stamps its AC value on the branch row"
    );

    let mut step_pairs = Vec::new();
    store.vsource_steps.ac_pairs(&mut step_pairs);
    assert!(
        step_pairs.is_empty(),
        "a source without AC excitation stamps nothing"
    );

    let mut pulse_pairs = Vec::new();
    store.vsource_pulses.ac_pairs(&mut pulse_pairs);
    assert_eq!(
        pulse_pairs,
        vec![(7, ComplexNumeric::new(0.5, 0.0))],
        "the excited pulse stamps its AC value"
    );
}
/// Nonlinear Device AC Stamps Match The Reactive-Free Contract
///
/// **Given** a MOSFET, a JFET and a BJT, each in its own store with an
/// unrelated resistor on a far variable, linearized at valid biases - the
/// MOSFET and JFET once reactive-free (no capacitance parameter stated)
/// and once with capacitances stated
/// **When** their AC constant and reactive triplets are emitted
/// **Then** every device stamps a non-empty constant admittance confined
/// to its own terminals; a reactive-free MOSFET/JFET stamps NO reactive
/// triplets (its susceptances are exactly zero, so the store skips the
/// dead stamping), while a capacitance-stated MOSFET/JFET and the BJT
/// stamp non-empty reactive triplets that are purely imaginary and
/// terminal-confined
///
/// **Characterization**
/// - The mutation campaign missed the `ac_constant_triplets -> ()` mutants
///   of the MOSFET and JFET families (no in-suite AC value verification
///   for them). This pin guards the structural contract without
///   duplicating the level-dependent small-signal formulas (the
///   end-to-end suites verify the values for the families they cover).
/// - Updated 2026-12-29 (compute-savings O1): the former unconditional
///   reactive-non-empty premise legitimately changed - a reactive-free
///   device's susceptances are exactly zero, so the store skips the dead
///   stamping; the capacitance-stated variants take over the non-empty
///   reactive guard. BJT0 keeps the unconditional form (its reactive path
///   is outside the O1 scope).
///
/// Tags: [contract,models]
#[test]
fn nonlinear_device_ac_stamps_match_the_reactive_free_contract() {
    // An unrelated resistor on variable 10: the device stamps must never
    // reference it.
    let far_resistor = || {
        Element::Resistor(ResistorBundle::new(
            Arc::from("RFAR"),
            Some(var("10", 10)),
            None,
            1e3,
        ))
    };

    // MOSFET: gate 0, drain 1, source 2, bulk 3 - v_gs = 2 > vto = 1.
    // Reactive-free defaults vs a stated overlap/junction/inventory set.
    let mos_free = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(var("4", 3)),
        Some(Mos0Options::new(1e-3, 1.0)),
    ));
    let mos_caps = Element::Mos0(Mos0Bundle::new(
        Arc::from("M2"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(var("4", 3)),
        Some(Mos0Options {
            tox: Some(1e-8),
            cgso: Some(1e-10),
            cgdo: Some(1e-10),
            cbd: Some(2e-12),
            ..Mos0Options::new(1e-3, 1.0)
        }),
    ));
    // JFET: drain 0, gate 1, source 2 - v_gs = 1 (on for any vto <= 1).
    let jfet_free = Element::Jfet0(Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(var("1", 0)),
        gate: Some(var("2", 1)),
        source: Some(var("3", 2)),
        model_name: None,
        options: JfetOptions::default(),
        channel: ChannelType::NChannel,
        ac_mode: None,
    });
    let jfet_caps = Element::Jfet0(Jfet0Bundle {
        name: Arc::from("J2"),
        drain: Some(var("1", 0)),
        gate: Some(var("2", 1)),
        source: Some(var("3", 2)),
        model_name: None,
        options: JfetOptions {
            cgs: 3e-12,
            cgd: 2e-12,
            ..JfetOptions::default()
        },
        channel: ChannelType::NChannel,
        ac_mode: None,
    });
    // BJT0: base 0, collector 1, emitter 2 - v_be = 0.7, active.
    let bjt = Element::Bjt0(Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        None,
        None,
    ));
    // BJT1 (Gummel-Poon, serde-reachable): same terminals and bias.
    let bjt1_free = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q2"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(Bjt1Options::default()),
        None,
    ));
    let bjt1_caps = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q3"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(Bjt1Options {
            cje: Some(1e-12),
            cjc: Some(5e-13),
            ..Bjt1Options::default()
        }),
        None,
    ));

    let checks: Vec<(&str, Element, Vec<Numeric>, usize, bool)> = vec![
        ("mos0", mos_free, vec![2.0, 3.0, 0.0, 0.0], 4, true),
        ("mos0", mos_caps, vec![2.0, 3.0, 0.0, 0.0], 4, false),
        ("jfet0", jfet_free, vec![3.0, 1.0, 0.0], 3, true),
        ("jfet0", jfet_caps, vec![3.0, 1.0, 0.0], 3, false),
        ("bjt0", bjt, vec![0.7, 5.0, 0.0], 3, false),
        ("bjt1", bjt1_free, vec![0.7, 5.0, 0.0], 3, true),
        ("bjt1", bjt1_caps, vec![0.7, 5.0, 0.0], 3, false),
    ];

    checks
        .into_iter()
        .for_each(|(family, device, biases, terminals, reactive_free)| {
            let mut store = Elements::from_elements(&[device, far_resistor()]);
            let mut op_voltages = vec![0.0; 11];
            biases
                .iter()
                .enumerate()
                .for_each(|(idx, &v)| op_voltages[idx] = v);
            store.extract_ac_modes(&op_voltages, &[], 300.0);

            let terminal_set: std::collections::HashSet<usize> = (0..terminals).collect();

            let mut constant = Vec::new();
            store_ac_constant(family, &store, &mut constant);
            assert!(
                !constant.is_empty(),
                "the {family} must stamp a non-empty AC admittance when linearized"
            );
            let strayer = constant
                .iter()
                .find(|&&(r, c, _)| !terminal_set.contains(&r) || !terminal_set.contains(&c));
            assert!(
                strayer.is_none(),
                "the {family} AC stamp references a non-terminal variable: {strayer:?}"
            );

            let mut reactive = Vec::new();
            store_ac_reactive(family, &store, 1000.0, &mut reactive);
            if reactive_free {
                assert_reactive_stamps_are_skipped(family, &reactive);
            } else {
                assert_reactive_stamps_are_live(family, &reactive, &terminal_set);
            }
        });
}

/// Asserts the reactive-free contract: the dead susceptance stamping is
/// skipped entirely.
fn assert_reactive_stamps_are_skipped(family: &str, reactive: &[(usize, usize, ComplexNumeric)]) {
    assert!(
        reactive.is_empty(),
        "the reactive-free {family} must skip the dead susceptance stamping, got {reactive:?}"
    );
}

/// Sums the stamped values at one matrix position (the companion entries
/// may repeat positions across the block and the capacitance stamps).
fn stamped_sum(entries: &[(usize, usize, Numeric)], row: usize, col: usize) -> Numeric {
    entries
        .iter()
        .filter(|&&(r, c, _)| r == row && c == col)
        .map(|&(_, _, v)| v)
        .sum()
}

/// Sums the stamped values at one RHS node.
fn pair_sum(entries: &[(usize, Numeric)], node: usize) -> Numeric {
    entries
        .iter()
        .filter(|&&(n, _)| n == node)
        .map(|&(_, v)| v)
        .sum()
}

/// JFET Transient Capacitance Companions Pin The C/dt Stamps
///
/// **Given** two JFET stores at the same reverse-biased operating point
/// (v_gs = -1, v_gd = -4) under Backward-Euler coefficients with dt = 1 ns,
/// one with CGS = 3 pF / CGD = 2 pF stated and one reactive-free
/// **When** the nonlinear stamps are emitted in transient mode
/// **Then** the position-wise stamp delta is exactly the capacitance
/// companion: the hand-derived junction capacitances (depletion formula,
/// c_gs = cgs/1.5, c_gd = cgd/sqrt(6)) scaled by 1/dt between gate and
/// source/drain, plus the companion history currents on the same nodes -
/// and the reactive-free store stamps bit-identically to the caps-stated
/// store under DC coefficients
///
/// **Characterization**
/// - The 2026-12-29 transient capacitance gap fix: the stated gate
///   capacitances previously reached the AC path only. The expected
///   capacitances come from the hand-computed depletion formula, never
///   from the store; the history-current formula is the companion model's
///   own public API (its integration math is pinned there).
///
/// Tags: [contract,models]
#[test]
fn jfet_tran_capacitance_companions_pin_the_c_over_dt_stamps() {
    let dt = 1e-9;
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, dt);
    let x = vec![3.0, -1.0, 0.0];
    let previous = vec![3.0, -1.0, 0.0];
    let jfet = |cgs: Numeric, cgd: Numeric| {
        Element::Jfet0(Jfet0Bundle {
            name: Arc::from("J1"),
            drain: Some(var("d", 0)),
            gate: Some(var("g", 1)),
            source: Some(var("s", 2)),
            model_name: None,
            options: JfetOptions {
                cgs,
                cgd,
                ..JfetOptions::default()
            },
            channel: ChannelType::NChannel,
            ac_mode: None,
        })
    };

    let mut free_triplets = Vec::new();
    let mut free_pairs = Vec::new();
    Elements::from_elements(&[jfet(0.0, 0.0)])
        .jfets
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut free_triplets,
            &mut free_pairs,
        );

    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    Elements::from_elements(&[jfet(3e-12, 2e-12)])
        .jfets
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut cap_triplets,
            &mut cap_pairs,
        );

    // The hand-derived depletion capacitances at this bias (pb = 0.8,
    // grading m = 0.5): c = cjo / (1 - v/pb)^0.5.
    let c_gs = 3e-12 / (1.0 - -1.0 / 0.8f64).sqrt();
    let c_gd = 2e-12 / (1.0 - -4.0 / 0.8f64).sqrt();
    let g_gs = coeffs.capacitor_conductance(c_gs);
    let g_gd = coeffs.capacitor_conductance(c_gd);

    // Conductance companions: position-wise stamp delta (drain 0, gate 1,
    // source 2). The (g, g) position carries both capacitances.
    let expected = [
        ((1, 1), g_gs + g_gd),
        ((2, 2), g_gs),
        ((0, 0), g_gd),
        ((1, 2), -g_gs),
        ((2, 1), -g_gs),
        ((1, 0), -g_gd),
        ((0, 1), -g_gd),
    ];
    expected.into_iter().for_each(|((row, col), value)| {
        let delta = stamped_sum(&cap_triplets, row, col) - stamped_sum(&free_triplets, row, col);
        assert!(
            (delta - value).abs() <= 1e-9 * value.abs().max(1e-30),
            "companion conductance at ({row}, {col}): expected {value}, got delta {delta}"
        );
    });

    // History companions: the gate node carries both history currents, the
    // source/drain nodes their negations.
    let v_gs_prev = previous[1] - previous[2];
    let v_gd_prev = previous[1] - previous[0];
    let i_gs = coeffs.capacitor_history_current(c_gs, &[v_gs_prev], 0.0);
    let i_gd = coeffs.capacitor_history_current(c_gd, &[v_gd_prev], 0.0);
    let pair_delta = |node: usize| pair_sum(&cap_pairs, node) - pair_sum(&free_pairs, node);
    assert!(
        (pair_delta(1) - (i_gs + i_gd)).abs() <= 1e-9 * (i_gs + i_gd).abs().max(1e-30),
        "history current on the gate: expected {}, got {}",
        i_gs + i_gd,
        pair_delta(1)
    );
    assert!(
        (pair_delta(2) + i_gs).abs() <= 1e-9 * i_gs.abs().max(1e-30),
        "history current on the source: expected {}, got {}",
        -i_gs,
        pair_delta(2)
    );
    assert!(
        (pair_delta(0) + i_gd).abs() <= 1e-9 * i_gd.abs().max(1e-30),
        "history current on the drain: expected {}, got {}",
        -i_gd,
        pair_delta(0)
    );

    // Value-neutrality at DC: the caps-stated store under DC coefficients
    // stamps bit-identically to the reactive-free store in transient.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    Elements::from_elements(&[jfet(3e-12, 2e-12)])
        .jfets
        .nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut dc_triplets,
            &mut dc_pairs,
        );
    assert_eq!(dc_triplets, free_triplets, "DC stamps are cap-free");
    assert_eq!(dc_pairs, free_pairs, "DC pairs are cap-free");
}

/// BJT1 Transient Capacitance Companions Pin The C/dt Stamps
///
/// **Given** two Gummel-Poon BJT stores at the same active operating point
/// (v_be = 0.7, v_bc = -2.3, NPN) under Backward-Euler coefficients with
/// dt = 1 ns, one with CJE = 1 pF / CJC = 0.5 pF stated and one
/// reactive-free
/// **When** the nonlinear stamps are emitted in transient mode
/// **Then** the position-wise stamp delta is exactly the capacitance
/// companion: the hand-derived depletion capacitances (c_be limited to the
/// model's 0.9*vje forward bias, c_bc = cjc/(1 - v_bc/vjc)^mjc) scaled by
/// 1/dt between base and emitter/collector, plus the companion history
/// currents on the same nodes - and the reactive-free store stamps
/// bit-identically to the caps-stated store under DC coefficients
///
/// **Characterization**
/// - The 2026-12-29 Bjt1 reactive surface: the family previously had no
///   capacitance parameters at all. The expected capacitances come from the
///   hand-computed depletion formula with the model's forward-bias
///   limiting, never from the store; TF is left unstated so no diffusion
///   term enters the hand math.
///
/// Tags: [contract,models]
#[test]
fn bjt1_tran_capacitance_companions_pin_the_c_over_dt_stamps() {
    let dt = 1e-9;
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, dt);
    let x = vec![0.7, 3.0, 0.0];
    let previous = vec![0.7, 3.0, 0.0];
    let bjt1 = |cje: Numeric, cjc: Numeric| {
        Element::Bjt1(Bjt1Bundle::new(
            Arc::from("Q1"),
            Some(var("b", 0)),
            Some(var("c", 1)),
            Some(var("e", 2)),
            Some(Bjt1Options {
                cje: if cje <= 0.0 { None } else { Some(cje) },
                cjc: if cjc <= 0.0 { None } else { Some(cjc) },
                ..Bjt1Options::default()
            }),
            None,
        ))
    };

    let mut free_triplets = Vec::new();
    let mut free_pairs = Vec::new();
    Elements::from_elements(&[bjt1(0.0, 0.0)])
        .bjt1s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut free_triplets,
            &mut free_pairs,
        );

    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    Elements::from_elements(&[bjt1(1e-12, 5e-13)])
        .bjt1s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut cap_triplets,
            &mut cap_pairs,
        );

    // The hand-derived depletion capacitances at this bias (FC=0.5 default):
    // v_be=0.7 >= fc*vje=0.375 so the linearized extension applies;
    // v_bc=-2.3 < fc*vjc so the power law applies.
    let c_be = 1e-12 / (1.0 - 0.5f64).powf(1.0 + 0.33)
        * 0.5f64.mul_add(-(1.0 + 0.33), 1.0 + 0.33 * 0.7 / 0.75);
    let c_bc = 5e-13 / (1.0 - (-2.3f64) / 0.75).powf(0.33);
    let g_be = coeffs.capacitor_conductance(c_be);
    let g_bc = coeffs.capacitor_conductance(c_bc);

    // Conductance companions: position-wise stamp delta (base 0,
    // collector 1, emitter 2). The (b, b) position carries both.
    let expected = [
        ((0, 0), g_be + g_bc),
        ((2, 2), g_be),
        ((1, 1), g_bc),
        ((0, 2), -g_be),
        ((2, 0), -g_be),
        ((0, 1), -g_bc),
        ((1, 0), -g_bc),
    ];
    expected.into_iter().for_each(|((row, col), value)| {
        let delta = stamped_sum(&cap_triplets, row, col) - stamped_sum(&free_triplets, row, col);
        assert!(
            (delta - value).abs() <= 1e-9 * value.abs().max(1e-30),
            "companion conductance at ({row}, {col}): expected {value}, got delta {delta}"
        );
    });

    // History companions: the base node carries both history currents, the
    // emitter/collector nodes their negations.
    let v_be_prev = previous[0] - previous[2];
    let v_bc_prev = previous[0] - previous[1];
    let i_be = coeffs.capacitor_history_current(c_be, &[v_be_prev], 0.0);
    let i_bc = coeffs.capacitor_history_current(c_bc, &[v_bc_prev], 0.0);
    let pair_delta = |node: usize| pair_sum(&cap_pairs, node) - pair_sum(&free_pairs, node);
    assert!(
        (pair_delta(0) - (i_be + i_bc)).abs() <= 1e-9 * (i_be + i_bc).abs().max(1e-30),
        "history current on the base: expected {}, got {}",
        i_be + i_bc,
        pair_delta(0)
    );
    assert!(
        (pair_delta(2) + i_be).abs() <= 1e-9 * i_be.abs().max(1e-30),
        "history current on the emitter: expected {}, got {}",
        -i_be,
        pair_delta(2)
    );
    assert!(
        (pair_delta(1) + i_bc).abs() <= 1e-9 * i_bc.abs().max(1e-30),
        "history current on the collector: expected {}, got {}",
        -i_bc,
        pair_delta(1)
    );

    // Value-neutrality at DC: the caps-stated store under DC coefficients
    // stamps bit-identically to the reactive-free store in transient.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    Elements::from_elements(&[bjt1(1e-12, 5e-13)])
        .bjt1s
        .nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut dc_triplets,
            &mut dc_pairs,
        );
    assert_eq!(dc_triplets, free_triplets, "DC stamps are cap-free");
    assert_eq!(dc_pairs, free_pairs, "DC pairs are cap-free");
}

/// BJT0 Transient Capacitance Companions Pin The C/dt Stamps
///
/// **Given** two BJT stores at the same active operating point
/// (v_be = 0.7, v_bc = -2.3) under Backward-Euler coefficients with
/// dt = 1 ns, one with CJE = 1 pF / CJC = 0.5 pF stated and one
/// reactive-free
/// **When** the nonlinear stamps are emitted in transient mode
/// **Then** the position-wise stamp delta is exactly the capacitance
/// companion: the hand-derived depletion capacitances (c_be limited to the
/// model's 0.9*vje forward bias, c_bc = cjc/(1 - v_bc/vjc)^mjc) scaled by
/// 1/dt between base and emitter/collector, plus the companion history
/// currents on the same nodes - and the reactive-free store stamps
/// bit-identically to the caps-stated store under DC coefficients
///
/// **Characterization**
/// - The 2026-12-29 transient capacitance gap fix: the stated junction
///   capacitances previously reached the AC path only. The expected
///   capacitances come from the hand-computed depletion formula with the
///   model's forward-bias limiting, never from the store; TF is left
///   unstated so no diffusion term enters the hand math.
///
/// Tags: [contract,models]
#[test]
fn bjt0_tran_capacitance_companions_pin_the_c_over_dt_stamps() {
    let dt = 1e-9;
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, dt);
    let x = vec![0.7, 3.0, 0.0];
    let previous = vec![0.7, 3.0, 0.0];
    let bjt = |cje: Numeric, cjc: Numeric| {
        Element::Bjt0(Bjt0Bundle::new(
            Arc::from("Q1"),
            Some(var("b", 0)),
            Some(var("c", 1)),
            Some(var("e", 2)),
            Some(Bjt0Options {
                cje: if cje <= 0.0 { None } else { Some(cje) },
                cjc: if cjc <= 0.0 { None } else { Some(cjc) },
                ..Bjt0Options::default()
            }),
            None,
        ))
    };

    let mut free_triplets = Vec::new();
    let mut free_pairs = Vec::new();
    Elements::from_elements(&[bjt(0.0, 0.0)])
        .bjt0s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut free_triplets,
            &mut free_pairs,
        );

    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    Elements::from_elements(&[bjt(1e-12, 5e-13)])
        .bjt0s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut cap_triplets,
            &mut cap_pairs,
        );

    // The hand-derived depletion capacitances at this bias (FC=0.5 default):
    // v_be=0.7 >= fc*vje=0.375 so the linearized extension applies;
    // v_bc=-2.3 < fc*vjc so the power law applies.
    let c_be = 1e-12 / (1.0 - 0.5f64).powf(1.0 + 0.33)
        * 0.5f64.mul_add(-(1.0 + 0.33), 1.0 + 0.33 * 0.7 / 0.75);
    let c_bc = 5e-13 / (1.0 - (-2.3f64) / 0.75).powf(0.33);
    let g_be = coeffs.capacitor_conductance(c_be);
    let g_bc = coeffs.capacitor_conductance(c_bc);

    // Conductance companions: position-wise stamp delta (base 0,
    // collector 1, emitter 2). The (b, b) position carries both.
    let expected = [
        ((0, 0), g_be + g_bc),
        ((2, 2), g_be),
        ((1, 1), g_bc),
        ((0, 2), -g_be),
        ((2, 0), -g_be),
        ((0, 1), -g_bc),
        ((1, 0), -g_bc),
    ];
    expected.into_iter().for_each(|((row, col), value)| {
        let delta = stamped_sum(&cap_triplets, row, col) - stamped_sum(&free_triplets, row, col);
        assert!(
            (delta - value).abs() <= 1e-9 * value.abs().max(1e-30),
            "companion conductance at ({row}, {col}): expected {value}, got delta {delta}"
        );
    });

    // History companions: the base node carries both history currents, the
    // emitter/collector nodes their negations.
    let v_be_prev = previous[0] - previous[2];
    let v_bc_prev = previous[0] - previous[1];
    let i_be = coeffs.capacitor_history_current(c_be, &[v_be_prev], 0.0);
    let i_bc = coeffs.capacitor_history_current(c_bc, &[v_bc_prev], 0.0);
    let pair_delta = |node: usize| pair_sum(&cap_pairs, node) - pair_sum(&free_pairs, node);
    assert!(
        (pair_delta(0) - (i_be + i_bc)).abs() <= 1e-9 * (i_be + i_bc).abs().max(1e-30),
        "history current on the base: expected {}, got {}",
        i_be + i_bc,
        pair_delta(0)
    );
    assert!(
        (pair_delta(2) + i_be).abs() <= 1e-9 * i_be.abs().max(1e-30),
        "history current on the emitter: expected {}, got {}",
        -i_be,
        pair_delta(2)
    );
    assert!(
        (pair_delta(1) + i_bc).abs() <= 1e-9 * i_bc.abs().max(1e-30),
        "history current on the collector: expected {}, got {}",
        -i_bc,
        pair_delta(1)
    );

    // Value-neutrality at DC: the caps-stated store under DC coefficients
    // stamps bit-identically to the reactive-free store in transient.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    Elements::from_elements(&[bjt(1e-12, 5e-13)])
        .bjt0s
        .nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut dc_triplets,
            &mut dc_pairs,
        );
    assert_eq!(dc_triplets, free_triplets, "DC stamps are cap-free");
    assert_eq!(dc_pairs, free_pairs, "DC pairs are cap-free");
}

/// Asserts the reactive stamp set of a capacitance-stated device:
/// non-empty, confined to the device terminals, purely imaginary.
fn assert_reactive_stamps_are_live(
    family: &str,
    reactive: &[(usize, usize, ComplexNumeric)],
    terminal_set: &std::collections::HashSet<usize>,
) {
    assert!(
        !reactive.is_empty(),
        "the {family} must stamp a non-empty AC susceptance"
    );
    let strayer = reactive
        .iter()
        .find(|&&(r, c, _)| !terminal_set.contains(&r) || !terminal_set.contains(&c));
    assert!(
        strayer.is_none(),
        "the {family} AC susceptance references a non-terminal variable: {strayer:?}"
    );
    let real_part = reactive.iter().find(|&(_, _, y)| y.re.abs() >= 1e-24);
    assert!(
        real_part.is_none(),
        "the {family} AC susceptance must be imaginary, got {real_part:?}"
    );
}

/// Dispatches the per-family AC emitters for the sanity pin above.
fn store_ac_constant(
    family: &str,
    store: &Elements,
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
) {
    match family {
        "mos0" => store.mosfets.ac_constant_triplets(out),
        "jfet0" => store.jfets.ac_constant_triplets(out),
        "bjt0" => store.bjt0s.ac_constant_triplets(out),
        "bjt1" => store.bjt1s.ac_constant_triplets(out),
        _ => unreachable!(),
    }
}

/// Dispatches the per-family AC reactive emitters for the sanity pin.
fn store_ac_reactive(
    family: &str,
    store: &Elements,
    freq: Numeric,
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
) {
    match family {
        "mos0" => store.mosfets.ac_reactive_triplets(freq, out),
        "jfet0" => store.jfets.ac_reactive_triplets(freq, out),
        "bjt0" => store.bjt0s.ac_reactive_triplets(freq, out),
        "bjt1" => store.bjt1s.ac_reactive_triplets(freq, out),
        _ => unreachable!(),
    }
}
/// Every Stamped Position Is Declared In The Pattern
///
/// **Given** a 21-family parsed deck and a bundle-built store for the
/// families the SPICE grammar cannot express (gain, summer, integrator,
/// BJT1, coupled inductors)
/// **When** every family's stamp functions emit their triplets (constant,
/// nonlinear at a zero solution, time-variant at backward Euler) and the
/// store's declared sparsity pattern is read
/// **Then** every emitted position is declared in the pattern
///
/// **Characterization**
/// - The retired `pattern_completeness` invariant, store-side: a stamp
///   whose (row, col) is missing from the declared pattern is silently
///   dropped at assembly time, which can render the matrix singular. The
///   pattern the solver initializes from must cover every position the
///   families actually stamp. This is the store-level guard for the whole
///   surface (constant + nonlinear + time-variant), replacing the retired
///   per-element bundle test.
///
/// Tags: [invariant,models,pattern]
#[test]
fn every_stamped_position_is_declared_in_the_pattern() {
    let be = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);

    // Part 1: the 21-family parsed deck.
    let deck = "V1 1 0 5\nR1 1 2 1k\nR2 2 0 2k\nD1 2 0 DMOD\nM1 2 1 0 0 MMOD\nQ1 2 1 0 QMOD\nJ1 2 1 0 JMOD\nS1 2 0 1 0 SMOD\nW1 2 0 V1 WMOD\nC1 1 0 100n\nL1 2 0 1u\nVS 1 0 SIN 1 2 1k\nVST 2 0 STEP 0 5 1e-3\nVP 1 0 PULSE 0 3 0 1n 1n 2n 5n\nI1 2 0 1m\nIS 1 0 SIN 1m 2m 1k\nIST 2 0 STEP 0 5m 1e-3\nIP 1 0 PULSE 0 3m 0 1n 1n 2n 5n\nE1 2 0 1 0 10\nG1 2 0 1 0 1m\nF1 2 0 V1 10\nH1 2 0 V1 10\n.model DMOD D (is=1e-14 n=1)\n.model MMOD NMOS (level=1 vto=1 kp=1m)\n.model QMOD NPN (bf=100 is=1e-16)\n.model JMOD NJF (beta=1e-3 vto=-2)\n.model SMOD SW (ron=1 roff=1meg vt=1)\n.model WMOD CSW (ron=1 roff=1meg it=0.1)\n.op\n";
    let sim = parse_deck(deck);
    let store = &sim.store;
    let n_vars = sim.variables.len();
    let x_vec = vec![0.0; n_vars];
    let previous = vec![0.0; n_vars];
    let vt = 0.025;

    let mut actual: Vec<(usize, usize)> = Vec::new();
    let mut buf_triplets = Vec::new();
    let mut buf_pairs = Vec::new();

    store.resistors.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.diodes.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.mosfets.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.bjt0s.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.jfets.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .sws
        .nonlinear_stamps(&x_vec, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .csws
        .nonlinear_stamps(&x_vec, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .capacitors
        .time_variant_stamps(&be, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .inductors
        .time_variant_stamps(&be, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.vsources.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vsource_sins.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vsource_steps.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vsource_pulses.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vcvss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vccss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.cccss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.ccvss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    assert!(
        !actual.is_empty(),
        "the deck must produce stamp positions to test"
    );
    assert_pattern_covers("21-family deck", store, &actual);

    // Part 2: the families the SPICE grammar cannot express - gain,
    // summer, integrator, BJT1 and the coupled pair - built from bundles.
    let elements = [
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-3,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L2"),
            Some(var("3", 2)),
            Some(var("4", 3)),
            1e-3,
        )),
        Element::CoupledInductors(CoupledInductorsBundle::new(
            Arc::from("K1"),
            Arc::from("L1"),
            Arc::from("L2"),
            0.9,
        )),
        Element::Gain(GainBundle::new(
            Arc::from("A1"),
            Some(var("5", 4)),
            Some(var("6", 5)),
            2.0,
        )),
        Element::Summer(SummerBundle::new(
            Arc::from("SUM"),
            vec![var("7", 6), var("8", 7)],
            Some(var("9", 8)),
            Some(vec![1.0, 2.0]),
        )),
        Element::Integrator(IntegratorBundle::new(
            Arc::from("U1"),
            Some(var("10", 9)),
            Some(var("11", 10)),
            100.0,
            0.0,
        )),
        Element::Bjt1(Bjt1Bundle::new(
            Arc::from("Q2"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            None,
            None,
            None,
        )),
    ];
    let store2 = Elements::from_elements(&elements);

    let mut actual2: Vec<(usize, usize)> = Vec::new();
    let mut t2 = Vec::new();
    let mut p2 = Vec::new();

    store2.inductors.time_variant_stamps(&be, &mut t2, &mut p2);
    actual2.extend(positions_of(&t2));
    t2.clear();
    p2.clear();

    store2
        .coupled_inductors
        .time_variant_stamps(&be, &mut t2, &mut p2);
    actual2.extend(positions_of(&t2));
    t2.clear();
    p2.clear();

    store2.gains.constant_triplets(&mut t2);
    actual2.extend(positions_of(&t2));
    t2.clear();

    store2.summers.constant_triplets(&mut t2);
    actual2.extend(positions_of(&t2));
    t2.clear();

    store2.integrators.time_variant_triplets(&be, &mut t2);
    actual2.extend(positions_of(&t2));
    t2.clear();

    store2
        .bjt1s
        .nonlinear_stamps(&[0.0; 11], vt, &be, &[0.0; 11], &mut t2, &mut p2);
    actual2.extend(positions_of(&t2));

    assert!(
        !actual2.is_empty(),
        "the extra store must produce stamp positions to test"
    );
    assert_pattern_covers("extra families", &store2, &actual2);
}

/// MOSFET AC Constant Stamps Pin The Hand-Derived Small-Signal Values
///
/// **Given** an NMOS (KP = 1e-3, VTO = 1.0, LAMBDA = 0.02) with
/// gate/drain/source/bulk on variables 0-3, biased at V_GS = 2.5, V_DS =
/// 3.0 with the body tied to the source (V_BS = 0, as the store assumes)
/// **When** it is linearized and its AC constant triplets are emitted
/// **Then** they stamp the Shichman-Hodges small-signal model with
/// hand-computed values: V_OV = V_GS - VTO = 1.5, CLM = 1 + LAMBDA*V_DS =
/// 1.06, I_D = KP/2 * V_OV^2 * CLM = 1.1925e-3, g_m = 2*I_D/V_OV =
/// 1.59e-3, g_ds = LAMBDA*I_D = 2.385e-5 - the g_ds conductance across
/// drain-source plus the g_m VCCS sensing gate-source and driving
/// drain-source, in the exact 4+4 pattern, all purely real
///
/// **Characterization**
/// - The textbook saturation small-signal (g_m = 2*I_D/V_OV, g_ds =
///   LAMBDA*I_D) at a fixed bias, hand-computed; store-direct. Closes the
///   MOS half of the criterion-2 AC value gap with independently derived
///   values (never store output). The reactive j*omega*C susceptances stay
///   with the structural non-emptiness pin.
///
/// Tags: [contract,models]
#[test]
fn mos_ac_stamps_pin_the_small_signal_values() {
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(var("4", 3)),
        Some(Mos0Options {
            kp: 1e-3,
            vt0: 1.0,
            lambda: Some(0.02),
            ..Default::default()
        }),
    ));
    let mut store = Elements::from_elements(&[mos]);
    let mut op_voltages = vec![0.0; 4];
    op_voltages[0] = 2.5; // gate
    op_voltages[1] = 3.0; // drain
    // source (idx 2) and bulk (idx 3) stay at ground -> V_BS = 0
    store.extract_ac_modes(&op_voltages, &[], 300.0);

    // Hand-derived Shichman-Hodges small-signal at this bias point:
    //   V_OV = 2.5 - 1.0 = 1.5;   CLM = 1 + 0.02 * 3.0 = 1.06
    //   I_D = (1e-3 / 2) * 1.5^2 * 1.06 = 1.1925e-3
    //   g_m = 2 * I_D / V_OV = 1.59e-3;   g_ds = LAMBDA * I_D = 2.385e-5
    let gm = 1.59e-3;
    let gds = 2.385e-5;

    let mut constant = Vec::new();
    store.mosfets.ac_constant_triplets(&mut constant);
    assert_eq!(constant.len(), 8, "g_ds (4 entries) + g_m VCCS (4)");

    // Stamp order: the g_ds conductance block, then the g_m VCCS block.
    let expected: [(usize, usize, f64); 8] = [
        (1, 1, gds),
        (2, 2, gds),
        (1, 2, -gds),
        (2, 1, -gds),
        (1, 0, gm),
        (1, 2, -gm),
        (2, 0, -gm),
        (2, 2, gm),
    ];
    constant.iter().zip(expected).for_each(|(entry, exp)| {
        let (r, c, y) = entry;
        let (er, ec, ev) = exp;
        assert_eq!((*r, *c), (er, ec), "stamp position");
        assert!(
            y.im.abs() < 1e-18,
            "the AC constant stamp must be real, got {y:?}"
        );
        assert!(
            (y.re - ev).abs() <= 1e-9 * ev.abs(),
            "at ({er}, {ec}): expected {ev}, got {y:?}"
        );
    });
}

/// JFET AC Constant Stamps Pin The Hand-Derived Small-Signal Values
///
/// **Given** an NJFET (BETA = 1e-4, VTO = -2.0, LAMBDA = 0.02) with
/// drain/gate/source on variables 0-2, biased at V_GS = -1.0 (gate junction
/// reverse-biased) and V_DS = 3.0 (saturation, since V_DS >= V_OV = 1.0)
/// **When** it is linearized and its AC constant triplets are emitted
/// **Then** the channel stamps the hand-computed Shichman-Hodges values
/// g_m = BETA * V_OV * CLM = 1.06e-4 and g_ds = LAMBDA * I_base = 1e-6
/// (I_base = BETA/2 * V_OV^2 = 5e-5, CLM = 1 + LAMBDA*V_DS = 1.06), while
/// the reverse-biased gate junctions contribute only ~1e-30 conductances
///
/// **Characterization**
/// - The textbook JFET saturation small-signal at a fixed bias,
///   hand-computed; store-direct. Closes the JFET half of the criterion-2
///   AC value gap. The negligible gate-junction conductances are filtered
///   out; the reactive j*omega*C gate susceptances stay with the structural
///   pin.
///
/// Tags: [contract,models]
#[test]
fn jfet_ac_stamps_pin_the_small_signal_values() {
    let jfet = Element::Jfet0(Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(var("1", 0)),
        gate: Some(var("2", 1)),
        source: Some(var("3", 2)),
        model_name: None,
        options: JfetOptions {
            beta: 1e-4,
            vto: -2.0,
            lambda: 0.02,
            ..Default::default()
        },
        channel: ChannelType::NChannel,
        ac_mode: None,
    });
    let mut store = Elements::from_elements(&[jfet]);
    let mut op_voltages = vec![0.0; 3];
    op_voltages[0] = 3.0; // drain
    op_voltages[1] = -1.0; // gate (reverse-biased junction)
    // source (idx 2) at ground
    store.extract_ac_modes(&op_voltages, &[], 300.0);

    // Hand-derived Shichman-Hodges JFET small-signal (reverse-biased gate,
    // saturation):
    //   V_OV = V_GS - VTO = -1 - (-2) = 1.0;   CLM = 1 + 0.02 * 3.0 = 1.06
    //   I_base = BETA/2 * V_OV^2 = 5e-5
    //   g_m = BETA * V_OV * CLM = 1.06e-4;   g_ds = LAMBDA * I_base = 1e-6
    let gm = 1.06e-4;
    let gds = 1e-6;

    let mut constant = Vec::new();
    store.jfets.ac_constant_triplets(&mut constant);
    // The reverse-biased gate junctions stamp ~1e-30 conductances; drop them
    // so the channel entries (g_ds + g_m) stand alone.
    let significant: Vec<(usize, usize, ComplexNumeric)> = constant
        .iter()
        .copied()
        .filter(|entry| entry.2.re.abs() > 1e-15)
        .collect();
    assert_eq!(significant.len(), 8, "g_ds (4) + g_m VCCS (4)");

    // Stamp order: the g_ds conductance block (drain-source), then the g_m
    // VCCS block. drain=0, gate=1, source=2.
    let expected: [(usize, usize, f64); 8] = [
        (0, 0, gds),
        (2, 2, gds),
        (0, 2, -gds),
        (2, 0, -gds),
        (0, 1, gm),
        (0, 2, -gm),
        (2, 1, -gm),
        (2, 2, gm),
    ];
    significant.iter().zip(expected).for_each(|(entry, exp)| {
        let (r, c, y) = entry;
        let (er, ec, ev) = exp;
        assert_eq!((*r, *c), (er, ec), "stamp position");
        assert!(
            y.im.abs() < 1e-18,
            "the AC constant stamp must be real, got {y:?}"
        );
        assert!(
            (y.re - ev).abs() <= 1e-9 * ev.abs(),
            "at ({er}, {ec}): expected {ev}, got {y:?}"
        );
    });
}

/// The (row, col) positions of a triplet list.
fn positions_of(triplets: &[(usize, usize, Numeric)]) -> Vec<(usize, usize)> {
    triplets.iter().map(|&(r, c, _)| (r, c)).collect()
}

/// Assert every actual position is declared in the store's real pattern.
fn assert_pattern_covers(label: &str, store: &Elements, actual: &[(usize, usize)]) {
    let mut real = Vec::new();
    let mut cplx = Vec::new();
    store.stamp_patterns(&mut real, &mut cplx);
    let declared: std::collections::HashSet<(usize, usize)> = real.into_iter().collect();
    actual.iter().for_each(|&(r, c)| {
        assert!(
            declared.contains(&(r, c)),
            "{label}: stamp at ({r}, {c}) is missing from the declared pattern - \
             a pattern-based solver would drop this entry"
        );
    });
}
