//! Regression tests for identified issues in Splice
//!
//! Tests marked `#[ignore = "..."]` document known bugs/unimplemented behavior.
//! Remove `#[ignore]` after the corresponding fix is implemented.

use crate::SimulationResults;
use crate::api::{Schematic, SimOptions, simulate};
use crate::frontends::create_simulation_from_spice;
use crate::models::Element;
use crate::models::Unit;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::simulation_result::VariableTable;
use crate::sim::{PreparedSimulation, Simulator, simulation_result::Sim};
use crate::solver::FaerSolver;
use crate::spot::ComplexNumeric;
use crate::spot::UT;

// ============================================================================
// CRITICAL: API with constructed elements
// ============================================================================

/// [Regression] API simulation with constructed elements
///
/// **Given** a Schematic with Element constructor elements (node names only)
/// **When** simulate() is called
/// **Then** node names are resolved to variable indices and the OP succeeds
///
/// **Characterization**
/// - Node names from Element constructors must resolve so V(in) is exactly 5 V.
///
/// Tags: [regression,frontend,numerical]
#[test]
fn test_api_simulate_with_constructed_elements() {
    // Given: Schematic with elements from constructors (nodes are names)
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::resistor("R1", "in", "out", 1000.0))
        .expect("resistor");
    schematic
        .add_element(Element::vsource("V1", "in", "0", 5.0))
        .expect("vsource");

    // When: simulate() is called
    let mut options = SimOptions::new();
    options.op();
    let results = simulate(&schematic, &options).expect("simulate");

    // Then: the source voltage appears at node "in"
    let v_in = results.voltage("in").expect("V(in) should be present");
    assert!((v_in - 5.0).abs() < 1e-9, "V(in) = {v_in}, expected 5.0");
}

/// [Regression] Constructed element node names are kept
///
/// **Given** an Element::resistor() call with node names
/// **When** it is added to a Schematic
/// **Then** both nodes become variables of the schematic
///
/// **Characterization**
/// - Both constructor node names appear as variables, in order.
///
/// Tags: [regression,frontend]
#[test]
fn test_resistor_constructor_nodes_resolved() {
    // Given: a resistor with node names
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::resistor("R1", "nodeA", "nodeB", 1000.0))
        .expect("resistor");

    // Then: both node names exist as variables
    let names: Vec<_> = schematic
        .simulation
        .variables
        .iter()
        .map(|var| var.name().to_string())
        .collect();
    assert_eq!(names, vec!["nodeA", "nodeB"]);
}

/// [Regression] Constructed vsource keeps branch and node variables
///
/// **Given** an Element::vsource() call with node names
/// **When** it is added to a Schematic
/// **Then** the branch and both nodes become variables of the schematic
///
/// **Characterization**
/// - Branch and node variables appear for a constructed source, in order.
///
/// Tags: [regression,frontend]
#[test]
fn test_vsource_constructor_nodes_resolved() {
    // Given: a voltage source with node names
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::vsource("V1", "nodeA", "nodeB", 5.0))
        .expect("vsource");

    // Then: branch current and both node names exist as variables
    let names: Vec<_> = schematic
        .simulation
        .variables
        .iter()
        .map(|var| var.name().to_string())
        .collect();
    assert_eq!(names, vec!["I(V1)", "nodeA", "nodeB"]);
}

// ============================================================================
// CRITICAL: BJT Not Wired to Simulator
// ============================================================================

/// [Regression] BJT nonlinear stamping wired
///
/// **Given** a BJT element with all terminals connected
/// **When** get_nonlinear_triples/pairs are called
/// **Then** they return Some (BJT is wired into simulator)
///
/// **Characterization**
/// - Wiring check: BJT is nonlinear and yields indices, triples and pairs; values unchecked.
///
/// Tags: [regression,models]
#[test]
fn test_bjt_nonlinear_stamping_wired() {
    use crate::models::Variable;
    use crate::models::bjt::{Bjt0Bundle, Bjt0Options};
    use std::sync::Arc;

    // Given: BJT with base, collector, emitter connected
    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(Bjt0Options::default()),
        None,
    );

    let elem = Element::Bjt0(bjt);
    // Then: BJT is marked nonlinear and returns stamping data
    assert!(elem.is_nonlinear(), "BJT should be nonlinear");
    assert!(
        elem.get_stamp_indices().is_some(),
        "BJT should expose triple indices"
    );
    assert!(elem.get_nonlinear_triples(&[0.0, 0.0, 0.0], UT).is_some());
    assert!(elem.get_nonlinear_pairs(&[0.0, 0.0, 0.0]).is_some());
}

/// [Regression] BJT SPICE simulation converges
///
/// **Given** a BJT circuit with proper bias (Vb=0.7V, Vc=5V)
/// **When** OP analysis runs
/// **Then** simulation converges with finite voltages
///
/// **Characterization**
/// - BJT OP converges with finite voltages and V(b) ~ 0.7 V.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_bjt_spice_simulation() {
    // Given: BJT with voltage-source bias (forward-active region)
    let netlist = r#"
Vb b 0 0.7
Vc c 0 5.0
Q1 c b 0 QMOD
.op
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: all node voltages are finite
    let v_b = get_op_voltage(&results, "b").expect("node b should exist");
    let v_c = get_op_voltage(&results, "c").expect("node c should exist");
    assert!(v_b.is_finite(), "V(b) should be finite, got {v_b}");
    assert!(v_c.is_finite(), "V(c) should be finite, got {v_c}");
    // And: Vb ≈ 0.7V (set by source)
    assert!((v_b - 0.7).abs() < 0.1, "V(b) should be ~0.7V, got {v_b}");
}

