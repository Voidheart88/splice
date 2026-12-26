//! Unit tests for the Newton-Armijo internals.

use super::*;

/// [Newton-Armijo] limited_change only limits voltage entries with large deltas
///
/// **Given** a voltage mask [true] and (a) a large delta, (b) a small delta,
/// (c) a non-voltage entry with a large delta, (d) a delta exactly at the
/// threshold
/// **When** `limited_change` is called
/// **Then** only (a) is limited; the rest return the new value unchanged
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `limited_change`
///   (kills `&&` -> `||` and `>` -> `>=`)
///
/// **Characterization**
/// - Only voltage entries with a large delta are limited; small, non-voltage and threshold cases stay unchanged.
///
/// Tags: [contract,newton,boundary]
#[test]
fn limited_change_only_limits_large_voltage_deltas() {
    let ut = 0.025;
    let mask = [true];

    // (a) large delta: limited strictly between old and new
    let limited = limited_change(0, 1.0, 0.0, &mask, ut);
    assert!(limited > 0.0 && limited < 1.0, "limited = {limited}");

    // (b) small delta: unchanged
    assert_eq!(limited_change(0, 0.001, 0.0, &mask, ut), 0.001);

    // (c) non-voltage entry: unchanged even with a large delta
    assert_eq!(limited_change(0, 1.0, 0.0, &[false], ut), 1.0);

    // (d) delta exactly at the threshold: unchanged (strict comparison)
    assert_eq!(limited_change(0, 2.0 * ut, 0.0, &mask, ut), 2.0 * ut);
}

/// [Newton-Armijo] damping is zero for the plain step and grows per retry
///
/// **Given** retry attempts 0, 1 and 2
/// **When** `damping` is called
/// **Then** it returns 0, DAMPING_INITIAL and DAMPING_INITIAL*DAMPING_FACTOR
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `damping`
///   (kills the `0` match-arm deletion: attempt 0 must have no damping)
///
/// **Characterization**
/// - Attempt 0 has no damping; later attempts follow the geometric factor and grow.
///
/// Tags: [contract,newton]
#[test]
fn damping_starts_at_zero_and_grows() {
    assert_eq!(damping(0), 0.0);
    assert_eq!(damping(1), DAMPING_INITIAL);
    assert_eq!(damping(2), DAMPING_INITIAL * DAMPING_FACTOR);
    assert!(
        damping(3) > damping(2),
        "damping grows with the retry count"
    );
}
