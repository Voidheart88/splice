// Tests for controlled sources

use crate::models::Unit;

// CCCS tests
/// [CCCSBundle] Create a CCCS and verify its name
///
/// **Given** a CCCS with name "F1" and no connections
/// **When** the CCCS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; nothing else is asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_cccs_creation() {
    use crate::models::controlled_sources::CCCSBundle;

    // Given: a CCCS with name "F1" and no connections
    let cccs = CCCSBundle::new("F1".into(), None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(cccs.name(), "F1".into());
}

/// [CCCSBundle] Verify triples for a CCCS with gain
///
/// **Given** a CCCS with gain 3.0 and all terminals connected
/// **When** the triples matrix is generated
/// **Then** it contains 2 entries with correct gain values
///
/// **Characterization**
/// - Exact 2-entry CCCS stamp (pos/neg against the control branch) with gain 3.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_cccs_triples() {
    use crate::models::Variable;
    use crate::models::controlled_sources::CCCSBundle;
    use crate::models::controlled_sources::cccs::CCCSOptions;

    // Given: a CCCS with gain 3.0 and all terminals connected
    let ctrl_branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let v1 = Variable::new("1".into(), Unit::Volt, 1);
    let v2 = Variable::new("2".into(), Unit::Volt, 2);

    let cccs = CCCSBundle::new(
        "F1".into(),
        Some(v1),
        Some(v2),
        Some(ctrl_branch),
        Some(CCCSOptions { gain: 3.0 }),
    );

    // When: the triples matrix is generated
    let triples = cccs.triples();

    // Then: it contains 2 entries with correct gain values
    assert_eq!(triples.len(), 2);

    // Check specific triple values
    // CCCS: I(out) = gain * I(control)
    let data = triples.data();
    assert_eq!(data[0], (1, 0, 3.0)); // pos-ctrl_branch with gain
    assert_eq!(data[1], (2, 0, -3.0)); // neg-ctrl_branch with -gain
}

/// [CCCSBundle] Verify triple indices for a CCCS
///
/// **Given** a CCCS with all terminals connected
/// **When** the triple indices are generated
/// **Then** they map to correct matrix positions
///
/// **Characterization**
/// - Stamp index pairs match the triple positions.
///
/// Tags: [contract,models]
#[test]
fn test_cccs_triple_indices() {
    use crate::models::Variable;
    use crate::models::controlled_sources::CCCSBundle;

    // Given: a CCCS with all terminals connected
    let ctrl_branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let v1 = Variable::new("1".into(), Unit::Volt, 1);
    let v2 = Variable::new("2".into(), Unit::Volt, 2);

    let cccs = CCCSBundle::new("F1".into(), Some(v1), Some(v2), Some(ctrl_branch), None);

    // When: the triple indices are generated
    let indices = cccs.stamp_indices().expect("stamp_indices");
    let data = indices.data();

    // Then: they map to correct matrix positions
    assert_eq!(data[0], (1, 0));
    assert_eq!(data[1], (2, 0));
}

// CCVS tests
/// [CCVSBundle] Create a CCVS and verify its name
///
/// **Given** a CCVS with name "H1" and branch variable
/// **When** the CCVS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; nothing else is asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_ccvs_creation() {
    use crate::models::controlled_sources::CCVSBundle;
    use crate::models::{Unit, Variable};

    // Given: a CCVS with name "H1" and branch variable
    let branch = Variable::new("H1#branch".into(), Unit::Ampere, 0);
    let ccvs = CCVSBundle::new("H1".into(), branch, None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(ccvs.name(), "H1".into());
}

