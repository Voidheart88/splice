/// Tests for VSourcePulseBundle
use super::*;

/// [VSourcePulseBundle] Create a pulse voltage source and verify its name
///
/// **Given** a pulse source with standard pulse parameters
/// **When** the source bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; waveform fields are not asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vsource_pulse_creation() {
    // Given: a pulse source with standard pulse parameters
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(1.0)
        .delay_time(1.0)
        .rise_time(1e-9)
        .fall_time(1e-9)
        .pulse_width(1e-6)
        .period(1e-5)
        .build();

    // Then: the name is correctly set
    assert_eq!(vsource.name(), "V1".into());
}

/// [VSourcePulseBundle] Verify branch index for a pulse voltage source
///
/// **Given** a pulse source with branch at index 5
/// **When** branch_idx is queried
/// **Then** it returns 5
///
/// **Characterization**
/// - Branch index is read back from the branch variable.
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_branch_idx() {
    // Given: a pulse source with branch at index 5
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 5);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(1.0)
        .delay_time(1.0)
        .rise_time(1e-9)
        .fall_time(1e-9)
        .pulse_width(1e-6)
        .period(1e-5)
        .build();

    // When: branch_idx is queried
    // Then: it returns 5
    assert_eq!(vsource.branch_idx(), 5);
}

/// [VSourcePulseBundle] Verify voltage before delay time
///
/// **Given** a pulse source with initial=1V, delay=10s
/// **When** voltage is evaluated at t<10s
/// **Then** voltage equals initial value (1.0V)
///
/// **Characterization**
/// - Before the delay the initial value is returned at several times.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_before_delay() {
    // Given: a pulse source with initial=1V, delay=10s
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(1.0)
        .pulsed_value(5.0)
        .delay_time(10.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: voltage is evaluated at t<10s
    // Then: voltage equals initial value (1.0V)
    assert_eq!(vsource.voltage_at_time(0.0), 1.0);
    assert_eq!(vsource.voltage_at_time(5.0), 1.0);
    assert_eq!(vsource.voltage_at_time(9.999), 1.0);
}

/// [VSourcePulseBundle] Verify voltage during rise time
///
/// **Given** a pulse source with rise_time=1s, delay=1s, initial=0V, pulsed=10V
/// **When** voltage is evaluated during rise (t=1.5s) and at end of rise (t=2s)
/// **Then** voltage is 5.0V at mid-rise and 10.0V at end of rise
///
/// **Characterization**
/// - Linear interpolation on the rising edge: mid-rise and end-rise values.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_pulse_during_rise() {
    // Given: a pulse source with rise_time=1s, delay=1s, initial=0V, pulsed=10V
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: voltage is evaluated during rise (t=1.5s) and at end of rise (t=2s)
    // Then: voltage is 5.0V at mid-rise and 10.0V at end of rise
    assert_eq!(vsource.voltage_at_time(1.5), 5.0);

    // At end of rise
    assert_eq!(vsource.voltage_at_time(2.0), 10.0);
}

/// [VSourcePulseBundle] Verify voltage during pulse (flat top)
///
/// **Given** a pulse source with pulse_width=2s, rise ends at t=2s
/// **When** voltage is evaluated during pulse (t=2s to t=4s)
/// **Then** voltage equals pulsed value (10.0V)
///
/// **Characterization**
/// - Flat top returns the pulsed value across the width.
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_during_pulse() {
    // Given: a pulse source with pulse_width=2s, rise ends at t=2s
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: voltage is evaluated during pulse (t=2s to t=4s)
    // Then: voltage equals pulsed value (10.0V)
    assert_eq!(vsource.voltage_at_time(2.0), 10.0);
    assert_eq!(vsource.voltage_at_time(3.0), 10.0);
    assert_eq!(vsource.voltage_at_time(3.999), 10.0);
}

