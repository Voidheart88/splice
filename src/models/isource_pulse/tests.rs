/// Tests for ISourcePulseBundle
use super::*;

/// [ISourcePulseBundle] Create a pulse current source and verify its name mutation coverage
///
/// **Given** a pulse current source with standard pulse parameters
/// **When** the source bundle is created
/// **Then** the name is correctly set
///
/// **Mutation coverage**
/// - `src/models/isource_pulse.rs` — `ISourcePulseBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted; pulse parameters are unchecked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_isource_pulse_creation() {
    // Given: a pulse current source with standard pulse parameters
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(1.0)
        .delay_time(1.0)
        .rise_time(1e-9)
        .fall_time(1e-9)
        .pulse_width(1e-6)
        .period(1e-5)
        .build();

    // Then: the name is correctly set
    assert_eq!(isource.name(), "I1".into());
}

/// [ISourcePulseBundle] Verify pairs (DC current) for a pulse current source mutation coverage
///
/// **Given** a pulse current source with initial=2A and two nodes
/// **When** pairs are generated
/// **Then** node0 gets -2A and node1 gets +2A (initial value)
///
/// **Mutation coverage**
/// - `src/models/isource_pulse.rs` — `ISourcePulseBundle::pairs`
///   (kills literal substitutions; tests pairs generation)
///
/// **Characterization**
/// - Catches wrong DC KCL entries; exact (-2, +2) oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_pulse_pairs() {
    use crate::models::Unit;

    // Given: a pulse current source with initial=2A and two nodes
    let node0 = Variable::new("1".into(), Unit::Ampere, 0);
    let node1 = Variable::new("2".into(), Unit::Ampere, 1);

    let isource = ISourcePulseBundle::builder("I1".into())
        .nodes(Some(node0), Some(node1))
        .initial_value(2.0)
        .pulsed_value(5.0)
        .delay_time(1.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(10.0)
        .build();

    // When: pairs are generated
    let pairs = isource.pairs();

    // Then: node0 gets -2A and node1 gets +2A (initial value)
    assert_eq!(pairs.len(), 2);

    let data = pairs.data();
    assert_eq!(data[0], (0, -2.0)); // node0 gets -initial_value
    assert_eq!(data[1], (1, 2.0)); // node1 gets +initial_value
}

/// [ISourcePulseBundle] Verify current before delay time
///
/// **Given** a pulse current source with initial=1A, delay=10s
/// **When** current is evaluated at t<10s
/// **Then** current equals initial value (1.0A)
///
/// **Characterization**
/// - Catches a wrong pre-delay value; probes three times below delay.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_isource_pulse_before_delay() {
    // Given: a pulse current source with initial=1A, delay=10s
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(1.0)
        .pulsed_value(5.0)
        .delay_time(10.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: current is evaluated at t<10s
    // Then: current equals initial value (1.0A)
    assert_eq!(isource.current_at_time(0.0), 1.0);
    assert_eq!(isource.current_at_time(5.0), 1.0);
    assert_eq!(isource.current_at_time(9.999), 1.0);
}

/// [ISourcePulseBundle] Verify current during rise time
///
/// **Given** a pulse current source with rise_time=1s, delay=1s
/// **When** current is evaluated during rise (t=1.5s) and at end (t=2s)
/// **Then** current is 5.0A at mid-rise and 10.0A at end of rise
///
/// **Characterization**
/// - Catches a wrong rise interpolation; exact mid-rise and end values.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_pulse_during_rise() {
    // Given: a pulse current source with rise_time=1s, delay=1s
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: current is evaluated during rise (t=1.5s) and at end (t=2s)
    // Then: current is 5.0A at mid-rise and 10.0A at end of rise
    // During rise (at delay + 0.5 * rise_time)
    assert_eq!(isource.current_at_time(1.5), 5.0);

    // At end of rise
    assert_eq!(isource.current_at_time(2.0), 10.0);
}

/// [ISourcePulseBundle] Verify current during pulse (flat top)
///
/// **Given** a pulse current source with pulse_width=2s
/// **When** current is evaluated during pulse (t=2s to t=4s)
/// **Then** current equals pulsed value (10.0A)
///
/// **Characterization**
/// - Catches a wrong flat-top value; probes the plateau incl. its end.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_isource_pulse_during_pulse() {
    // Given: a pulse current source with pulse_width=2s
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: current is evaluated during pulse (t=2s to t=4s)
    // Then: current equals pulsed value (10.0A)
    // During pulse (after rise, before fall)
    // Rise ends at t=2, pulse ends at t=4
    assert_eq!(isource.current_at_time(2.0), 10.0);
    assert_eq!(isource.current_at_time(3.0), 10.0);
    assert_eq!(isource.current_at_time(3.999), 10.0);
}