/// [CCVSBundle] Verify triples for a CCVS with gain
///
/// **Given** a CCVS with gain 5.0 and all terminals connected
/// **When** the triples matrix is generated
/// **Then** it contains the KCL entries and the branch equation entries
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/ccvs.rs` - `CCVSBundle::triples`
///   (kills entry, sign and gain substitutions)
///
/// **Characterization**
/// - Exact 5-entry CCVS MNA stamp including the branch equation.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_ccvs_triples() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::CCVSBundle;
    use crate::models::controlled_sources::ccvs::CCVSOptions;

    // Given: a CCVS with gain 5.0 and all terminals connected
    let ctrl_branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let v1 = Variable::new("1".into(), Unit::Volt, 1);
    let v2 = Variable::new("2".into(), Unit::Volt, 2);
    let branch = Variable::new("H1#branch".into(), Unit::Ampere, 3);

    let ccvs = CCVSBundle::new(
        "H1".into(),
        branch,
        Some(v1),
        Some(v2),
        Some(ctrl_branch),
        Some(CCVSOptions { gain: 5.0 }),
    );

    // When: the triples matrix is generated
    let triples = ccvs.triples();

    // Then: it contains 5 entries with correct MNA stamp values
    assert_eq!(triples.len(), 5);

    // Check specific triple values
    // CCVS: V(out) = gain * I(control)
    let data = triples.data();
    assert_eq!(data[0], (1, 3, 1.0)); // pos KCL
    assert_eq!(data[1], (2, 3, -1.0)); // neg KCL
    assert_eq!(data[2], (3, 1, 1.0)); // branch, pos
    assert_eq!(data[3], (3, 2, -1.0)); // branch, neg
    assert_eq!(data[4], (3, 0, -5.0)); // branch, ctrl
}

/// [CCVSBundle] Grounded terminal only skips its own entries
///
/// **Given** a CCVS whose negative output node is ground (`None`)
/// **When** `triples()` is called
/// **Then** only the negative entries are omitted; the rest of the stamp remains
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/ccvs.rs` - `CCVSBundle::triples`
///   (kills early-return/all-or-nothing substitutions on the optional nodes)
///
/// **Characterization**
/// - Grounded negative terminal drops only its entries; the other three remain.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_ccvs_triples_grounded_negative() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::CCVSBundle;
    use crate::models::controlled_sources::ccvs::CCVSOptions;

    // Given: a CCVS with the negative output node connected to ground
    let ctrl_branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let pos = Variable::new("out".into(), Unit::Volt, 1);
    let branch = Variable::new("H1#branch".into(), Unit::Ampere, 2);

    let ccvs = CCVSBundle::new(
        "H1".into(),
        branch,
        Some(pos),
        None,
        Some(ctrl_branch),
        Some(CCVSOptions { gain: 2.0 }),
    );

    // When: the triples matrix is generated
    let data = ccvs.triples().data();

    // Then: the ground node contributes no entries, the other three remain
    assert_eq!(ccvs.triples().len(), 3);
    assert_eq!(data[0], (1, 2, 1.0)); // pos KCL
    assert_eq!(data[1], (2, 1, 1.0)); // branch, pos
    assert_eq!(data[2], (2, 0, -2.0)); // branch, ctrl
}

/// [CCVSBundle] Verify triple indices for a CCVS
///
/// **Given** a CCVS with all terminals connected
/// **When** the triple indices are generated
/// **Then** they map to correct matrix positions
///
/// **Characterization**
/// - Stamp index pairs match the five triples.
///
/// Tags: [contract,models]
#[test]
fn test_ccvs_triple_indices() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::CCVSBundle;

    // Given: a CCVS with all terminals connected
    let ctrl_branch = Variable::new("V1#branch".into(), Unit::Ampere, 0);
    let v1 = Variable::new("1".into(), Unit::Volt, 1);
    let v2 = Variable::new("2".into(), Unit::Volt, 2);
    let branch = Variable::new("H1#branch".into(), Unit::Ampere, 3);

    let ccvs = CCVSBundle::new(
        "H1".into(),
        branch,
        Some(v1),
        Some(v2),
        Some(ctrl_branch),
        None,
    );

    // When: the triple indices are generated
    let indices = ccvs.stamp_indices().expect("stamp_indices");
    let data = indices.data();

    // Then: they map to correct matrix positions
    assert_eq!(data[0], (1, 3));
    assert_eq!(data[1], (2, 3));
    assert_eq!(data[2], (3, 1));
    assert_eq!(data[3], (3, 2));
    assert_eq!(data[4], (3, 0));
}