/// [Regression] Zener diode breakdown clamps the output voltage
///
/// **Given** a Zener diode (BV=5.0, IBV=1e-3) reverse-biased through 1k
///         from a 10V source (netlist: test/zener_diode_test.cir, the
///         DC sweep form with the `DC` keyword and blank lines)
/// **When** the OP analysis runs
/// **Then** the diode node clamps to the breakdown region (4.9V..5.3V)
///         and the branch current matches Ohm's law across the resistor.
///         This pins three fixes: the silent SPACE pair that swallowed
///         the diode model name, the model-type alternation that
///         consumed the first `.model` parameter, and the breakdown
///         knee continuity that left load lines without a DC solution.
///
/// **Characterization**
/// - Zener clamps to 4.9-5.3 V and the branch current matches Ohm's law across R1.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_zener_diode_breakdown_clamps() {
    // Given: Zener circuit from test/zener_diode_test.cir
    let netlist = r#"
.model DZENER D (IS=1e-9 N=1.5 BV=5.0 IBV=1e-3)

V1 1 0 DC 10
R1 1 2 1k
D1 0 2 DZENER
.op
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: the diode clamps node 2 around the breakdown voltage.
    let v2 = get_op_voltage(&results, "2").expect("node 2 should exist");
    assert!(
        (4.9..5.3).contains(&v2),
        "V(2) should clamp near BV=5.0, got {v2}"
    );

    // And: the branch current magnitude is consistent with the resistor
    // drop (the MNA branch convention reports current into the source).
    let i_branch = results
        .results
        .iter()
        .find_map(|r| match r {
            Sim::Op(vars) => vars.iter().find(|(idx, _)| *idx == 0).map(|(_, v)| v),
            _ => None,
        })
        .expect("branch current should exist");
    let expected = (10.0 - v2) / 1000.0;
    assert!(
        (i_branch.abs() - expected).abs() < 1e-6,
        "|I(V1)| = {} should match (V1-V2)/R1 = {expected}",
        i_branch.abs()
    );
}

/// [Regression] Reverse-biased diode AC sweep shows the depletion corner
///
/// **Given** a 1N4148 reverse-biased at -5V through 1k (netlist:
///         test/diode_ac_simple.cir - DC keyword + AC magnitude on one
///         source, `.ac dec` standard order, `.out V(2)`)
/// **When** the AC sweep runs from 1kHz to 100MHz
/// **Then** the output is flat at low frequency and rolls off at the
///         depletion-capacitance corner 1/(2*pi*R1*Cj) ~ 132 MHz
///         (V(2) stays above 0.99 until 10 MHz and falls below 0.85
///         at 100 MHz). This pins the pure-AC source form, the standard
///         `.ac` order and the diode AC linearization.
///
/// **Characterization**
/// - Reverse-biased diode AC: flat at 1 kHz and rolled off below 0.85 at 100 MHz.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_reverse_diode_ac_rolloff() {
    // Given: reverse-biased diode AC circuit from test/diode_ac_simple.cir
    let netlist = r#"
.model D1N4148 D (IS=2.495e-9, RS=0.4755, N=1.679, CJO=1.7e-12, VJ=1.0, M=0.1959, TT=3.03e-9, BV=100, IBV=1e-4)

V1 1 0 DC -5 AC 1
R1 1 2 1k
D1 2 0 D1N4148

.ac dec 10 1k 100meg
.out V(2)
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: extract |V(2)| at 1 kHz and 100 MHz from the AC sweep.
    let points = results
        .results
        .iter()
        .find_map(|r| match r {
            Sim::Ac(points) => Some(points),
            _ => None,
        })
        .expect("AC results");
    let magnitude_at = |freq: f64| {
        points
            .iter()
            .find(|(f, _)| (f - freq).abs() < freq * 0.01)
            .map(|(_, values)| ac_node_magnitude(values, 2))
            .unwrap_or_else(|| panic!("frequency {freq} in sweep"))
    };

    let low = magnitude_at(1000.0);
    let high = magnitude_at(1.0e8);
    assert!(
        low > 0.99,
        "|V(2)| at 1 kHz should be ~1 (capacitor open), got {low}"
    );
    assert!(
        high < 0.85,
        "|V(2)| at 100 MHz should roll off past the ~132 MHz corner, got {high}"
    );
}

/// Magnitude of one node's complex AC value.
fn ac_node_magnitude(values: &[(usize, ComplexNumeric)], idx: usize) -> f64 {
    values
        .iter()
        .find(|(i, _)| *i == idx)
        .map(|(_, v)| v.norm())
        .expect("node in AC values")
}

// ============================================================================
// VSourcePulse wiring (fixed 2026-12-18)
// ============================================================================

/// [Regression] VSourcePulse is wired through Element
///
/// **Given** a configured VSourcePulse element
/// **When** get_constant_triples and the time-variant pairs are called
/// **Then** the branch row is stamped and the source value comes from the
/// time-variant path (`None` time = DC/initial value)
///
/// **Characterization**
/// - Wiring check only: constant triples and time-variant pairs are non-empty.
///
/// Tags: [regression,models]
#[test]
fn test_vsource_pulse_is_wired_through_element() {
    use crate::models::Variable;
    use crate::models::vsource_pulse::VSourcePulseBundle;
    use std::sync::Arc;

    // Given: configured VSourcePulse
    let pulse = VSourcePulseBundle::builder(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0),
    )
    .nodes(
        Some(Variable::new(Arc::from("0"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("out"), Unit::Volt, 2)),
    )
    .initial_value(0.0)
    .pulsed_value(5.0)
    .delay_time(1e-6)
    .rise_time(1e-9)
    .fall_time(1e-9)
    .pulse_width(1e-6)
    .period(10e-6)
    .build();

    let elem = Element::VSourcePulse(pulse);

    // Then: the branch row is part of the constant triples ...
    let triples = elem
        .get_constant_triples()
        .expect("VSourcePulse stamps its branch row");
    assert!(
        !triples.as_slice().is_empty(),
        "branch row triples: {triples:?}"
    );

    // ... and the source value lives in the time-variant path.
    let pairs = elem
        .get_time_variant_pairs(None, &CompanionCoeffs::dc())
        .expect("VSourcePulse provides its value at the given time");
    assert!(!pairs.as_slice().is_empty(), "pairs: {pairs:?}");
}

