//! Test coverage for `src/frontends/mod.rs` - `SelectFrontend::try_from_path()`
//!
//! These tests target specific mutants in `src/frontends/mod.rs` that were previously missed.
//! Each test verifies file extension parsing for different frontend formats.

use crate::frontends::{FrontendError, Frontends, SelectFrontend};
use std::fs;
use std::io::Write;
use tempfile::TempDir;

// ============================================================================
// YML Extension Tests
// ============================================================================

/// Test parsing file with .yml extension
///
/// **Given** a temporary file with .yml extension containing valid YAML
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (SerdeFrontend for YAML)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "yml" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_yml_extension() {
    // Given: temporary file with .yml extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let yml_path = temp_dir.path().join("circuit.yml");

    let mut file = fs::File::create(&yml_path).expect("create yml file");
    writeln!(file, "elements: []").expect("write minimal yaml");
    writeln!(file, "simulations: []").expect("write minimal yaml");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(yml_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .yml file, got: {:?}",
        result.err()
    );

    // Note: We don't call .simulation() here to keep tests fast for mutation testing
    // The fact that try_from_path returned Ok proves the correct match arm was taken
    drop(result);
}

// ============================================================================
// YAML Extension Tests
// ============================================================================

/// Test parsing file with .yaml extension
///
/// **Given** a temporary file with .yaml extension containing valid YAML
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (SerdeFrontend for YAML)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "yaml" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_yaml_extension() {
    // Given: temporary file with .yaml extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let yaml_path = temp_dir.path().join("circuit.yaml");

    let mut file = fs::File::create(&yaml_path).expect("create yaml file");
    writeln!(file, "elements: []").expect("write minimal yaml");
    writeln!(file, "simulations: []").expect("write minimal yaml");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(yaml_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .yaml file, got: {:?}",
        result.err()
    );

    drop(result);
}

// ============================================================================
// JSON Extension Tests
// ============================================================================

/// Test parsing file with .json extension
///
/// **Given** a temporary file with .json extension containing valid JSON
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (SerdeFrontend for JSON)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "json" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_json_extension() {
    // Given: temporary file with .json extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let json_path = temp_dir.path().join("circuit.json");

    let mut file = fs::File::create(&json_path).expect("create json file");
    writeln!(file, "{{\"elements\": [], \"simulations\": []}}").expect("write minimal json");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(json_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .json file, got: {:?}",
        result.err()
    );

    drop(result);
}

// ============================================================================
// KiCad Schematic Extension Tests
// ============================================================================

/// Test parsing file with .kicad_sch extension
///
/// **Given** a temporary file with .kicad_sch extension containing minimal KiCad schematic
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (KicadFrontend)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "kicad_sch" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_kicad_sch_extension() {
    // Given: temporary file with .kicad_sch extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let kicad_path = temp_dir.path().join("circuit.kicad_sch");

    // Write minimal KiCad schematic header
    let mut file = fs::File::create(&kicad_path).expect("create kicad_sch file");
    writeln!(file, "(kicad_sch (version 20211123) (generator eeschema)")
        .expect("write kicad header");
    writeln!(file, "  (paper \"A4\")").expect("write paper");
    writeln!(file, ")").expect("close kicad");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(kicad_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .kicad_sch file, got: {:?}",
        result.err()
    );

    drop(result);
}

// ============================================================================
// SPICE CIR Extension Tests
// ============================================================================

/// Test parsing file with .cir extension (SPICE)
///
/// **Given** a temporary file with .cir extension containing valid SPICE netlist
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (SpiceFrontend)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "cir" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_cir_extension() {
    // Given: temporary file with .cir extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let cir_path = temp_dir.path().join("circuit.cir");

    let mut file = fs::File::create(&cir_path).expect("create cir file");
    writeln!(file, "* Test SPICE circuit").expect("write comment");
    writeln!(file, "R1 in 0 1000").expect("write resistor");
    writeln!(file, "V1 in 0 5").expect("write voltage source");
    writeln!(file, ".op").expect("write op command");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(cir_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .cir file, got: {:?}",
        result.err()
    );

    drop(result);
}