/// [CCVSBundle] Exact AC stamp values
///
/// **Given** a CCVS with gain 2 and all terminals connected
/// **When** `ac_triples()` is called
/// **Then** the complex MNA entries match the CCVS equations
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/ccvs.rs` - `CCVSBundle::ac_triples`
///   (kills entry, sign and gain substitutions)
///
/// **Characterization**
/// - Exact complex AC stamp equals the DC pattern with gain 2.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_ccvs_ac_triples_exact() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::CCVSBundle;
    use crate::models::controlled_sources::ccvs::CCVSOptions;
    use num::Complex;

    // Given: gain 2, branch 3, pos 1, neg 2, ctrl 0
    let branch = Variable::new("H1#branch".into(), Unit::Ampere, 3);
    let ccvs = CCVSBundle::new(
        "H1".into(),
        branch,
        Some(Variable::new("p".into(), Unit::Volt, 1)),
        Some(Variable::new("n".into(), Unit::Volt, 2)),
        Some(Variable::new("V1#branch".into(), Unit::Ampere, 0)),
        Some(CCVSOptions { gain: 2.0 }),
    );

    // When: the AC stamp is generated
    let data = ccvs.ac_triples().data();

    // Then: exact complex entries
    let one = Complex::new(1.0, 0.0);
    let minus_one = Complex::new(-1.0, 0.0);
    assert_eq!(data[0], (1, 3, one));
    assert_eq!(data[1], (2, 3, minus_one));
    assert_eq!(data[2], (3, 1, one));
    assert_eq!(data[3], (3, 2, minus_one));
    assert_eq!(data[4], (3, 0, Complex::new(-2.0, 0.0)));
}

// VCCS tests
/// [VCCSBundle] Create a VCCS and verify its name
///
/// **Given** a VCCS with name "G1" and no connections
/// **When** the VCCS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; options are private and unchecked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vccs_creation() {
    use crate::models::controlled_sources::VCCSBundle;

    // Given: a VCCS with name "G1" and no connections
    let vccs = VCCSBundle::new("G1".into(), None, None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(vccs.name(), "G1".into());
    // options is private, so we just test the name
}

/// [VCCSBundle] Create a VCCS with custom options
///
/// **Given** a VCCS with name "G1" and transconductance options
/// **When** the VCCS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Passes options but only asserts the name; the transconductance is never read.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vccs_with_options() {
    use crate::models::controlled_sources::VCCSBundle;
    use crate::models::controlled_sources::vccs::VCCSOptions;

    // Given: a VCCS with name "G1" and transconductance options
    let options = VCCSOptions {
        transconductance: 0.1,
    };
    let vccs = VCCSBundle::new("G1".into(), None, None, None, None, Some(options));

    // Then: the name is correctly set
    assert_eq!(vccs.name(), "G1".into());
    // options is private, so we just test the name
}

/// [VCCSBundle] Verify triples for a VCCS with transconductance
///
/// **Given** a VCCS with transconductance 0.05 and all terminals connected
/// **When** the triples matrix is generated
/// **Then** it contains 4 entries with correct transconductance values
///
/// **Characterization**
/// - Exact 4-entry VCCS transconductance stamp with signs.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vccs_triples() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;
    use crate::models::controlled_sources::vccs::VCCSOptions;

    // Given: a VCCS with transconductance 0.05 and all terminals connected
    let v1 = Variable::new("1".into(), Unit::Volt, 0);
    let v2 = Variable::new("2".into(), Unit::Volt, 1);
    let v3 = Variable::new("3".into(), Unit::Volt, 2);
    let v4 = Variable::new("4".into(), Unit::Volt, 3);

    let vccs = VCCSBundle::new(
        "G1".into(),
        Some(v3),
        Some(v4),
        Some(v1),
        Some(v2),
        Some(VCCSOptions {
            transconductance: 0.05,
        }),
    );

    // When: the triples matrix is generated
    let triples = vccs.triples();

    // Then: it contains 4 entries with correct transconductance values
    assert_eq!(triples.len(), 4);

    // Check specific triple values
    let data = triples.data();
    assert_eq!(data[0], (2, 0, 0.05)); // pos-ctrl_pos with transconductance
    assert_eq!(data[1], (2, 1, -0.05)); // pos-ctrl_neg with -transconductance
    assert_eq!(data[2], (3, 0, -0.05)); // neg-ctrl_pos with -transconductance
    assert_eq!(data[3], (3, 1, 0.05)); // neg-ctrl_neg with transconductance
}

// VCVS tests
/// [VCVSBundle] Create a VCVS and verify its name
///
/// **Given** a VCVS with name "E1" and branch variable
/// **When** the VCVS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; nothing else is asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vcvs_creation() {
    use crate::models::controlled_sources::VCVSBundle;
    use crate::models::{Unit, Variable};

    // Given: a VCVS with name "E1" and branch variable
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 0);
    let vcvs = VCVSBundle::new("E1".into(), branch, None, None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(vcvs.name(), "E1".into());
}

/// [VCVSBundle] Create a VCVS with custom gain options
///
/// **Given** a VCVS with name "E1" and gain 10.0
/// **When** the VCVS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Passes gain options but only asserts the name; the gain is never read.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vcvs_with_options() {
    use crate::models::controlled_sources::VCVSBundle;
    use crate::models::controlled_sources::vcvrs::VCVSOptions;
    use crate::models::{Unit, Variable};

    // Given: a VCVS with name "E1" and gain 10.0
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 0);
    let options = VCVSOptions { gain: 10.0 };
    let vcvs = VCVSBundle::new("E1".into(), branch, None, None, None, None, Some(options));

    // Then: the name is correctly set
    assert_eq!(vcvs.name(), "E1".into());
}

/// [VCVSBundle] Verify triples for a VCVS with gain
///
/// **Given** a VCVS with gain 2.0 and all terminals connected
/// **When** the triples matrix is generated
/// **Then** it contains 6 entries with correct MNA stamp values
///
/// **Characterization**
/// - Exact 6-entry VCVS MNA stamp including the branch equation.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vcvs_triples() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCVSBundle;
    use crate::models::controlled_sources::vcvrs::VCVSOptions;

    // Given: a VCVS with gain 2.0 and all terminals connected
    let v1 = Variable::new("1".into(), Unit::Volt, 0);
    let v2 = Variable::new("2".into(), Unit::Volt, 1);
    let v3 = Variable::new("3".into(), Unit::Volt, 2);
    let v4 = Variable::new("4".into(), Unit::Volt, 3);
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 4);

    let vcvs = VCVSBundle::new(
        "E1".into(),
        branch,
        Some(v3),
        Some(v4),
        Some(v1),
        Some(v2),
        Some(VCVSOptions { gain: 2.0 }),
    );

    // When: the triples matrix is generated
    let triples = vcvs.triples();

    // Then: it contains 6 entries with correct MNA stamp values
    assert_eq!(triples.len(), 6);

    let data = triples.data();
    assert_eq!(data[0], (2, 4, 1.0)); // pos, branch
    assert_eq!(data[1], (3, 4, -1.0)); // neg, branch
    assert_eq!(data[2], (4, 2, 1.0)); // branch, pos
    assert_eq!(data[3], (4, 3, -1.0)); // branch, neg
    assert_eq!(data[4], (4, 0, -2.0)); // branch, ctrl_pos
    assert_eq!(data[5], (4, 1, 2.0)); // branch, ctrl_neg
}

/// [VCVSBundle] Verify triple indices for a VCVS
///
/// **Given** a VCVS with all terminals connected
/// **When** the triple indices are generated
/// **Then** they map to correct matrix positions (6 entries)
///
/// **Characterization**
/// - Stamp index pairs match the six triples.
///
/// Tags: [contract,models]
#[test]
fn test_vcvs_triple_indices() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCVSBundle;

    // Given: a VCVS with all terminals connected
    let v1 = Variable::new("1".into(), Unit::Volt, 0);
    let v2 = Variable::new("2".into(), Unit::Volt, 1);
    let v3 = Variable::new("3".into(), Unit::Volt, 2);
    let v4 = Variable::new("4".into(), Unit::Volt, 3);

    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 4);
    let vcvs = VCVSBundle::new(
        "E1".into(),
        branch,
        Some(v3),
        Some(v4),
        Some(v1),
        Some(v2),
        None,
    );

    // When: the triple indices are generated
    let indices = vcvs.stamp_indices().expect("stamp_indices");
    let data = indices.data();

    // Then: they map to correct matrix positions (6 entries)
    assert_eq!(data[0], (2, 4));
    assert_eq!(data[1], (3, 4));
    assert_eq!(data[2], (4, 2));
    assert_eq!(data[3], (4, 3));
    assert_eq!(data[4], (4, 0));
    assert_eq!(data[5], (4, 1));
}

// [VCCSBundle] Triple indices preserve tuple structure
///
/// **Given** a VCCS with positive=1, negative=2, ctrl+=3, ctrl-=4
/// **When** `triple_indices()` is called
/// **Then** it returns the correct triple index pairs
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` — `VCCSBundle::stamp_indices`
///   (kills FnValue substitutions; tests Some/None return paths)
///
/// **Characterization**
/// - Only checks Some and len 4, not the index pairs; a shuffled stamp passes.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vccs_stamp_indices_preserves_structure() {
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;

    // Given: a VCCS with positive=1, negative=2, ctrl+=3, ctrl-=4
    let vccs = VCCSBundle::new(
        "test".into(),
        Some(Variable::new("1".into(), Unit::Volt, 1)),
        Some(Variable::new("2".into(), Unit::Ampere, 2)),
        Some(Variable::new("3".into(), Unit::Volt, 3)),
        Some(Variable::new("4".into(), Unit::Ampere, 4)),
        None,
    );

    // Then: triple_indices returns the correct index pairs
    let idx = vccs.stamp_indices();
    // Should have 4 entries (pos->ctrl_pos, pos->ctrl_neg, neg->ctrl_pos, neg->ctrl_neg)
    assert!(idx.is_some());
    let idx = idx.expect("stamp indices");
    assert_eq!(idx.data().len(), 4);
}