// ============================================================================
// ISource STEP/PULSE grammar + STEP SI suffixes (fixed 2026-12-26)
// ============================================================================

/// [Regression] ISource STEP is wired through the SPICE grammar
///
/// **Given** a deck with a step current source using SI-suffixed values
/// **When** the transient runs to after the delay time
/// **Then** the node voltage reflects the stepped current (V = -I·R for
/// current flowing out of the node)
///
/// **Characterization**
/// - Output-level: the grammar rule, the dispatch and the SI suffixes
///   (`1m`, `1u`) must all work; the final value pins the amplitude.
///
/// Tags: [regression,frontend,numerical]
#[test]
fn test_isource_step_spice_grammar() {
    // Given: step current source with SI suffixes, load resistor to ground
    let netlist = r#"
* isource step grammar
I1 1 0 STEP 0 1m 1u
R1 1 0 1k
.tran 1n 5u
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: after the 1 us delay the node sits at -1 mA * 1 kOhm
    let v1 = get_tran_final_voltage(&results, "1").expect("node 1 should exist");
    assert!(
        (v1 - (-1.0)).abs() < 1e-6,
        "V(1) should be -1 V after the step, got {v1}"
    );
}

/// [Regression] ISource PULSE is wired through the SPICE grammar
///
/// **Given** a deck with a pulse current source (SI-suffixed timings) that is
/// still ON at the end of the transient
/// **When** the transient runs
/// **Then** the node voltage reflects the pulsed current
///
/// **Characterization**
/// - Output-level lock for the `ELE_ISOURCE_PULSE` grammar rule and the
///   SI-suffixed time fields.
///
/// Tags: [regression,frontend,numerical]
#[test]
fn test_isource_pulse_spice_grammar() {
    // Given: pulse current source ON at tstop (delay 1 us, width 10 us)
    let netlist = r#"
* isource pulse grammar
I1 1 0 PULSE 0 1m 1u 1n 1n 10u 100u
R1 1 0 1k
.tran 1n 5u
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: inside the pulse the node sits at -1 mA * 1 kOhm
    let v1 = get_tran_final_voltage(&results, "1").expect("node 1 should exist");
    assert!(
        (v1 - (-1.0)).abs() < 1e-6,
        "V(1) should be -1 V inside the pulse, got {v1}"
    );
}

/// [Regression] VSource STEP accepts SI-suffixed time fields
///
/// **Given** a step voltage source with a `1u` step time
/// **When** the transient runs past the step
/// **Then** the node voltage equals the stepped value
///
/// **Characterization**
/// - Output-level lock: the step-source values go through the SI-aware value
///   parser (they previously used a plain f64 parse and rejected `1u`).
///
/// Tags: [regression,frontend,numerical]
#[test]
fn test_vsource_step_si_suffix() {
    // Given: step voltage source with an SI-suffixed step time
    let netlist = r#"
* vsource step si suffix
V1 1 0 STEP 0 5 1u
R1 1 0 1k
.tran 1n 5u
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: after the 1 us step the node carries the stepped 5 V
    let v1 = get_tran_final_voltage(&results, "1").expect("node 1 should exist");
    assert!(
        (v1 - 5.0).abs() < 1e-6,
        "V(1) should be 5 V after the step, got {v1}"
    );
}

// ============================================================================
// CRITICAL: VCVS Mis-stamped
// ============================================================================

/// [Regression] VCVS gain simulation
///
/// **Given** a VCVS circuit (gain=2, Vin=5V)
/// **When** OP analysis runs
/// **Then** V(out) = 10V (gain × Vin)
///
/// **Characterization**
/// - VCVS gain: V(out) = 2 * V(in) = 10 V.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_vcvs_gain_simulation() {
    // Given: VCVS with gain=2, Vin=5V, load resistor
    let netlist = r#"
V1 in 0 5.0
E1 out 0 in 0 2.0
R1 out 0 1000.0
.op
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: V(out) = gain × V(in)
    let v_in = get_op_voltage(&results, "in").expect("node in should exist");
    let v_out = get_op_voltage(&results, "out").expect("node out should exist");
    assert!((v_in - 5.0).abs() < 0.1, "V(in) should be 5V, got {v_in}");
    assert!(
        (v_out - 10.0).abs() < 0.1,
        "V(out) should be 10V (gain*5), got {v_out}"
    );
}

// ============================================================================
// CRITICAL: CCVS Mis-stamped
// ============================================================================

/// [Regression] CCVS gain simulation with floating output
///
/// **Given** a CCVS circuit (gain=1000, I(V1)=-1mA) with both output nodes
/// connected through equal load resistors
/// **When** OP analysis runs
/// **Then** V(out)-V(mid) = gain × I(V1) = -1V, split symmetrically as -0.5V/+0.5V
///
/// **Characterization**
/// - Floating CCVS output: exact -0.5/+0.5 split and -1 V differential.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_ccvs_gain_simulation() {
    // Given: CCVS with gain=1000 controlled by V1's branch current
    let netlist = r#"