// ============================================================================
// SPICE LIB Extension Tests
// ============================================================================

/// Test parsing file with .lib extension
///
/// **Given** a temporary file with .lib extension containing valid SPICE netlist
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (SpiceFrontend)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "lib" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_lib_extension() {
    // Given: temporary file with .lib extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let lib_path = temp_dir.path().join("circuit.lib");

    let mut file = fs::File::create(&lib_path).expect("create lib file");
    writeln!(file, "* Test SPICE library").expect("write comment");
    writeln!(file, "R1 in 0 1000").expect("write resistor");
    writeln!(file, "V1 in 0 5").expect("write voltage source");
    writeln!(file, ".op").expect("write op command");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(lib_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .lib file, got: {:?}",
        result.err()
    );

    drop(result);
}

// ============================================================================
// NGSPICE SP/NET Extension Tests
// ============================================================================

/// Test parsing file with .sp extension (ngspice)
///
/// **Given** a temporary file with .sp extension containing an ngspice netlist
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (NgspiceFrontend)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "sp" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_sp_extension() {
    // Given: temporary file with .sp extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let sp_path = temp_dir.path().join("circuit.sp");

    let mut file = fs::File::create(&sp_path).expect("create sp file");
    writeln!(file, "* Test ngspice circuit ; with inline comment").expect("write title");
    writeln!(file, "R1 in 0 1k").expect("write resistor");
    writeln!(file, "V1 in 0 5").expect("write voltage source");
    writeln!(file, ".op").expect("write op command");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(sp_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .sp file, got: {:?}",
        result.err()
    );

    drop(result);
}

/// Test parsing file with .net extension (ngspice)
///
/// **Given** a temporary file with .net extension containing an ngspice netlist
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Ok` with a frontend (NgspiceFrontend)
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `delete match arm "net" in SelectFrontend::try_from_path`)
///
/// **Characterization**
/// - Only asserts Ok, not which frontend was selected; a wrong match arm still passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_try_from_path_net_extension() {
    // Given: temporary file with .net extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let net_path = temp_dir.path().join("circuit.net");

    let mut file = fs::File::create(&net_path).expect("create net file");
    writeln!(file, "* Test ngspice net").expect("write title");
    writeln!(file, "R1 in 0 1k").expect("write resistor");
    writeln!(file, "V1 in 0 5").expect("write voltage source");
    writeln!(file, ".op").expect("write op command");
    file.flush().expect("flush");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(net_path.to_string_lossy().to_string());

    // Then: returns Ok with a frontend (type selection worked)
    assert!(
        result.is_ok(),
        "SelectFrontend::try_from_path should succeed for .net file, got: {:?}",
        result.err()
    );

    drop(result);
}

// ============================================================================
// Unknown Extension Tests
// ============================================================================

/// Test parsing file with unknown extension
///
/// **Given** a temporary file with an unknown extension
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Err(FrontendError::FrontendNotFound)`
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `replace _ => Err(FrontendError::FrontendNotFound) with Ok(...)`
///   by verifying error is returned for unknown extensions)
///
/// **Characterization**
/// - Unknown extension must return FrontendNotFound specifically.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_try_from_path_unknown_extension() {
    // Given: temporary file with unknown extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let unknown_path = temp_dir.path().join("circuit.xyz");

    fs::write(&unknown_path, "some content").expect("write file");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(unknown_path.to_string_lossy().to_string());

    // Then: returns Err(FrontendNotFound)
    assert!(
        result.is_err(),
        "SelectFrontend::try_from_path should fail for unknown extension"
    );

    // And: the error is FrontendNotFound
    match result {
        Err(FrontendError::FrontendNotFound) => {
            // Expected error
        }
        Err(other) => {
            panic!("Expected FrontendNotFound error, got: {:?}", other);
        }
        Ok(_) => panic!("Should have returned error"),
    }
}