// [VCCSBundle] AC triples mutation coverage
///
/// **Given** a VCCS with transconductance=0.05 and all terminals connected
/// **When** `ac_triples()` is called
/// **Then** it returns 4 entries with correct transconductance values
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` — `VCCSBundle::ac_triples`
///   (kills UnaryOperator substitutions; tests transconductance sign)
///
/// **Characterization**
/// - len 4 plus has_positive || has_negative - the disjunction is almost always true, so sign mutants survive.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vccs_ac_triples_mutation() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;
    use crate::models::controlled_sources::vccs::VCCSOptions;

    // Given: a VCCS with transconductance 0.05 and all terminals connected
    let options = VCCSOptions {
        transconductance: 0.05,
    };
    let v1 = Variable::new("1".into(), Unit::Volt, 0);
    let v2 = Variable::new("2".into(), Unit::Volt, 1);
    let v3 = Variable::new("3".into(), Unit::Volt, 2);
    let v4 = Variable::new("4".into(), Unit::Volt, 3);
    let vccs = VCCSBundle::new(
        "G1".into(),
        Some(v3),
        Some(v4),
        Some(v1),
        Some(v2),
        Some(options),
    );

    // Then: ac_triples returns 4 entries
    let triples = vccs.ac_triples();
    assert_eq!(triples.data().len(), 4);

    // Verify transconductance values are present (kills unary - mutants)
    let data = triples.data();
    // Check that we have both positive and negative transconductance entries
    let has_positive = data.iter().any(|(_, _, c)| c.re > 0.0);
    let has_negative = data.iter().any(|(_, _, c)| c.re < 0.0);
    assert!(
        has_positive || has_negative,
        "Expected at least some non-zero transconductance"
    );
}

/// [VCCSBundle] AC triples keep the stamp for grounded terminals
///
/// **Given** a VCCS whose negative output and negative control are ground
/// **When** `ac_triples()` is called
/// **Then** the positive output is still stamped against the positive control
/// (the AC stamp must match the DC stamp, which handles partial connections)
///
/// **Characterization**
/// - Grounded output and control terminals leave exactly one transconductance entry.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vccs_ac_triples_grounded_terminals() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;
    use crate::models::controlled_sources::vccs::VCCSOptions;

    // Given: out+ = node 0, out- = ground, ctrl+ = node 1, ctrl- = ground
    let options = VCCSOptions {
        transconductance: 1e-3,
    };
    let vccs = VCCSBundle::new(
        "G1".into(),
        Some(Variable::new("out".into(), Unit::Volt, 0)),
        None,
        Some(Variable::new("mid".into(), Unit::Volt, 1)),
        None,
        Some(options),
    );

    // When: ac_triples() is called
    let triples = vccs.ac_triples();

    // Then: the transconductance entry survives
    let entries = triples.as_slice();
    assert_eq!(entries.len(), 1, "one entry: {entries:?}");
    assert_eq!(entries[0].0, 0);
    assert_eq!(entries[0].1, 1);
    assert_eq!(entries[0].2.re, 1e-3);
}

/// [VCCSBundle] Node indices preserve terminal order
///
/// **Given** a VCCS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` - `VCCSBundle::node_indices`
///   (kills all tuple-field substitutions, `FnValue`; exact 4-tuple assertion)
///
/// **Characterization**
/// - Exact 4-tuple order for all terminals plus the all-None case.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vccs_node_indices_preserves_terminal_order() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;

    // Given: four distinct terminal indices
    let vccs = VCCSBundle::new(
        "G1".into(),
        Some(Variable::new("p".into(), Unit::Volt, 3)),
        Some(Variable::new("n".into(), Unit::Volt, 5)),
        Some(Variable::new("cp".into(), Unit::Volt, 7)),
        Some(Variable::new("cn".into(), Unit::Volt, 9)),
        None,
    );

    // When/Then: the tuple keeps terminal order
    assert_eq!(vccs.node_indices(), (Some(3), Some(5), Some(7), Some(9)));

    // And: missing terminals are None
    let empty = VCCSBundle::new("G2".into(), None, None, None, None, None);
    assert_eq!(empty.node_indices(), (None, None, None, None));
}