V1 in 0 1.0
R1 in 0 1000.0
H1 out mid V1 1000.0
R2 out 0 1000.0
R3 mid 0 1000.0
.op
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: the branch equation forces V(out)-V(mid) = gain × I(V1)
    let v_out = get_op_voltage(&results, "out").expect("node out should exist");
    let v_mid = get_op_voltage(&results, "mid").expect("node mid should exist");
    assert!(
        (v_out - (-0.5)).abs() < 1e-4,
        "V(out) should be -0.5V, got {v_out}"
    );
    assert!(
        (v_mid - 0.5).abs() < 1e-4,
        "V(mid) should be 0.5V, got {v_mid}"
    );
    assert!(
        ((v_out - v_mid) - (-1.0)).abs() < 1e-4,
        "V(out)-V(mid) should be gain×I(V1) = -1V, got {}",
        v_out - v_mid
    );
}

/// [Regression] CCVS with grounded output terminal
///
/// **Given** a CCVS whose negative output terminal is ground
/// **When** OP analysis runs
/// **Then** V(out) = gain × I(V1) = -1V
/// (previously the whole stamp was dropped when any terminal was ground)
///
/// **Characterization**
/// - Grounded CCVS output: V(out) = gain * I(V1) = -1 V.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_ccvs_grounded_terminal_simulation() {
    // Given: CCVS with the negative output terminal at ground
    let netlist = r#"
V1 in 0 1.0
R1 in 0 1000.0
H1 out 0 V1 1000.0
R2 out 0 1000.0
.op
"#;

    // When: simulation runs
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: V(out) = gain × I(V1), with I(V1) = -1mA
    let v_out = get_op_voltage(&results, "out").expect("node out should exist");
    assert!(
        (v_out - (-1.0)).abs() < 1e-4,
        "V(out) should be -1V (gain×I(V1)), got {v_out}"
    );
}

// ============================================================================
// CRITICAL: Coupled Inductors M=0
// ============================================================================

/// [Regression] Coupled inductors mutual inductance
///
/// **Given** coupled inductors (L1=L2=1mH, k=0.9)
/// **When** prepare_simulation runs
/// **Then** M = k×√(L1×L2) = 0.9mH
///
/// **Characterization**
/// - Mutual inductance equals k*sqrt(L1*L2) after preparation.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_coupled_inductors_mutual_inductance() {
    // Given: coupled inductors with k=0.9
    let netlist = r#"
V1 0 1 1
L1 1 0 0.001
L2 2 0 0.001
K1 L1 L2 0.9
R1 2 0 1000
.tran 0.000001 0.005
"#;

    // When: simulation is prepared
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim)
        .expect("prepare")
        .into_inner();

    // Then: mutual inductance is calculated correctly
    let mut found = false;
    sim.elements.iter().for_each(|elem| {
        if let Element::CoupledInductors(ci) = elem {
            found = true;
            let expected = 0.9_f64 * (0.001_f64 * 0.001_f64).sqrt();
            assert!(
                (ci.mutual_inductance() - expected).abs() < 1e-12,
                "Mutual inductance should be {expected}, got {}",
                ci.mutual_inductance()
            );
        }
    });
    assert!(found, "expected a CoupledInductors element");
}

// ============================================================================
// HIGH: Inductor Transient History Bug
// ============================================================================

/// [Regression] Inductor history accumulation across transient steps
///
/// **Given** an RL circuit with a step voltage source
/// **When** transient simulation runs to steady state
/// **Then** inductor acts as short and V(2) approaches 10V
///
/// **Characterization**
/// - RL step response reaches ~10 V at steady state.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_rl_transient_steady_state() {
    // Given: RL circuit with step voltage source
    let netlist = r#"
V1 1 0 STEP 0 10 0.5
L1 1 2 0.1
R1 2 0 10
.tran 0.01 5
"#;

    // When: transient simulation is executed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: inductor acts as short at steady state, V(2) ~ 10V
    let v2 = get_tran_final_voltage(&results, "2").expect("node 2 should exist");
    assert!(
        (v2 - 10.0).abs() < 0.5,
        "Steady-state V(2) should be ~10V, got {v2}"
    );
}

// ============================================================================
// HIGH: Integration Method Issues
// ============================================================================

/// [Regression] Backward Euler integration method verification
///
/// **Given** an RC circuit with DC voltage source
/// **When** transient simulation runs with backward Euler method
/// **Then** final voltage is finite and valid
///
/// **Characterization**
/// - Only asserts the final voltage is finite; any sensible result passes.
///
/// Tags: [regression,models,fragile]
#[test]
fn test_backward_euler_tran_finite() {
    // Given: RC circuit with DC voltage source
    let netlist = r#"
V1 0 1 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 0.000001 0.01
"#;

    // When: transient simulation runs with backward Euler
    let sim_be = create_simulation_from_spice(netlist).expect("parse");
    let sim_be = PreparedSimulation::try_from(sim_be).expect("prepare");
    let mut sim_be: Simulator<FaerSolver> = Simulator::try_from(sim_be).expect("conversion");
    let results_be = sim_be.run().expect("simulate");

    // Then: final voltage is finite
    let v_be = get_tran_final_voltage(&results_be, "2").expect("node 2 should exist");
    assert!(v_be.is_finite(), "BE final voltage should be finite");
}

/// [Regression] Trapezoidal integration coefficient consistency
///
/// **Given** an RC circuit with DC voltage source
/// **When** transient simulation runs with trapezoidal method
/// **Then** capacitor voltage charges toward source voltage
///
/// **Characterization**
/// - Asserts the capacitor voltage is in (0, 5.5]; a weak charging bound.
///
/// Tags: [regression,models,fragile]
#[test]
fn test_trapezoidal_consistency() {
    use crate::sim::options::{IntegrationMethodEnum, SimulationOption};

    // Given: RC circuit with DC voltage source
    let netlist = r#"
V1 1 0 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 0.000001 0.01
"#;

    // When: transient simulation runs with trapezoidal method
    let mut sim = create_simulation_from_spice(netlist).expect("parse");
    sim.options.push(SimulationOption::IntegrationMethod(
        IntegrationMethodEnum::Trapezoidal,
    ));
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: capacitor voltage charges toward source voltage
    let v2 = get_tran_final_voltage(&results, "2").expect("node 2 should exist");
    assert!(v2 > 0.0 && v2 <= 5.5, "V(2) should be charging, got {v2}");
}