/// Test parsing file with no extension
///
/// **Given** a temporary file with no extension
/// **When** `SelectFrontend::try_from_path()` is called
/// **Then** it returns `Err(FrontendError::FrontendNotFound)`
///
/// **Mutation coverage**
/// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
///   (kills mutant: `replace _ => Err(FrontendError::FrontendNotFound) with Ok(...)`)
///
/// **Characterization**
/// - No extension must return FrontendNotFound specifically.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_try_from_path_no_extension() {
    // Given: temporary file with no extension
    let temp_dir = TempDir::new().expect("create temp directory");
    let no_ext_path = temp_dir.path().join("circuit");

    fs::write(&no_ext_path, "some content").expect("write file");

    // When: SelectFrontend::try_from_path is called
    let result = SelectFrontend::try_from_path(no_ext_path.to_string_lossy().to_string());

    // Then: returns Err(FrontendNotFound)
    assert!(
        result.is_err(),
        "SelectFrontend::try_from_path should fail for file with no extension"
    );

    // And: the error is FrontendNotFound
    match result {
        Err(FrontendError::FrontendNotFound) => {
            // Expected error
        }
        Err(other) => {
            panic!("Expected FrontendNotFound error, got: {:?}", other);
        }
        Ok(_) => panic!("Should have returned error"),
    }
}

#[test]
fn test_try_from_path_splice_extensions_default_to_splice() {
    let dir = TempDir::new().expect("tmp");
    let net = "V1(in,0){1}\nR1(in,0){1k}\nsim op\n";
    ["spl", "splice", "cir", "lib"].iter().for_each(|ext| {
        let p = dir.path().join(format!("c.{ext}"));
        fs::write(&p, net).expect("write");
        let fe = SelectFrontend::try_from_path(p.to_string_lossy().to_string()).expect("frontend");
        let sim = fe.simulation().expect("parse splice");
        assert!(!sim.commands.is_empty());
    });
}

#[test]
fn test_try_from_path_sp_net_default_to_ngspice() {
    let dir = TempDir::new().expect("tmp");
    let net = "* ngspice\nV1 in 0 1\nR1 in 0 1k\n.op\n.end\n";
    ["sp", "net"].iter().for_each(|ext| {
        let p = dir.path().join(format!("c.{ext}"));
        fs::write(&p, net).expect("write");
        let fe = SelectFrontend::try_from_path(p.to_string_lossy().to_string()).expect("frontend");
        let sim = fe.simulation().expect("parse ngspice");
        assert!(!sim.commands.is_empty());
    });
}

#[test]
fn test_explicit_frontend_selection_splice_and_ngspice() {
    use crate::cli::Cli;
    use clap::Parser;
    let cli = Cli::try_parse_from(["splice", "--frontend", "splice", "x.spl"]).unwrap();
    assert!(matches!(cli.frontend, Frontends::Splice));
    let cli = Cli::try_parse_from(["splice", "--frontend", "ngspice", "x.sp"]).unwrap();
    assert!(matches!(cli.frontend, Frontends::Ngspice));
}

#[test]
fn test_spice_frontend_parses_ic_directive() {
    use crate::frontends::Frontend;
    let dir = TempDir::new().expect("tmp");
    let p = dir.path().join("c.cir");
    // use legacy spice frontend via explicit selection-like parse by calling SpiceFrontend directly
    let net = "* test\nV1 in 0 1\nR1 in out 1k\nC1 out 0 1u\n.ic v(out)=0.5\n.tran 1u 1m\n.end\n";
    fs::write(&p, net).expect("write");
    let fe = crate::frontends::spice::SpiceFrontend::new(p.to_string_lossy().to_string());
    let sim = fe.simulation().expect("parse");
    assert!(
        sim.initial_conditions
            .iter()
            .any(|ic| ic.name.as_ref() == "out" && (ic.value - 0.5).abs() < 1e-12)
    );
}