/// [ISourcePulseBundle] Verify current during fall time
///
/// **Given** a pulse current source with fall_time=1s, fall starts at t=4s
/// **When** current is evaluated during fall (t=4.5s) and at end (t=5s)
/// **Then** current is 5.0A at mid-fall and 0.0A at end of fall
///
/// **Characterization**
/// - Catches a wrong fall interpolation; exact mid-fall and end values.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_pulse_during_fall() {
    // Given: a pulse current source with fall_time=1s, fall starts at t=4s
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: current is evaluated during fall (t=4.5s) and at end (t=5s)
    // Then: current is 5.0A at mid-fall and 0.0A at end of fall
    // During fall (at delay + rise + pulse + 0.5 * fall)
    // Fall starts at t=4, ends at t=5
    assert_eq!(isource.current_at_time(4.5), 5.0);

    // At end of fall
    assert_eq!(isource.current_at_time(5.0), 0.0);
}

/// [ISourcePulseBundle] Verify current after pulse completes
///
/// **Given** a pulse current source with initial=1A, pulse ends at t=5s
/// **When** current is evaluated after pulse (t=10s, t=15s)
/// **Then** current returns to initial value (1.0A)
///
/// **Characterization**
/// - Catches a pulse that does not return to the initial value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_isource_pulse_after_pulse() {
    // Given: a pulse current source with initial=1A, pulse ends at t=5s
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(1.0)
        .pulsed_value(5.0)
        .delay_time(1.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: current is evaluated after pulse (t=10s, t=15s)
    // Then: current returns to initial value (1.0A)
    assert_eq!(isource.current_at_time(10.0), 1.0);
    assert_eq!(isource.current_at_time(15.0), 1.0);
}

/// [ISourcePulseBundle] Verify periodic pulse behavior
///
/// **Given** a pulse current source with period=10s
/// **When** current is evaluated at multiple periods
/// **Then** pulse repeats every period (10A during pulse, 0A between)
///
/// **Characterization**
/// - Catches a wrong period wrap; probes three consecutive periods.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_isource_pulse_periodic() {
    // Given: a pulse current source with period=10s
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(1.0)
        .fall_time(1.0)
        .pulse_width(2.0)
        .period(10.0)
        .build();

    // When: current is evaluated at multiple periods
    // Then: pulse repeats every period (10A during pulse, 0A between)
    // First pulse at t=1-5
    assert_eq!(isource.current_at_time(3.0), 10.0);

    // Between pulses (period is 10, so next pulse starts at t=11)
    assert_eq!(isource.current_at_time(7.0), 0.0);

    // Second pulse (t=11-15)
    assert_eq!(isource.current_at_time(13.0), 10.0);

    // Third pulse (t=21-25)
    assert_eq!(isource.current_at_time(23.0), 10.0);
}

/// [ISourcePulseBundle] Verify pulse with zero rise/fall times (square wave)
///
/// **Given** a pulse current source with rise_time=0, fall_time=0
/// **When** current is evaluated before, during, and after pulse
/// **Then** current transitions instantly at boundaries
///
/// **Characterization**
/// - Catches off-by-one boundaries for a square wave (zero rise/fall).
///
/// Tags: [contract,models,boundary]
#[test]
fn test_isource_pulse_zero_rise_fall() {
    // Given: a pulse current source with rise_time=0, fall_time=0
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(0.0)
        .fall_time(0.0)
        .pulse_width(2.0)
        .period(20.0)
        .build();

    // When: current is evaluated before, during, and after pulse
    // Then: current transitions instantly at boundaries
    // Before delay
    assert_eq!(isource.current_at_time(0.5), 0.0);

    // During pulse (instant rise at t=1)
    assert_eq!(isource.current_at_time(1.0), 10.0);
    assert_eq!(isource.current_at_time(2.0), 10.0);

    // After pulse (instant fall at t=3)
    assert_eq!(isource.current_at_time(3.0), 0.0);
}

/// [ISourcePulseBundle] the pulse waveform is exact at every region
///
/// **Given** a single (period=0) pulse with initial=2, pulsed=10, delay=1,
/// rise=0.3, width=0.5, fall=0.4 - values chosen so no two terms coincide
/// **When** current is evaluated before the delay, mid-rise, at the flat
/// top, mid-fall and after the pulse
/// **Then** it follows the piecewise-linear waveform exactly
///
/// **Mutation coverage**
/// - `src/models/isource_pulse/reactive.rs` -
///   `ISourcePulseBundle::current_at_time`
///   (kills the `/` -> `%`/`*` and `-` -> `+` replacements in the rise/fall
///   interpolation and the non-periodic delay arithmetic)
///
/// **Characterization**
/// - Catches wrong pulse interpolation or region boundaries; values
///   chosen so no two terms coincide, on the single-pulse path.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_pulse_waveform_exact() {
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(2.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(0.3)
        .fall_time(0.4)
        .pulse_width(0.5)
        .period(0.0)
        .build();

    // Before the delay (non-periodic path).
    assert_eq!(isource.current_at_time(0.5), 2.0);
    // Mid-rise: slope = 0.15/0.3 = 0.5 -> 2 + 8*0.5.
    assert!((isource.current_at_time(1.15) - 6.0).abs() < 1e-12);
    // Flat top.
    assert_eq!(isource.current_at_time(1.5), 10.0);
    // Mid-fall: progress = (1.0-0.8)/0.4 = 0.5 -> 10 - 8*0.5.
    assert!((isource.current_at_time(2.0) - 6.0).abs() < 1e-12);
    // After the pulse.
    assert_eq!(isource.current_at_time(2.5), 2.0);
}