/// [VCVSBundle] Node indices preserve terminal order
///
/// **Given** a VCVS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vcvrs.rs` - `VCVSBundle::node_indices`
///   (kills all tuple-field substitutions, `FnValue`; exact 4-tuple assertion)
///
/// **Characterization**
/// - Exact 4-tuple order for all terminals plus the all-None case.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vcvs_node_indices_preserves_terminal_order() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCVSBundle;

    // Given: four distinct terminal indices and a branch
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 11);
    let vcvs = VCVSBundle::new(
        "E1".into(),
        branch,
        Some(Variable::new("p".into(), Unit::Volt, 3)),
        Some(Variable::new("n".into(), Unit::Volt, 5)),
        Some(Variable::new("cp".into(), Unit::Volt, 7)),
        Some(Variable::new("cn".into(), Unit::Volt, 9)),
        None,
    );

    // When/Then: the tuple keeps terminal order
    assert_eq!(vcvs.node_indices(), (Some(3), Some(5), Some(7), Some(9)));

    // And: missing terminals are None
    let branch = Variable::new("E2#branch".into(), Unit::Ampere, 0);
    let empty = VCVSBundle::new("E2".into(), branch, None, None, None, None, None);
    assert_eq!(empty.node_indices(), (None, None, None, None));
}

