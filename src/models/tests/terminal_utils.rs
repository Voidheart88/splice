//! Tests for terminal utility functions

use crate::models::terminal_utils::{
    match_three_terminal, match_two_terminal,
};

/// Test match_two_terminal with both terminals present
///
/// **Given** Some values for both first and second terminals
/// **When** match_two_terminal() is called with all handlers
/// **Then** the 'both' closure should be invoked
///
/// **Characterization**
/// - Catches a mis-dispatched two-terminal combinator; exact closure
///   output proves the 'both' arm fires.
///
/// Tags: [contract,dispatch,boundary]
#[test]
fn test_two_terminal_both() {
    // Given: Some values for both first and second terminals
    // When: match_two_terminal() is called with all handlers
    let result = match_two_terminal(
        Some(0),
        Some(1),
        |a, c| format!("Both: {}, {}", a, c),
        |_| "First".to_string(),
        |_| "Second".to_string(),
        || "None".to_string(),
    );
    // Then: the 'both' closure should be invoked
    assert_eq!(result, "Both: 0, 1");
}

/// Test match_two_terminal with only first terminal
///
/// **Given** Some value for first terminal, None for second
/// **When** match_two_terminal() is called
/// **Then** the 'first_only' closure should be invoked
///
/// **Characterization**
/// - Catches the 'first only' arm not firing; exact output.
///
/// Tags: [contract,dispatch,boundary]
#[test]
fn test_two_terminal_first() {
    // Given: Some value for first terminal, None for second
    // When: match_two_terminal() is called
    let result = match_two_terminal(
        Some(0),
        None,
        |_, _| "Both".to_string(),
        |a| format!("First: {}", a),
        |_| "Second".to_string(),
        || "None".to_string(),
    );
    // Then: the 'first_only' closure should be invoked
    assert_eq!(result, "First: 0");
}

/// Test match_two_terminal with only second terminal
///
/// **Given** None for first terminal, Some value for second
/// **When** match_two_terminal() is called
/// **Then** the 'second_only' closure should be invoked
///
/// **Characterization**
/// - Catches the 'second only' arm not firing; exact output.
///
/// Tags: [contract,dispatch,boundary]
#[test]
fn test_two_terminal_second() {
    // Given: None for first terminal, Some value for second
    // When: match_two_terminal() is called
    let result = match_two_terminal(
        None,
        Some(1),
        |_, _| "Both".to_string(),
        |_| "First".to_string(),
        |c| format!("Second: {}", c),
        || "None".to_string(),
    );
    // Then: the 'second_only' closure should be invoked
    assert_eq!(result, "Second: 1");
}

/// Test match_two_terminal with no terminals
///
/// **Given** None for both terminals
/// **When** match_two_terminal() is called
/// **Then** the 'none' closure should be invoked
///
/// **Characterization**
/// - Catches the 'none' arm not firing; exact output.
///
/// Tags: [contract,dispatch,boundary]
#[test]
fn test_two_terminal_none() {
    // Given: None for both terminals
    // When: match_two_terminal() is called
    let result = match_two_terminal(
        None,
        None,
        |_, _| "Both".to_string(),
        |_| "First".to_string(),
        |_| "Second".to_string(),
        || "None".to_string(),
    );
    // Then: the 'none' closure should be invoked
    assert_eq!(result, "None");
}

/// Test match_three_terminal with all three terminals present
///
/// **Given** Some values for all three terminals
/// **When** match_three_terminal() is called with all handlers
/// **Then** the 'all' closure should be invoked
///
/// **Characterization**
/// - Catches a mis-dispatched three-terminal combinator; exact
///   output proves the 'all' arm fires.
///
/// Tags: [contract,dispatch,boundary]
#[test]
fn test_three_terminal_all() {
    // Given: Some values for all three terminals
    // When: match_three_terminal() is called with all handlers
    let result = match_three_terminal(Some(0), Some(1), Some(2))
        .all(|b, c, e| format!("All: {}, {}, {}", b, c, e))
        .first_second(|_, _| "12".to_string())
        .first_third(|_, _| "13".to_string())
        .second_third(|_, _| "23".to_string())
        .first_only(|_| "1".to_string())
        .second_only(|_| "2".to_string())
        .third_only(|_| "3".to_string())
        .none(|| "None".to_string())
        .build();
    // Then: the 'all' closure should be invoked
    assert_eq!(result, "All: 0, 1, 2");
}

/// Test match_three_terminal with only first and second terminals
///
/// **Given** Some values for first and second, None for third
/// **When** match_three_terminal() is called
/// **Then** the 'first_second' closure should be invoked
///
/// **Characterization**
/// - Catches the 'first & second' arm not firing; exact output.
///
/// Tags: [contract,dispatch,boundary]
#[test]
fn test_three_terminal_first_second() {
    // Given: Some values for first and second, None for third
    // When: match_three_terminal() is called
    let result = match_three_terminal(Some(0), Some(1), None)
        .all(|_, _, _| "All".to_string())
        .first_second(|b, c| format!("First & Second: {}, {}", b, c))
        .first_third(|_, _| "13".to_string())
        .second_third(|_, _| "23".to_string())
        .first_only(|_| "1".to_string())
        .second_only(|_| "2".to_string())
        .third_only(|_| "3".to_string())
        .none(|| "None".to_string())
        .build();
    // Then: the 'first_second' closure should be invoked
    assert_eq!(result, "First & Second: 0, 1");
}
