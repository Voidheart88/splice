//! Targeted tests that kill surviving mutants of the public API.

use crate::api::SimOptions;
use crate::sim::commands::SimulationCommand;
use crate::sim::options::SimulationOption;

/// [API] Every option setter records its option
///
/// **Mutation coverage**
/// - `src/api.rs` - the `SimOptions` tolerance, temperature, iteration and
///   autotune setters (each mutant replaced the setter with a leaked default)
#[test]
fn test_option_setters_record_their_option() {
    // Given: a fresh option set
    let mut options = SimOptions::new();

    // When: every plain setter runs
    options.reltol(0.25).abstol(0.5).temp(50.0).maxiter(7).autotune();

    // Then: each option is recorded exactly
    assert!(options.options.contains(&SimulationOption::RelTol(0.25)));
    assert!(options.options.contains(&SimulationOption::AbsTol(0.5)));
    assert!(options.options.contains(&SimulationOption::Temp(50.0)));
    assert!(options.options.contains(&SimulationOption::MaxIter(7)));
    assert!(options.options.contains(&SimulationOption::AutoTune(true)));
}

/// [API] The integration-method setter records the method
///
/// **Mutation coverage**
/// - `src/api.rs` - `SimOptions::integration_method`
#[test]
fn test_integration_method_setter_records_the_option() {
    // Given: a fresh option set
    let mut options = SimOptions::new();

    // When: the integration method is set
    options.integration_method(crate::api::IntegrationMethod::BackwardEuler);

    // Then: one integration option is recorded
    assert!(
        options
            .options
            .iter()
            .any(|option| matches!(option, SimulationOption::IntegrationMethod(_))),
        "{:?}",
        options.options
    );
}

/// [API] The nested DC setter records a two-source command
///
/// **Mutation coverage**
/// - `src/api.rs` - `SimOptions::dc_nested`
#[test]
fn test_dc_nested_records_the_command() {
    // Given: a fresh option set
    let mut options = SimOptions::new();

    // When: a nested DC sweep is requested
    options.dc_nested(("V1", 0.0, 1.0, 0.1), ("V2", -1.0, 2.0, 0.5));

    // Then: the command carries both sweeps
    match options.commands.as_slice() {
        [SimulationCommand::Dc(source, start, stop, step, Some((second, s0, s1, s2)))] => {
            assert_eq!(source.as_ref(), "V1");
            assert_eq!((*start, *stop, *step), (0.0, 1.0, 0.1));
            assert_eq!(second.as_ref(), "V2");
            assert_eq!((*s0, *s1, *s2), (-1.0, 2.0, 0.5));
        }
        other => panic!("unexpected commands: {other:?}"),
    }
}