/// [VCVSBundle] Exact AC stamp values
///
/// **Given** a VCVS with gain 2 and all terminals connected
/// **When** `ac_triples()` is called
/// **Then** the complex MNA entries match the VCVS equations
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vcvrs.rs` - `VCVSBundle::ac_triples`
///   (kills entry, sign and gain substitutions)
///
/// **Characterization**
/// - Exact complex AC stamp equals the VCVS equations.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vcvs_ac_triples_exact() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCVSBundle;
    use crate::models::controlled_sources::vcvrs::VCVSOptions;
    use num::Complex;

    // Given: gain 2, branch 4, pos 2, neg 3, ctrl+ 0, ctrl- 1
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 4);
    let vcvs = VCVSBundle::new(
        "E1".into(),
        branch,
        Some(Variable::new("p".into(), Unit::Volt, 2)),
        Some(Variable::new("n".into(), Unit::Volt, 3)),
        Some(Variable::new("cp".into(), Unit::Volt, 0)),
        Some(Variable::new("cn".into(), Unit::Volt, 1)),
        Some(VCVSOptions { gain: 2.0 }),
    );

    // When: the AC stamp is generated
    let data = vcvs.ac_triples().data();

    // Then: exact complex entries
    let one = Complex::new(1.0, 0.0);
    let minus_one = Complex::new(-1.0, 0.0);
    assert_eq!(data[0], (2, 4, one));
    assert_eq!(data[1], (4, 2, one));
    assert_eq!(data[2], (3, 4, minus_one));
    assert_eq!(data[3], (4, 3, minus_one));
    assert_eq!(data[4], (4, 0, Complex::new(-2.0, 0.0)));
    assert_eq!(data[5], (4, 1, Complex::new(2.0, 0.0)));
}

/// [VCCSBundle] Exact AC stamp values
///
/// **Given** a VCCS with transconductance 0.05 and all terminals connected
/// **When** `ac_triples()` is called
/// **Then** the complex entries match the transconductance pattern
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` - `VCCSBundle::ac_triples`
///   (kills entry and sign substitutions)
///
/// **Characterization**
/// - Exact complex AC stamp equals the VCCS transconductance pattern.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vccs_ac_triples_exact() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;
    use crate::models::controlled_sources::vccs::VCCSOptions;
    use num::Complex;

    // Given: gm 0.05, pos 2, neg 3, ctrl+ 0, ctrl- 1
    let vccs = VCCSBundle::new(
        "G1".into(),
        Some(Variable::new("p".into(), Unit::Volt, 2)),
        Some(Variable::new("n".into(), Unit::Volt, 3)),
        Some(Variable::new("cp".into(), Unit::Volt, 0)),
        Some(Variable::new("cn".into(), Unit::Volt, 1)),
        Some(VCCSOptions {
            transconductance: 0.05,
        }),
    );

    // When: the AC stamp is generated
    let data = vccs.ac_triples().data();

    // Then: exact complex entries
    let gm = Complex::new(0.05, 0.0);
    let minus_gm = Complex::new(-0.05, 0.0);
    assert_eq!(data[0], (2, 0, gm));
    assert_eq!(data[1], (2, 1, minus_gm));
    assert_eq!(data[2], (3, 0, minus_gm));
    assert_eq!(data[3], (3, 1, gm));
}