/// [Regression] BDF (Gear) integration method verification
///
/// **Given** an RC circuit with DC voltage source
/// **When** transient simulation runs with BDF method
/// **Then** simulation produces finite voltage results
///
/// **Characterization**
/// - Despite the name only the default BDF run is checked, and only for finiteness.
///
/// Tags: [regression,models,fragile]
#[test]
fn test_gear_bdf_order_matters() {
    // Given: RC circuit with DC voltage source
    let netlist = r#"
V1 0 1 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 0.000001 0.01
"#;

    // When: transient simulation runs with BDF method
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: simulation produces finite voltage results
    let v2 = get_tran_final_voltage(&results, "2").expect("node 2 should exist");
    assert!(v2.is_finite(), "BDF result should be finite");
}

// ============================================================================
// HIGH: AC Analysis Issues
// ============================================================================

/// [Regression] AC linearization does not leak into later analyses
///
/// **Given** a deck with a diode and both an AC and an OP command
/// **When** both analyses run in sequence
/// **Then** the OP result equals a fresh OP-only run, i.e. the AC
/// linearization was restored
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `run_ac`
///   (kills mutants that keep the linearized elements after AC)
///
/// **Characterization**
/// - OP after an AC run must equal a fresh OP run within 1e-9.
///
/// Tags: [regression,simulation,numerical]
#[test]
fn test_ac_linearization_does_not_leak() {
    // Given: a diode circuit running AC and then OP
    let netlist = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.ac 1 100 10 dec
.op
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");

    // When: AC and OP run in sequence
    let results = simulator.run().expect("simulate");

    // Then: the OP matches a fresh OP-only run
    let netlist_op = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;
    let sim_op = create_simulation_from_spice(netlist_op).expect("parse op");
    let sim_op = PreparedSimulation::try_from(sim_op).expect("prepare op");
    let mut simulator_op: Simulator<FaerSolver> = Simulator::try_from(sim_op).expect("conversion");
    let results_op = simulator_op.run().expect("simulate op");

    let after_ac = get_op_voltage(&results, "out").expect("out node after ac");
    let fresh = get_op_voltage(&results_op, "out").expect("out node fresh op");
    assert!(
        (after_ac - fresh).abs() < 1e-9,
        "AC linearization leaked into the OP: {after_ac} vs {fresh}"
    );
}

/// [Regression] Inductor AC admittance sign verification
///
/// **Given** a series R-L divider circuit with AC source
/// **When** AC analysis is performed at 100 Hz
/// **Then** phase and magnitude match inductive behavior (~+57.86°)
///
/// **Characterization**
/// - Inductor AC divider phase and magnitude match the analytic values.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_inductor_ac_admittance_sign() {
    // Given: series R-L divider with AC source (V2/V1 = j*w*L / (R + j*w*L))
    let netlist = r#"
V1 0 1 0 AC 1.0
R1 1 2 1
L1 2 0 0.001
.ac 100 100 1
"#;

    // When: AC analysis is performed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: phase and magnitude match inductive behavior
    results.results.iter().for_each(|result| {
        if let Sim::Ac(points) = result {
            let (_, vars) = points.first().expect("AC point");
            let vars = results.variables.resolve(vars);
            let v1 = vars
                .iter()
                .find(|(v, _)| &v.name()[..] == "1")
                .map(|(_, v)| *v)
                .expect("node 1");
            let v2 = vars
                .iter()
                .find(|(v, _)| &v.name()[..] == "2")
                .map(|(_, v)| *v)
                .expect("node 2");
            let ratio = v2 / v1;
            let phase = ratio.im.atan2(ratio.re).to_degrees();
            let mag = ratio.re.hypot(ratio.im);
            let expected_phase = 57.858_f64;
            let expected_mag = 0.531_736_f64;
            assert!(
                (phase - expected_phase).abs() < 1.0,
                "expected inductive phase ~{expected_phase} deg, got {phase} deg"
            );
            assert!(
                (mag - expected_mag).abs() < 1e-3,
                "expected |V2/V1| ~{expected_mag}, got {mag}"
            );
        }
    });
}

/// [Regression] AC analysis with nonlinear device (diode)
///
/// **Given** a circuit with a diode and AC source
/// **When** AC analysis is requested
/// **Then** AC results should be present (requires small-signal linearization)
///
/// **Characterization**
/// - Diode AC produces results with all-finite complex values; magnitudes unchecked.
///
/// Tags: [regression,models]
#[test]
fn test_ac_with_nonlinear_device() {
    // Given: circuit with diode and AC source
    let netlist = r#"
V1 0 in 0.7 AC 1.0
D1 in 0
.ac 1000 10000 10
"#;

    // When: AC analysis is executed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: AC results should be present (requires small-signal linearization)
    // Verify AC results are present
    let has_ac = results.results.iter().any(|r| matches!(r, Sim::Ac(_)));
    assert!(has_ac, "AC analysis with diode should produce results");

    // Verify results contain frequency points and all values are finite
    results.results.iter().for_each(|result| {
        if let Sim::Ac(points) = result {
            assert!(
                !points.is_empty(),
                "AC sweep should produce frequency points"
            );

            // Verify all values are finite (not NaN or infinite)
            verify_ac_values_finite(&results.variables, points);
        }
    });
}

