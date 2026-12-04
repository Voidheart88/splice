/// Tests for VSourcePulseBundle
use super::*;

/// [VSourcePulseBundle] Create a pulse voltage source and verify its name
///
/// **Given** a pulse source with standard pulse parameters
/// **When** the source bundle is created
/// **Then** the name is correctly set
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