/// [VSourcePulseBundle] Verify voltage during fall time
///
/// **Given** a pulse source with fall_time=1s, fall starts at t=4s
/// **When** voltage is evaluated during fall (t=4.5s) and at end (t=5s)
/// **Then** voltage is 5.0V at mid-fall and 0.0V at end of fall
///
/// **Characterization**
/// - Linear interpolation on the falling edge and the end value.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_pulse_during_fall() {
    // Given: a pulse source with fall_time=1s, fall starts at t=4s
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: voltage is evaluated during fall (t=4.5s) and at end (t=5s)
    // Then: voltage is 5.0V at mid-fall and 0.0V at end of fall
    // During fall (at delay + rise + pulse + 0.5 * fall)
    // Fall starts at t=4, ends at t=5
    assert_eq!(vsource.voltage_at_time(4.5), 5.0);

    // At end of fall
    assert_eq!(vsource.voltage_at_time(5.0), 0.0);
}

/// [VSourcePulseBundle] Verify voltage after pulse completes
///
/// **Given** a pulse source with initial=1V, pulse ends at t=5s
/// **When** voltage is evaluated after pulse (t=10s, t=15s)
/// **Then** voltage returns to initial value (1.0V)
///
/// **Characterization**
/// - After the pulse it returns the initial value.
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_after_pulse() {
    // Given: a pulse source with initial=1V, pulse ends at t=5s
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(1.0)
        .pulsed_value(5.0)
        .delay_time(1.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: voltage is evaluated after pulse (t=10s, t=15s)
    // Then: voltage returns to initial value (1.0V)
    assert_eq!(vsource.voltage_at_time(10.0), 1.0);
    assert_eq!(vsource.voltage_at_time(15.0), 1.0);
}

/// [VSourcePulseBundle] Verify periodic pulse behavior
///
/// **Given** a pulse source with period=10s
/// **When** voltage is evaluated at multiple periods
/// **Then** pulse repeats every period (10V during pulse, 0V between)
///
/// **Characterization**
/// - Periodicity: pulses repeat at t+period while gaps stay low.
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_periodic() {
    // Given: a pulse source with period=10s
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(10.0)
        .build();

    // When: voltage is evaluated at multiple periods
    // Then: pulse repeats every period (10V during pulse, 0V between)
    // First pulse at t=1-5
    assert_eq!(vsource.voltage_at_time(3.0), 10.0);

    // Between pulses (period is 10, so next pulse starts at t=11)
    assert_eq!(vsource.voltage_at_time(7.0), 0.0);

    // Second pulse (t=11-15)
    assert_eq!(vsource.voltage_at_time(13.0), 10.0);

    // Third pulse (t=21-25)
    assert_eq!(vsource.voltage_at_time(23.0), 10.0);
}

/// [VSourcePulseBundle] Verify pulse with zero rise/fall times (square wave)
///
/// **Given** a pulse source with rise_time=0, fall_time=0 (instant transitions)
/// **When** voltage is evaluated before, during, and after pulse
/// **Then** voltage transitions instantly at boundaries
///
/// **Characterization**
/// - Zero rise/fall: instant transitions at the boundaries.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_zero_rise_fall() {
    // Given: a pulse source with rise_time=0, fall_time=0 (instant transitions)
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(0.0)
        .fall_time(0.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: voltage is evaluated before, during, and after pulse
    // Then: voltage transitions instantly at boundaries
    // Before delay
    assert_eq!(vsource.voltage_at_time(0.5), 0.0);

    // During pulse (instant rise at t=1)
    assert_eq!(vsource.voltage_at_time(1.0), 10.0);
    assert_eq!(vsource.voltage_at_time(2.0), 10.0);

    // After pulse (instant fall at t=3)
    assert_eq!(vsource.voltage_at_time(3.0), 0.0);
}

/// [VSourcePulseBundle] Verify AC value for small-signal analysis
///
/// **Given** a pulse source with ac_value=5.0
/// **When** ac_value is queried
/// **Then** it returns Some(5.0)
///
/// **Characterization**
/// - AC amplitude round-trips as Some(5).
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_ac_value() {
    // Given: a pulse source with ac_value=5.0
    let branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let vsource = VSourcePulseBundle::builder("V1".into(), branch)
        .initial_value(0.0)
        .pulsed_value(1.0)
        .delay_time(1.0)
        .rise_time(1e-9)
        .fall_time(1e-9)
        .pulse_width(1e-6)
        .period(1e-5)
        .ac_value(Some(5.0))
        .build();

    // When: ac_value is queried
    // Then: it returns Some(5.0)
    assert_eq!(vsource.ac_value(), Some(5.0));
}

/// Build a pulse source with the given nodes, branch index 3 and AC value
fn pulse_with_nodes_and_ac(
    node0: Option<Variable>,
    node1: Option<Variable>,
    ac: Option<Numeric>,
) -> VSourcePulseBundle {
    VSourcePulseBundle::builder(
        "V1".into(),
        Variable::new("V1#branch".into(), Unit::Ampere, 3),
    )
    .nodes(node0, node1)
    .initial_value(2.0)
    .pulsed_value(5.0)
    .ac_value(ac)
    .build()
}

/// Build a pulse source with the given nodes and no AC value
fn pulse_with_nodes(node0: Option<Variable>, node1: Option<Variable>) -> VSourcePulseBundle {
    pulse_with_nodes_and_ac(node0, node1, None)
}

/// [VSourcePulseBundle] Triples for every node configuration
///
/// **Given** pulse sources between two nodes, to ground via one node, or floating
/// **When** triples() is called
/// **Then** the MNA branch-node incidence entries match the connection
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::triples`
///   (kills match-arm deletions and sign substitutions)
///
/// **Characterization**
/// - Exact MNA incidence entries for two-node, grounded and floating configurations.
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_triples_all_connections() {
    // Given: node variables
    use crate::models::Variable;
    let n0 = Variable::new("1".into(), Unit::Volt, 0);
    let n1 = Variable::new("2".into(), Unit::Volt, 1);

    // When/Then: two nodes -> full incidence matrix entries
    assert_eq!(
        pulse_with_nodes(Some(n0.clone()), Some(n1.clone())).triples(),
        Triples::new(&[(3, 0, 1.0), (0, 3, 1.0), (3, 1, -1.0), (1, 3, -1.0)])
    );
    // When/Then: node0 only
    assert_eq!(
        pulse_with_nodes(Some(n0), None).triples(),
        Triples::new(&[(3, 0, 1.0), (0, 3, 1.0)])
    );
    // When/Then: node1 only
    assert_eq!(
        pulse_with_nodes(None, Some(n1)).triples(),
        Triples::new(&[(3, 1, 1.0), (1, 3, 1.0)])
    );
    // When/Then: floating source stamps nothing
    assert_eq!(pulse_with_nodes(None, None).triples(), Triples::new(&[]));
}

/// [VSourcePulseBundle] Triple indices for every node configuration
///
/// **Given** pulse sources between two nodes, to ground via one node, or floating
/// **When** stamp_indices() is called
/// **Then** the indices cover exactly the positions stamped by triples()
///       (off-diagonal branch/node incidence pairs), or None when floating
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::stamp_indices`
///   (kills match-arm deletions)
///
/// **Characterization**
/// - Stamp indices match the triples positions; floating yields None.
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_stamp_indices_all_connections() {
    // Given: node variables
    let n0 = Variable::new("1".into(), Unit::Volt, 0);
    let n1 = Variable::new("2".into(), Unit::Volt, 1);

    // When/Then: each connection shape mirrors triples() positions
    assert_eq!(
        pulse_with_nodes(Some(n0.clone()), Some(n1.clone())).stamp_indices(),
        Some(StampIndices::new(&[(3, 0), (0, 3), (3, 1), (1, 3)]))
    );
    assert_eq!(
        pulse_with_nodes(Some(n0), None).stamp_indices(),
        Some(StampIndices::new(&[(3, 0), (0, 3)]))
    );
    assert_eq!(
        pulse_with_nodes(None, Some(n1)).stamp_indices(),
        Some(StampIndices::new(&[(3, 1), (1, 3)]))
    );
    assert_eq!(pulse_with_nodes(None, None).stamp_indices(), None);
}

/// [VSourcePulseBundle] AC triples and pairs
///
/// **Given** pulse sources with and without an AC value
/// **When** ac_triples() and ac_pairs() are called
/// **Then** the complex incidence entries and AC pair are correct
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::ac_triples`
///   (kills match-arm deletions and sign substitutions)
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::ac_pairs`
///   (kills empty-pair and value substitutions)
///
/// **Characterization**
/// - Exact complex incidence entries and the AC branch pair, empty without AC.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_pulse_ac_stamps() {
    // Given: a two-node source with AC value 2.5 and one without
    let n0 = Variable::new("1".into(), Unit::Volt, 0);
    let n1 = Variable::new("2".into(), Unit::Volt, 1);
    let with_ac = pulse_with_nodes_and_ac(Some(n0.clone()), Some(n1.clone()), Some(2.5));
    let without_ac = pulse_with_nodes_and_ac(Some(n0), Some(n1), None);

    // When/Then: AC triples are the complex incidence entries
    let one = ComplexNumeric { re: 1.0, im: 0.0 };
    let minus_one = ComplexNumeric { re: -1.0, im: 0.0 };
    assert_eq!(
        with_ac.ac_triples(),
        Triples::new(&[
            (3, 0, one),
            (0, 3, one),
            (3, 1, minus_one),
            (1, 3, minus_one)
        ])
    );
    assert_eq!(pulse_with_nodes(None, None).ac_triples(), Triples::new(&[]));

    // When/Then: AC pairs contain the branch entry only when an AC value exists
    assert_eq!(
        with_ac.ac_pairs(),
        Pairs::new(&[(3, ComplexNumeric { re: 2.5, im: 0.0 })])
    );
    assert_eq!(without_ac.ac_pairs(), Pairs::new(&[]));
}