// ============================================================================
// MEDIUM: VSource Polarity
// ============================================================================

/// [Regression] VSource polarity follows SPICE convention
///
/// **Given** a voltage source V1 connected between node "in" and ground
/// **When** operating point analysis is performed
/// **Then** V(in) equals +5V per SPICE V(N+)-V(N-)=value convention
///
/// **Characterization**
/// - SPICE polarity: V(in) = +5 V for V1 in 0 5.
///
/// Tags: [regression,models,numerical]
#[test]
fn test_vsource_polarity() {
    // Given: voltage source V1 between node "in" and ground
    let netlist = r#"
V1 in 0 5.0
.op
"#;

    // When: operating point analysis is performed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: V(in) = +5V per SPICE convention
    let v_in = get_op_voltage(&results, "in").expect("node in should exist");
    assert!(
        (v_in - 5.0).abs() < 0.1,
        "V(in) should be +5V (SPICE convention), got {v_in}"
    );
}

// ============================================================================
// MEDIUM: Ground Handling
// ============================================================================

/// [Regression] Ground node "0" handling with controlled sources
///
/// **Given** a circuit with a VCVS referencing ground node "0"
/// **When** simulation is prepared
/// **Then** ground node "0" is not included as a variable
///
/// **Characterization**
/// - Ground node must not become a variable in the prepared simulation.
///
/// Tags: [regression,frontend]
#[test]
fn test_controlled_source_ground_handling() {
    // Given: circuit with VCVS referencing ground node "0"
    let netlist = r#"
V1 0 in 5.0
E1 out 0 in 0 2.0
R1 out 0 1000
.op
"#;

    // When: simulation is prepared
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim)
        .expect("prepare")
        .into_inner();

    // Then: ground node "0" is not a variable
    sim.variables.iter().for_each(|var| {
        assert_ne!(
            &var.name()[..],
            "0",
            "Node \"0\" should be ground, not a variable"
        );
    });
}

// ============================================================================
// MEDIUM: SPICE Parser SI Suffixes
// ============================================================================

/// [Regression] SPICE parser SI suffix support (k, u, n, meg, m)
///
/// **Given** element definitions with various SI suffixes
/// **When** netlist is parsed
/// **Then** values are correctly interpreted with proper scaling
///
/// **Characterization**
/// - SI suffix table (k, u, n, meg, m) for R, C and L checked exactly.
///
/// Tags: [regression,frontend,numerical]
#[test]
fn test_spice_si_suffixes() {
    // Given: element definitions with various SI suffixes
    let test_cases = [
        ("R1 1 0 1k", 1_000.0),
        ("R1 1 0 1u", 1e-6),
        ("R1 1 0 1n", 1e-9),
        ("R1 1 0 1meg", 1_000_000.0),
        ("C1 1 0 1u", 1e-6),
        ("L1 1 0 1m", 1e-3),
    ];

    // When: netlist is parsed
    test_cases.iter().for_each(|&(element_line, expected)| {
        let netlist = format!("{element_line}\n.op\n");
        let sim = create_simulation_from_spice(&netlist)
            .unwrap_or_else(|e| panic!("Should parse SI suffix in: {element_line} (error: {e:?})"));

        // Then: values are correctly interpreted
        let value = match &sim.elements[0] {
            Element::Resistor(r) => r.value(),
            Element::Capacitor(c) => c.value,
            Element::Inductor(l) => l.value,
            other => panic!("unexpected element for {element_line}: {other:?}"),
        };
        assert!(
            (value - expected).abs() < 1e-18_f64.max(expected.abs() * 1e-12_f64),
            "wrong value for {element_line}: got {value}, expected {expected}"
        );
    });
}

// ============================================================================
// LOW: Triples/Pairs Padding
// ============================================================================

/// [Regression] Triples data padding verification
///
/// **Given** a Triples structure with 2 entries and capacity 4
/// **When** data() is called
/// **Then** full padded array is returned including zero-filled entries
///
/// **Characterization**
/// - Triples data() returns the full padded array with zero fill.
///
/// Tags: [regression,models]
#[test]
fn test_triples_data_padding() {
    // Given: Triples structure with 2 entries and capacity 4
    use crate::models::triples::Triples;

    let triples: Triples<f64, 4> = Triples::new(&[(0, 1, 1.0), (1, 0, -1.0)]);

    // When: data() is called
    let data = triples.data();

    // Then: full padded array is returned with zero-filled entries
    assert_eq!(data.len(), 4, "data() returns full capacity");
    assert_eq!(data[0], (0, 1, 1.0));
    assert_eq!(data[1], (1, 0, -1.0));
    assert_eq!(data[2], (0, 0, 0.0), "padding entry");
    assert_eq!(data[3], (0, 0, 0.0), "padding entry");
}

// ============================================================================
// LOW: Solver Error Reporting
// ============================================================================

/// [Regression] FaerSolver singular matrix error reporting
///
/// **Given** a singular circuit (two ideal voltage sources in parallel)
/// **When** simulation is attempted
/// **Then** solver returns an error for the singular matrix
///
/// Note: floating nodes alone are not singular - GMIN/RSHUNT keep the
/// matrix invertible - so the test uses contradicting ideal sources.
///
/// **Characterization**
/// - Contradicting ideal sources must surface a solver error.
///
/// Tags: [regression,solver,numerical]
#[test]
fn test_faer_solver_singular_matrix() {
    // Given: two ideal voltage sources in parallel with different values
    let netlist = r#"
V1 1 0 5.0
V2 1 0 10.0
R1 1 0 1000
.op
"#;

    // When: simulation is attempted
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let result = simulator.run();

    // Then: solver should return an error
    assert!(result.is_err(), "Should error on singular matrix");
}

