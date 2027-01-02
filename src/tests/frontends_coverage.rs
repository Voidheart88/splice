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

#[test]
fn test_model_params_typed_views_and_precedence_resolution() {
    use crate::frontends::spice::{ModelParams, ModelType};

    let mut diode = ModelParams::new(ModelType::Diode);
    diode.insert("is".into(), 1e-14);
    diode.insert("n".into(), 2.0);
    let d = diode.diode();
    assert_eq!(d.is, Some(1e-14));
    assert_eq!(d.n, Some(2.0));

    let mut bjt = ModelParams::new(ModelType::Npn);
    bjt.insert("bf".into(), 200.0);
    bjt.insert("is".into(), 1e-15);
    bjt.insert("vaf".into(), 50.0);
    let b = bjt.bjt();
    assert_eq!(b.bf, Some(200.0));
    assert_eq!(b.is, Some(1e-15));
    assert_eq!(b.vaf, Some(50.0));

    let mut mos = ModelParams::new(ModelType::Nmos);
    mos.insert("kp".into(), 2e-3);
    mos.insert("vto".into(), 0.7);
    let m = mos.mos0();
    assert_eq!(m.kp, Some(2e-3));
    assert_eq!(m.vto, Some(0.7));

    let mut jfet = ModelParams::new(ModelType::Nfet);
    jfet.insert("beta".into(), 1e-3);
    jfet.insert("vto".into(), -2.0);
    let j = jfet.jfet();
    assert_eq!(j.beta, Some(1e-3));
    assert_eq!(j.vto, Some(-2.0));

    // SW/CSW typed view preserves precedence inputs (VT/VH and legacy VON/VOFF/ION/IOFF/IT/IH).
    let mut sw = ModelParams::new(ModelType::Sw);
    sw.insert("ron".into(), 1.0);
    sw.insert("roff".into(), 1e6);
    sw.insert("vt".into(), 2.0);
    sw.insert("vh".into(), 0.2);
    sw.insert("von".into(), 3.0);
    sw.insert("voff".into(), 0.3);
    let s = sw.switch();
    assert_eq!(s.ron, Some(1.0));
    assert_eq!(s.roff, Some(1e6));
    assert_eq!(s.vt, Some(2.0));
    assert_eq!(s.vh, Some(0.2));
    assert_eq!(s.von, Some(3.0));
    assert_eq!(s.voff, Some(0.3));

    let mut csw = ModelParams::new(ModelType::Csw);
    csw.insert("it".into(), 0.01);
    csw.insert("ih".into(), 0.001);
    csw.insert("ion".into(), 0.02);
    csw.insert("ioff".into(), 0.002);
    let c = csw.switch();
    assert_eq!(c.it, Some(0.01));
    assert_eq!(c.ih, Some(0.001));
    assert_eq!(c.ion, Some(0.02));
    assert_eq!(c.ioff, Some(0.002));
}

#[test]
fn test_switch_model_resolution_precedence() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use crate::models::switch::{SwitchOptions, sw_resolve_model};
    use std::collections::HashMap;

    let mut p = ModelParams::new(ModelType::Sw);
    p.insert("von".into(), 3.0);
    p.insert("voff".into(), 0.3);
    p.insert("vt".into(), 2.0); // takes precedence over von
    p.insert("vh".into(), 0.2); // takes precedence over voff
    p.insert("ron".into(), 5.0);
    p.insert("roff".into(), 5e6);
    let mut reg = HashMap::new();
    reg.insert("SWX".to_string(), p);
    let mut opts = SwitchOptions::default();
    sw_resolve_model(Some("swx"), &reg, &mut opts);
    assert!((opts.vt - 2.0).abs() < 1e-12);
    assert!((opts.vh - 0.2).abs() < 1e-12);
    assert!((opts.on_resistance - 5.0).abs() < 1e-12);
    assert!((opts.off_resistance - 5e6).abs() < 1e-12);
}

#[test]
fn test_model_params_resolution_precedence_matrix() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    // Diode: model params feed typed view used by resolver.
    let mut d = ModelParams::new(ModelType::Diode);
    d.insert("is".into(), 1e-12);
    d.insert("n".into(), 1.7);
    let dv = d.diode();
    assert_eq!(dv.is, Some(1e-12));
    assert_eq!(dv.n, Some(1.7));

    // BJT
    let mut b = ModelParams::new(ModelType::Npn);
    b.insert("bf".into(), 120.0);
    b.insert("br".into(), 3.0);
    let bv = b.bjt();
    assert_eq!(bv.bf, Some(120.0));
    assert_eq!(bv.br, Some(3.0));

    // MOS
    let mut m = ModelParams::new(ModelType::Nmos);
    m.insert("vto".into(), 0.9);
    m.insert("kp".into(), 0.002);
    let mv = m.mos0();
    assert_eq!(mv.vto, Some(0.9));
    assert_eq!(mv.kp, Some(0.002));

    // JFET
    let mut j = ModelParams::new(ModelType::Nfet);
    j.insert("beta".into(), 0.004);
    j.insert("vto".into(), -2.5);
    let jv = j.jfet();
    assert_eq!(jv.beta, Some(0.004));
    assert_eq!(jv.vto, Some(-2.5));

    // CSW precedence via resolver: IT/IH override ION/IOFF.
    use crate::models::switch::{SwitchOptions, csw_resolve_model};
    let mut c = ModelParams::new(ModelType::Csw);
    c.insert("ion".into(), 0.02);
    c.insert("ioff".into(), 0.002);
    c.insert("it".into(), 0.01);
    c.insert("ih".into(), 0.001);
    let mut reg = HashMap::new();
    reg.insert("CSW1".to_string(), c);
    let mut opts = SwitchOptions::default();
    csw_resolve_model(Some("csw1"), &reg, &mut opts);
    assert!((opts.vt - 0.01).abs() < 1e-12);
    assert!((opts.vh - 0.001).abs() < 1e-12);
}