/// [VSourcePulseBundle] Node index accessors
///
/// **Given** a pulse source connected between nodes 0 and 1
/// **When** node0_idx() and node1_idx() are called
/// **Then** they return the configured indices
///
/// **Characterization**
/// - Node index accessors for connected and floating sources.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_node_indices() {
    // Given: a two-node source
    let source = pulse_with_nodes(
        Some(Variable::new("1".into(), Unit::Volt, 0)),
        Some(Variable::new("2".into(), Unit::Volt, 1)),
    );

    // When/Then: both indices are exposed
    assert_eq!(source.node0_idx(), Some(0));
    assert_eq!(source.node1_idx(), Some(1));
    assert_eq!(pulse_with_nodes(None, None).node0_idx(), None);
    assert_eq!(pulse_with_nodes(None, None).node1_idx(), None);
}

/// Build a pulse source with fully explicit waveform parameters
fn pulse_params(
    initial: Numeric,
    pulsed: Numeric,
    delay: Numeric,
    rise: Numeric,
    width: Numeric,
    fall: Numeric,
    period: Numeric,
) -> VSourcePulseBundle {
    VSourcePulseBundle::builder(
        "V1".into(),
        Variable::new("V1#branch".into(), Unit::Ampere, 3),
    )
    .initial_value(initial)
    .pulsed_value(pulsed)
    .delay_time(delay)
    .rise_time(rise)
    .pulse_width(width)
    .fall_time(fall)
    .period(period)
    .build()
}

