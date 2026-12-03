//! Tests for terminal utility functions

use crate::models::terminal_utils::{
    combine_triples, match_three_terminal, match_two_terminal, single_conductance,
};

#[test]
fn test_two_terminal_both() {
    let result = match_two_terminal(
        Some(0),
        Some(1),
        |a, c| format!("Both: {}, {}", a, c),
        |_| "First".to_string(),
        |_| "Second".to_string(),
        || "None".to_string(),
    );
    assert_eq!(result, "Both: 0, 1");
}

#[test]
fn test_two_terminal_first() {
    let result = match_two_terminal(
        Some(0),
        None,
        |_, _| "Both".to_string(),
        |a| format!("First: {}", a),
        |_| "Second".to_string(),
        || "None".to_string(),
    );
    assert_eq!(result, "First: 0");
}

#[test]
fn test_two_terminal_second() {
    let result = match_two_terminal(
        None,
        Some(1),
        |_, _| "Both".to_string(),
        |_| "First".to_string(),
        |c| format!("Second: {}", c),
        || "None".to_string(),
    );
    assert_eq!(result, "Second: 1");
}

#[test]
fn test_two_terminal_none() {
    let result = match_two_terminal(
        None,
        None,
        |_, _| "Both".to_string(),
        |_| "First".to_string(),
        |_| "Second".to_string(),
        || "None".to_string(),
    );
    assert_eq!(result, "None");
}

#[test]
fn test_three_terminal_all() {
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
    assert_eq!(result, "All: 0, 1, 2");
}

#[test]
fn test_three_terminal_first_second() {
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
    assert_eq!(result, "First & Second: 0, 1");
}

#[test]
fn test_single_conductance() {
    let single = single_conductance(0, 5.0);
    assert_eq!(single, [(0, 0, 5.0)]);
}

#[test]
fn test_combine_triples() {
    let t1 = [(0, 0, 1.0), (1, 1, 1.0)];
    let t2 = [(0, 1, -1.0)];
    let combined = combine_triples(&[&t1, &t2]);
    assert_eq!(combined.len(), 3);
    assert_eq!(combined[0], (0, 0, 1.0));
    assert_eq!(combined[1], (1, 1, 1.0));
    assert_eq!(combined[2], (0, 1, -1.0));
}