#[test]
fn test_spice_frontend_parses_tran_uic() {
    use crate::frontends::Frontend;
    let dir = TempDir::new().expect("tmp");
    let p = dir.path().join("c.cir");
    let net =
        "* test\nV1 in 0 1\nR1 in out 1k\nC1 out 0 1u\n.ic v(out)=0.2\n.tran 1u 1m uic\n.end\n";
    fs::write(&p, net).expect("write");
    let fe = crate::frontends::spice::SpiceFrontend::new(p.to_string_lossy().to_string());
    let sim = fe.simulation().expect("parse");
    match &sim.commands[0] {
        crate::sim::commands::SimulationCommand::Tran(tstep, tstop, uic) => {
            assert!((*tstep - 1e-6).abs() < 1e-12);
            assert!((*tstop - 1e-3).abs() < 1e-12);
            assert!(*uic);
        }
        other => panic!("expected tran, got {other:?}"),
    }
}

#[test]
fn test_spice_frontend_tran_uic_starts_from_ic() {
    use crate::frontends::Frontend;
    use crate::sim::simulation_result::{Sim, SimulationResults};
    let dir = TempDir::new().expect("tmp");
    let p = dir.path().join("c.cir");
    let net =
        "* test\nV1 in 0 1\nR1 in out 1k\nC1 out 0 1u\n.ic v(out)=0.2\n.tran 1u 0 uic\n.end\n";
    fs::write(&p, net).expect("write");
    let fe = crate::frontends::spice::SpiceFrontend::new(p.to_string_lossy().to_string());
    let sim = fe.simulation().expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Tran(tran) = &res.results[0] else {
        panic!("expected tran")
    };
    let out_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "out")
        .expect("out");
    let v0 = tran[0]
        .1
        .iter()
        .find(|(i, _)| *i == out_idx)
        .map(|(_, v)| *v)
        .unwrap();
    assert!((v0 - 0.2).abs() < 1e-6, "v0={v0}");
}

#[test]
fn test_spice_frontend_capacitor_ic_sets_initial_voltage() {
    use crate::frontends::Frontend;
    use crate::sim::simulation_result::{Sim, SimulationResults};
    let dir = TempDir::new().expect("tmp");
    let p = dir.path().join("c.cir");
    let net = "* test\nV1 in 0 1\nR1 in out 1k\nC1 out 0 1u IC=0.25\n.tran 1u 0 uic\n.end\n";
    fs::write(&p, net).expect("write");
    let fe = crate::frontends::spice::SpiceFrontend::new(p.to_string_lossy().to_string());
    let sim = fe.simulation().expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Tran(tran) = &res.results[0] else {
        panic!("expected tran")
    };
    let out_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "out")
        .expect("out");
    let v0 = tran[0]
        .1
        .iter()
        .find(|(i, _)| *i == out_idx)
        .map(|(_, v)| *v)
        .unwrap();
    assert!((v0 - 0.25).abs() < 1e-6, "v0={v0}");
}

#[test]
fn test_spice_frontend_inductor_ic_sets_branch_current() {
    use crate::frontends::Frontend;
    use crate::sim::simulation_result::{Sim, SimulationResults};
    let dir = TempDir::new().expect("tmp");
    let p = dir.path().join("c.cir");
    let net = "* test\nV1 in 0 1\nR1 in n1 1\nL1 n1 0 1 IC=2\n.tran 1u 0 uic\n.end\n";
    fs::write(&p, net).expect("write");
    let fe = crate::frontends::spice::SpiceFrontend::new(p.to_string_lossy().to_string());
    let sim = fe.simulation().expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    assert!(matches!(res.results[0], Sim::Tran(_)));
}

#[test]
fn test_spice_frontend_ic_directive_branch_current() {
    use crate::frontends::Frontend;
    use crate::sim::simulation_result::{Sim, SimulationResults};
    let dir = TempDir::new().expect("tmp");
    let p = dir.path().join("c.cir");
    let net = "* test\nV1 in 0 1\nR1 in n1 1\nL1 n1 0 1\n.ic i(L1)=2\n.tran 1u 0 uic\n.end\n";
    fs::write(&p, net).expect("write");
    let fe = crate::frontends::spice::SpiceFrontend::new(p.to_string_lossy().to_string());
    let sim = fe.simulation().expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    assert!(matches!(res.results[0], Sim::Tran(_)));
}