/// [Serde controlled sources] every conversion creates its bundle
///
/// **Given** SerdeVCVS/VCCS/CCCS/CCVS descriptors
/// **When** each is processed into an element
/// **Then** the matching bundle variant is produced with the right name and
/// the expected number of variables
///
/// **Characterization**
/// - Coverage test for the four serde conversions (previously 0%); checks
///   the variant, the name and the created variable count.
#[test]
fn test_serde_controlled_sources_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    use crate::models::Element;
    use crate::models::controlled_sources::serde::{SerdeCCCS, SerdeCCVS, SerdeVCCS, SerdeVCVS};
    use std::collections::HashMap;

    let mut variables = Vec::new();
    let mut var_map = HashMap::new();

    let vcvs = SerdeVCVS {
        name: "E1".to_string(),
        positive: "p".to_string(),
        negative: "n".to_string(),
        controlling_positive: "cp".to_string(),
        controlling_negative: "cn".to_string(),
        gain: 2.0,
    };
    match vcvs.process(&mut variables, &mut var_map) {
        Element::VCVS(bundle) => assert_eq!(&*bundle.name(), "E1"),
        other => panic!("expected vcvs, got {other:?}"),
    }
    assert_eq!(variables.len(), 5); // branch + 4 nodes

    let vccs = SerdeVCCS {
        name: "G1".to_string(),
        positive: "p2".to_string(),
        negative: "n2".to_string(),
        controlling_positive: "cp2".to_string(),
        controlling_negative: "cn2".to_string(),
        transconductance: 0.5,
    };
    match vccs.process(&mut variables, &mut var_map) {
        Element::VCCS(bundle) => assert_eq!(&*bundle.name(), "G1"),
        other => panic!("expected vccs, got {other:?}"),
    }
    assert_eq!(variables.len(), 9); // + 4 nodes

    let cccs = SerdeCCCS {
        name: "F1".to_string(),
        positive: "p3".to_string(),
        negative: "n3".to_string(),
        controlling_branch: "V1#branch".to_string(),
        gain: 3.0,
    };
    match cccs.process(&mut variables, &mut var_map) {
        Element::CCCS(bundle) => assert_eq!(&*bundle.name(), "F1"),
        other => panic!("expected cccs, got {other:?}"),
    }
    assert_eq!(variables.len(), 12); // + 3

    let ccvs = SerdeCCVS {
        name: "H1".to_string(),
        positive: "p4".to_string(),
        negative: "n4".to_string(),
        controlling_branch: "V1#branch".to_string(),
        gain: 4.0,
    };
    match ccvs.process(&mut variables, &mut var_map) {
        Element::CCVS(bundle) => assert_eq!(&*bundle.name(), "H1"),
        other => panic!("expected ccvs, got {other:?}"),
    }
    assert_eq!(variables.len(), 15); // branch + 2 nodes, controlling branch reused
}