// ============================================================================
// LOW: DC Sweep Second Source
// ============================================================================

/// [Regression] DC sweep with two voltage sources
///
/// **Given** a circuit with two voltage sources and a nested DC sweep command
/// **When** DC sweep simulation is executed
/// **Then** both sources are swept, outer-major, and every step reflects the
/// applied source values
///
/// **Mutation coverage**
/// - `src/sim/dc.rs` - `sweep_values`
///   (kills `-`→`+`: the sweep starts at a non-zero value)
///
/// **Characterization**
/// - Nested DC sweep: exact outer-major 3x3 grid with applied voltages per step.
///
/// Tags: [regression,solver,numerical]
#[test]
fn test_dc_sweep_two_sources() {
    // Given: circuit with two voltage sources and nested DC sweep command
    let netlist = r#"
V1 1 0 0
V2 2 0 0
R1 1 2 1000
.dc V1 1 3 1 V2 0 2 1
"#;

    // When: DC sweep simulation is executed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: both parameters are recorded
    let dc = results.dc().expect("DC result should be present");
    assert_eq!(&dc.parameter[..], "V1");
    assert_eq!(dc.values, vec![1.0, 2.0, 3.0]);
    assert_eq!(dc.second_parameter.as_deref(), Some("V2"));
    assert_eq!(
        dc.second_values.as_deref(),
        Some([0.0, 1.0, 2.0].as_slice())
    );
    assert_eq!(dc.steps.len(), 9, "three outer x three inner points");

    // Then: the grid is outer-major and each step has the applied voltages
    let expected = [
        (1.0, 0.0),
        (1.0, 1.0),
        (1.0, 2.0),
        (2.0, 0.0),
        (2.0, 1.0),
        (2.0, 2.0),
        (3.0, 0.0),
        (3.0, 1.0),
        (3.0, 2.0),
    ];
    dc.steps.iter().zip(expected).for_each(|(step, (v1, v2))| {
        let step = results.variables.resolve(step);
        let node_value = |name: &str| {
            step.iter()
                .find(|(var, _)| var.name().as_ref() == name)
                .map(|(_, value)| *value)
                .unwrap_or_else(|| panic!("node {name} missing in step"))
        };
        assert!((node_value("1") - v1).abs() < 1e-9, "V(1) should be {v1}");
        assert!((node_value("2") - v2).abs() < 1e-9, "V(2) should be {v2}");
    });
}

/// [Regression] DC sweep step size is divided, not multiplied
///
/// **Given** a sweep from 0V to 1V in 0.25V steps
/// **When** the DC sweep runs
/// **Then** there are 5 sweep values (a `*` instead of `/` would yield 1)
///
/// **Mutation coverage**
/// - `src/sim/dc.rs` - `sweep_values`
///   (kills `/`→`*`: a fractional step only gives the expected point count
///   when the span is divided by the step)
///
/// **Characterization**
/// - Fractional step 0.25 gives five sweep points; a multiply would give fewer.
///
/// Tags: [regression,solver,numerical]
#[test]
fn test_dc_sweep_fractional_step() {
    // Given: a resistor driven by a swept voltage source with a fractional step
    let netlist = r#"
V1 1 0 0
R1 1 0 1000
.dc V1 0 1 0.25
"#;

    // When: DC sweep simulation is executed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: five evenly spaced sweep points
    let dc = results.dc().expect("DC result should be present");
    assert_eq!(dc.values, vec![0.0, 0.25, 0.5, 0.75, 1.0]);
    assert_eq!(dc.steps.len(), 5);
}

/// [Regression] DC sweep metadata reaches the output pipeline
///
/// **Given** a DC sweep circuit (`.dc V1 0 2 1`)
/// **When** the simulation results are transformed via prepare_output()
/// **Then** the output carries the sweep parameter and sweep values
///
/// **Characterization**
/// - DC sweep metadata (parameter and values) reaches the backend output.
///
/// Tags: [regression,backend]
#[test]
fn test_dc_output_has_sweep_metadata() {
    use crate::backends::pipeline::Metadata;
    use crate::backends::prepare_output;

    // Given: a resistor driven by a swept voltage source
    let netlist = r#"
V1 0 1 0
R1 1 0 1000
.dc V1 0 2 1
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // When: results are transformed for the backends
    let output = prepare_output(&results).expect("prepare_output");

    // Then: DC metadata contains the swept parameter and its values
    assert_eq!(output.len(), 1, "one output per simulation command");
    assert_eq!(output[0].data.len(), 3, "three sweep points");
    match &output[0].metadata {
        Some(Metadata::Dc {
            parameter, values, ..
        }) => {
            assert_eq!(parameter, "V1");
            assert_eq!(values, &vec![0.0, 1.0, 2.0]);
        }
        other => panic!("expected DC metadata, got {other:?}"),
    }
}

/// [Regression] CSV column order is locked byte-identical
///
/// **Given** a tran deck with a voltage source, resistor, capacitor and
/// inductor (nodes 1-3)
/// **When** the results are transformed via `prepare_output()`
/// **Then** the output columns are the stable deck-encounter sequence: the
/// source branch current first, then the node voltages in variable-table order
///
/// **Characterization**
/// - Phase 2 acceptance: "CSV column order byte-identical (locked by test)".
///   The columns trace to the variable table (deck encounter order), which the
///   migration must preserve; a store path that reordered variables would
///   change this sequence and fail here. Locks the exact `(name)` order.
///
/// Tags: [regression,backend,acceptance]
#[test]
fn test_csv_column_order_locked() {
    use crate::backends::prepare_output;
    let netlist = "V1 1 0 5\nR1 1 2 1k\nC1 2 0 1u\nL1 2 3 1m\nR2 3 0 1k\n.tran 0.1m 2m\n";
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");
    let output = prepare_output(&results).expect("prepare_output");
    assert_eq!(output.len(), 1, "one output per simulation command");
    let columns: Vec<&str> = output[0]
        .variables
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    assert_eq!(
        columns,
        vec!["A(V1#branch)", "V(1)", "V(2)", "V(3)"],
        "CSV column order must stay byte-identical (deck encounter order)"
    );
}