/// [ISourcePulseBundle] a zero rise time jumps at the delay boundary
///
/// **Given** a single pulse with rise=0, initial=2, pulsed=10, delay=1
/// **When** current is evaluated exactly at the delay
/// **Then** it is already the pulsed value
///
/// **Mutation coverage**
/// - `src/models/isource_pulse/reactive.rs` -
///   `ISourcePulseBundle::current_at_time`
///   (kills `time < delay` -> `time <= delay` on the non-periodic path)
///
/// **Characterization**
/// - Catches an off-by-one at the delay with zero rise.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_isource_pulse_zero_rise_boundary() {
    let isource = ISourcePulseBundle::builder("I1".into())
        .initial_value(2.0)
        .pulsed_value(10.0)
        .delay_time(1.0)
        .rise_time(0.0)
        .fall_time(0.4)
        .pulse_width(0.5)
        .period(0.0)
        .build();
    assert_eq!(isource.current_at_time(1.0), 10.0);
}

/// [ISourcePulseBundle] pairs_at_time stamps the time-dependent value
///
/// **Given** a pulse with initial=2 on nodes (0,1), then on node 0 only
/// **When** `pairs_at_time(None)` is evaluated
/// **Then** the entries are [-2, +2], then [-2]
///
/// **Mutation coverage**
/// - `src/models/isource_pulse/reactive.rs` -
///   `ISourcePulseBundle::pairs_at_time`
///   (kills the Pairs FnValue replacement and the `-` deletions on the node0 arms)
///
/// **Characterization**
/// - Catches wrong time-dependent stamp signs; exact pair arrays.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_pulse_pairs_at_time_signs() {
    let both = ISourcePulseBundle::builder("I1".into())
        .nodes(
            Some(Variable::new("1".into(), Unit::Ampere, 0)),
            Some(Variable::new("2".into(), Unit::Ampere, 1)),
        )
        .initial_value(2.0)
        .pulsed_value(5.0)
        .delay_time(1.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(10.0)
        .build();
    assert_eq!(both.pairs_at_time(None).as_slice(), &[(0, -2.0), (1, 2.0)]);

    let single = ISourcePulseBundle::builder("I1".into())
        .nodes(Some(Variable::new("1".into(), Unit::Ampere, 0)), None)
        .initial_value(2.0)
        .pulsed_value(5.0)
        .delay_time(1.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(10.0)
        .build();
    assert_eq!(single.pairs_at_time(None).as_slice(), &[(0, -2.0)]);
}

/// [ISourcePulseBundle] the constant single-node pair keeps the KCL sign
///
/// **Given** a pulse source with initial=2 on node 0 only
/// **When** `pairs` is generated
/// **Then** node 0 gets -2 A
///
/// **Mutation coverage**
/// - `src/models/isource_pulse/constant.rs` - `ISourcePulseBundle::pairs`
///   (kills the `-` deletion on the node0 arm)
#[test]
fn test_isource_pulse_pairs_single_node_sign() {
    let source = ISourcePulseBundle::builder("I1".into())
        .nodes(Some(Variable::new("1".into(), Unit::Ampere, 0)), None)
        .initial_value(2.0)
        .pulsed_value(5.0)
        .delay_time(1.0)
        .rise_time(0.1)
        .fall_time(0.1)
        .pulse_width(2.0)
        .period(10.0)
        .build();
    assert_eq!(source.pairs().as_slice(), &[(0, -2.0)]);
}

/// [SerdeISourcePulse] processing carries every waveform parameter
///
/// **Given** a SerdeISourcePulse with distinct waveform values
/// **When** it is processed into an element
/// **Then** every pulse parameter is stored on the bundle
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact parameter oracle.
#[test]
fn test_serde_isource_pulse_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_source = crate::models::isource_pulse::serde::SerdeISourcePulse {
        name: "I1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        initial_value: 1.0,
        pulsed_value: 2.0,
        delay_time: 3.0,
        rise_time: 4.0,
        fall_time: 5.0,
        pulse_width: 6.0,
        period: 7.0,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_source.process(&mut variables, &mut var_map);
    match element {
        Element::ISourcePulse(source) => {
            assert_eq!(source.initial_value, 1.0);
            assert_eq!(source.pulsed_value, 2.0);
            assert_eq!(source.delay_time, 3.0);
            assert_eq!(source.rise_time, 4.0);
            assert_eq!(source.fall_time, 5.0);
            assert_eq!(source.pulse_width, 6.0);
            assert_eq!(source.period, 7.0);
        }
        other => panic!("expected isource pulse, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}