/// [VSourcePulseBundle] Delay boundary and effective-time arithmetic
///
/// **Given** a single pulse with delay 10, rise 4, initial 2 and pulsed 6
/// **When** voltage is evaluated before the delay and exactly at the delay
/// **Then** it is the initial value in both cases
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `<`→`==`, `<`→`>` at the delay check and `-`→`+`, `-`→`/` for `time - delay`)
///
/// **Characterization**
/// - Delay boundary: starts at the initial value; with zero rise it lands in the pulse.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_delay_boundaries() {
    // Given: delay 10, rise 4
    let pulse = pulse_params(2.0, 6.0, 10.0, 4.0, 1.0, 1.0, 0.0);

    // When/Then: before the delay -> initial value
    assert_eq!(pulse.voltage_at_time(0.0), 2.0);
    // When/Then: exactly at the delay -> rise starts at the initial value
    assert_eq!(pulse.voltage_at_time(10.0), 2.0);

    // Given: rise 0 and a pulse width, so the delay boundary lands in the pulse
    let pulse = pulse_params(2.0, 6.0, 10.0, 0.0, 5.0, 0.0, 0.0);

    // When/Then: exactly at the delay -> pulsed value (kills `<`→`<=`)
    assert_eq!(pulse.voltage_at_time(10.0), 6.0);
}