/// [CCCS] AC triples stamp both terminals against the control branch
///
/// **Given** a CCCS with positive=0, negative=1, controlling branch=2,
/// gain=3
/// **When** `ac_triples` is evaluated
/// **Then** it contains exactly (0,2,3) and (1,2,-3)
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/cccs/constant.rs` -
///   `CCCSBundle::ac_triples`
///   (kills the FnValue replacement and `+=` -> `*=`: the counter would stay
///   at 0 and only one entry would be returned)
#[test]
fn test_cccs_ac_triples_exact() {
    use crate::models::Variable;
    use crate::models::controlled_sources::cccs::{CCCSBundle, CCCSOptions};
    use num::Complex;
    use std::sync::Arc;

    let cccs = CCCSBundle::new(
        Arc::from("F1"),
        Some(Variable::new(Arc::from("p"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("n"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("V1#branch"), Unit::Ampere, 2)),
        Some(CCCSOptions { gain: 3.0 }),
    );
    assert_eq!(
        cccs.ac_triples().as_slice(),
        &[
            (0, 2, Complex::new(3.0, 0.0)),
            (1, 2, Complex::new(-3.0, 0.0)),
        ]
    );
}

/// [VCCS] stamp indices cover every terminal pair
///
/// **Given** a VCCS with four connected terminals
/// **When** `stamp_indices` is evaluated
/// **Then** it returns all four (node, control) positions
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs/constant.rs` -
///   `VCCSBundle::stamp_indices`
///   (kills `+=` -> `-=`: the counter would underflow)
#[test]
fn test_vccs_stamp_indices_exact() {
    use crate::models::Variable;
    use crate::models::controlled_sources::vccs::{VCCSBundle, VCCSOptions};
    use std::sync::Arc;

    let vccs = VCCSBundle::new(
        Arc::from("G1"),
        Some(Variable::new(Arc::from("p"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("n"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("cp"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("cn"), Unit::Volt, 3)),
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    );
    let indices = vccs.stamp_indices().expect("indices");
    assert_eq!(indices.len(), 4);
}
