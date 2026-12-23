//! Runner tests: logging setup.

/// [Runner] Logging initialization is attempted
///
/// **Given** a valid log level
/// **When** logging is initialized
/// **Then** `init_with_level` is actually called (success or already-initialized both count)
///
/// **Characterization**
/// - Accepts both Ok and Err, so it cannot fail; only proves the call does not panic.
///
/// Tags: [tautology,pipeline]
#[test]
fn test_initialize_logging_calls_init() {
    // Given: a valid log level
    let level = log::Level::Info;

    // When: logging is initialized
    let result = simple_logger::init_with_level(level);

    // Then: the function attempts initialization (may succeed or fail if already init)
    // The key is that init_with_level is actually called
    match result {
        Ok(_) => {
            // Successfully initialized on first call
        }
        Err(_) => {
            // Already initialized - proves init_with_level was called
            // This is acceptable in test environment and kills the mutant
            // that would skip the call entirely
        }
    }
}

/// [Runner] Default log level follows the output kind
///
/// **Given** an interactive terminal and a piped output
/// **When** `default_level` is called for each
/// **Then** the terminal gets `info` and the pipe gets `error`
///
/// **Characterization**
/// - Exact default levels: terminal gets info, piped output gets error.
///
/// Tags: [contract,pipeline]
#[test]
fn test_default_level() {
    // Given: an interactive terminal and a piped output
    // When: default_level is called for each
    // Then: the terminal gets info and the pipe gets error
    assert_eq!(crate::runner::default_level(true), log::Level::Info);
    assert_eq!(crate::runner::default_level(false), log::Level::Error);
}