/// [VSourcePulseBundle] Rising-edge interpolation
///
/// **Given** a pulse without delay (rise 4, initial 2, pulsed 6)
/// **When** voltage is evaluated at effective time 3
/// **Then** the linearly interpolated value 5 is returned
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `/`→`%`, `/`→`*` for the slope and `-`→`+` for `pulsed - initial`)
///
/// **Characterization**
/// - Rising-edge slope interpolation gives 5.0.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_pulse_rising_edge_arithmetic() {
    // Given: rise 4, initial 2, pulsed 6
    let pulse = pulse_params(2.0, 6.0, 0.0, 4.0, 10.0, 1.0, 0.0);

    // When/Then: slope 3/4 -> 2 + 4*0.75 = 5
    assert_eq!(pulse.voltage_at_time(3.0), 5.0);
}

/// [VSourcePulseBundle] Zero rise time inside the pulse
///
/// **Given** a pulse with rise 0 and width 5
/// **When** voltage is evaluated inside the pulse
/// **Then** the pulsed value is returned without division by zero
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `>`→`>=` for the rise-time guard)
///
/// **Characterization**
/// - Zero rise inside the pulse returns the pulsed value without division by zero.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_zero_rise_inside_pulse() {
    // Given: rise 0, width 5
    let pulse = pulse_params(2.0, 6.0, 0.0, 0.0, 5.0, 1.0, 0.0);

    // When/Then: inside the pulse -> pulsed value
    assert_eq!(pulse.voltage_at_time(1.0), 6.0);
}

/// [VSourcePulseBundle] All-zero widths at time zero
///
/// **Given** a pulse with rise, width and fall all zero
/// **When** voltage is evaluated at time zero
/// **Then** the initial value is returned (outside every interval)
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `<`→`<=` at the rise and pulse checks and `>`→`>=` at the fall check)
///
/// **Characterization**
/// - All-zero widths at t=0 fall outside every interval: initial value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_all_zero_widths() {
    // Given: zero rise, width and fall
    let pulse = pulse_params(2.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.0);

    // When/Then: at t=0 all intervals are empty -> initial value
    assert_eq!(pulse.voltage_at_time(0.0), 2.0);
}

/// [VSourcePulseBundle] Falling-edge interpolation
///
/// **Given** a pulse with width 3, fall 2, initial 2 and pulsed 6
/// **When** voltage is evaluated halfway through the fall
/// **Then** the linearly interpolated value 4 is returned
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `/`→`%`, `/`→`*` for the fall progress and `-`→`+` for `pulsed - initial`)
///
/// **Characterization**
/// - Falling-edge interpolation gives 4.0.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_pulse_falling_edge_arithmetic() {
    // Given: pulse_end = 3, fall = 2
    let pulse = pulse_params(2.0, 6.0, 0.0, 0.0, 3.0, 2.0, 0.0);

    // When/Then: progress 1/2 -> 6 - 4*0.5 = 4
    assert_eq!(pulse.voltage_at_time(4.0), 4.0);
}