// ============================================================================
// Integration Tests: Working Library Path
// ============================================================================

/// [Regression] Frontend to simulation execution path
///
/// **Given** a simple resistive circuit with OP analysis
/// **When** simulation is parsed, prepared, and executed
/// **Then** operating point results contain variables
///
/// **Characterization**
/// - Frontend-to-OP path yields non-empty results with non-empty variables.
///
/// Tags: [regression,frontend]
#[test]
fn test_frontend_simulation_path() {
    // Given: simple resistive circuit with OP analysis
    let netlist = r#"
V1 0 1 5.0
R1 1 0 1000.0
.op
"#;

    // When: simulation is parsed, prepared, and executed
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: operating point results contain variables
    assert!(!results.results.is_empty(), "Should have results");
    results.results.iter().for_each(|result| {
        if let Sim::Op(vars) = result {
            assert!(!vars.is_empty(), "OP should have variables");
        }
    });
}

/// [Regression] YAML frontend simulation execution
///
/// **Given** a YAML circuit definition file
/// **When** YAML is parsed and simulation is executed
/// **Then** simulation produces results
///
/// **Characterization**
/// - YAML fixture parses, prepares and runs; only non-empty results are checked.
///
/// Tags: [regression,frontend,fragile]
#[test]
fn test_yaml_frontend() {
    // Given: YAML circuit definition file
    use crate::frontends::Frontend;
    use crate::frontends::serde::{SerdeFormat, SerdeFrontend};

    let frontend = SerdeFrontend::try_new_from_path(
        "src/tests/e2e/netlists/yaml/simple.yaml".to_string(),
        SerdeFormat::Yaml,
    )
    .expect("parse YAML");

    // When: YAML is parsed and simulation is executed
    let sim = frontend.simulation().expect("get simulation");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");
    let results = simulator.run().expect("simulate");

    // Then: simulation produces results
    assert!(!results.results.is_empty());
}

// ============================================================================
// Helper Functions
// ============================================================================

fn get_op_voltage(results: &SimulationResults, node_name: &str) -> Option<f64> {
    results.results.iter().find_map(|result| {
        if let Sim::Op(vars) = result {
            results
                .variables
                .resolve(vars)
                .iter()
                .find(|(v, _)| &v.name()[..] == node_name)
                .map(|(_, v)| *v)
        } else {
            None
        }
    })
}

fn get_tran_final_voltage(results: &SimulationResults, node_name: &str) -> Option<f64> {
    results.results.iter().find_map(|result| {
        if let Sim::Tran(points) = result {
            let (_, vars) = points.last()?;
            results
                .variables
                .resolve(vars)
                .iter()
                .find(|(v, _)| &v.name()[..] == node_name)
                .map(|(_, v)| *v)
        } else {
            None
        }
    })
}

/// Verify all AC analysis values are finite (not NaN or infinite).
fn verify_ac_values_finite(
    variables: &VariableTable,
    points: &[(f64, Vec<(usize, ComplexNumeric)>)],
) {
    points
        .iter()
        .flat_map(|(_, vars)| variables.resolve(vars))
        .for_each(|(_, value)| {
            let is_finite = value.re.is_finite() && value.im.is_finite();
            assert!(is_finite, "AC values should be finite");
        });
}

// ============================================================================
// KNOWN BUG: BJT Newton limit cycle
// ============================================================================

/// [Regression] BJT operating point converges
///
/// **Given** a diode-connected NPN transistor biased through a base resistor
/// **When** the operating point is simulated
/// **Then** the simulation converges to V(base) ~ 0.48 V
///
/// **Known bug:** Newton enters a stable 2-cycle around V = 0.456-0.460 V and
/// exhausts the iteration budget. The Jacobian was corrected (beta-scaled
/// transport conductances), but a derivative inconsistency remains.
/// Next step: compare every Jacobian stamp against a central-difference
/// derivative of the stamped currents
/// (see `docs/notes/archive/refactor-opportunities-plan.md`).
///
/// **Characterization**
/// - Ignored due to a known Newton limit cycle; when enabled it pins V(2) ~ 0.48 V.
///
/// Tags: [regression,models,needs-oracle]
#[test]
#[ignore = "BJT Newton limit cycle: derivative inconsistency not yet isolated"]
fn test_bjt_operating_point_converges() {
    // Given: diode-connected NPN biased through a base resistor
    let netlist = r#"
Vbb 1 0 0.7
Rb 1 2 10000
Q1 2 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15)
.op
"#;
    let simulation = create_simulation_from_spice(netlist).expect("parse");
    let prepared = PreparedSimulation::try_from(simulation).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(prepared).expect("conversion");

    // When: the operating point is simulated
    let results = simulator
        .run()
        .expect("BJT operating point should converge");

    // Then: the base voltage sits near the exponential knee
    let v_base = results
        .op()
        .and_then(|op| {
            results
                .variables
                .resolve(op)
                .iter()
                .find(|(var, _)| var.name().as_ref() == "2")
                .map(|(_, value)| *value)
        })
        .expect("V(2) should be present");
    assert!(
        (v_base - 0.48).abs() < 0.05,
        "V(2) = {v_base}, expected ~0.48 V"
    );
}