/// [VSourcePulseBundle] Zero period means a single pulse
///
/// **Given** a pulse with period 0, delay 1 and width 2
/// **When** voltage is evaluated inside the pulse
/// **Then** the pulsed value is returned (no modulo by zero)
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `>`→`>=` for the period guard)
///
/// **Characterization**
/// - Zero period avoids modulo by zero and stays a single pulse.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_zero_period_is_single_pulse() {
    // Given: period 0, delay 1, width 2
    let pulse = pulse_params(2.0, 6.0, 1.0, 0.0, 2.0, 0.0, 0.0);

    // When/Then: inside the pulse -> pulsed value
    assert_eq!(pulse.voltage_at_time(2.0), 6.0);
}

/// [VSourcePulseBundle] pairs() contains the branch value
///
/// **Given** a pulse source with branch index 3 and initial value 2
/// **When** pairs(None) is called
/// **Then** one pair (3, 2.0) is returned
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::pairs`
///   (kills replacement with default/empty pairs)
///
/// **Characterization**
/// - Exact branch RHS pair (branch index, initial value).
///
/// Tags: [contract,models]
#[test]
fn test_vsource_pulse_pairs() {
    // Given: branch index 3, initial value 2
    let pulse = pulse_with_nodes(None, None);

    // When/Then: the branch pair carries the initial value
    assert_eq!(pulse.pairs(None), Pairs::new(&[(3, 2.0)]));
}

/// [VSourcePulseBundle] Zero fall time at the pulse end boundary
///
/// **Given** a pulse with width 3 and fall 0
/// **When** voltage is evaluated exactly at the end of the pulse
/// **Then** the initial value is returned (not NaN from a division by zero)
///
/// **Mutation coverage**
/// - `src/models/vsource_pulse/mod.rs` - `VSourcePulseBundle::voltage_at_time`
///   (kills `<`→`<=` at the falling-edge check)
///
/// **Characterization**
/// - Zero fall at the pulse end boundary returns the initial value, not NaN.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vsource_pulse_zero_fall_at_boundary() {
    // Given: pulse_end = fall_end = 3
    let pulse = pulse_params(2.0, 6.0, 0.0, 0.0, 3.0, 0.0, 0.0);

    // When/Then: at the boundary the pulse is over
    assert_eq!(pulse.voltage_at_time(3.0), 2.0);
}

/// [SerdeVSourcePulse] processing creates branch first and carries parameters
///
/// **Given** a SerdeVSourcePulse with distinct waveform values
/// **When** it is processed into an element
/// **Then** the branch variable is index 0, nodes 1-2, and every parameter
/// is stored
///
/// **Characterization**
/// - Coverage test for the serde conversion; pins branch-first ordering and
///   exact waveform parameters.
#[test]
fn test_serde_vsource_pulse_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_source = crate::models::vsource_pulse::serde::SerdeVSourcePulse {
        name: "V1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        initial_value: 1.0,
        pulsed_value: 2.0,
        delay_time: 3.0,
        rise_time: 4.0,
        fall_time: 5.0,
        pulse_width: 6.0,
        period: 7.0,
        ac_value: Some(8.0),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_source.process(&mut variables, &mut var_map);
    match element {
        Element::VSourcePulse(source) => {
            assert_eq!(source.branch_idx(), 0);
            assert_eq!(source.initial_value, 1.0);
            assert_eq!(source.pulsed_value, 2.0);
            assert_eq!(source.delay_time, 3.0);
            assert_eq!(source.rise_time, 4.0);
            assert_eq!(source.fall_time, 5.0);
            assert_eq!(source.pulse_width, 6.0);
            assert_eq!(source.period, 7.0);
        }
        other => panic!("expected vsource pulse, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}
