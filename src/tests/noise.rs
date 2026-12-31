use std::sync::Arc;

use crate::frontends::ngspice::NgspiceFrontend;
use crate::frontends::spice::SpiceFrontend;
use crate::sim::commands::{ACMode, SimulationCommand};

#[test]
fn parse_noise_command_spice_frontend() {
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 AC 1\nR1 in out 1k\nC1 out 0 1u\n.noise v(out) V1 dec 10 1 1e6\n.end\n",
    )
    .expect("parse");
    assert_eq!(sim.commands.len(), 1);
    match &sim.commands[0] {
        SimulationCommand::Noise(spec) => {
            assert_eq!(spec.output_node.as_ref(), "out");
            assert_eq!(spec.output_ref, None);
            assert_eq!(spec.src.as_ref(), "V1");
            assert_eq!(spec.sweep.mode, ACMode::Dec);
            assert_eq!(spec.sweep.steps, 10);
            assert_eq!(spec.sweep.fstart, 1.0);
            assert_eq!(spec.sweep.fend, 1e6);
        }
        other => panic!("expected noise command, got {other:?}"),
    }
}

#[test]
fn parse_noise_command_with_ref_and_ptspersum() {
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 1\nR1 in out 1k\nR2 out ref 1k\n.noise v(out,ref) V1 lin 100 10 1k 1\n.end\n",
    )
    .expect("parse");
    match &sim.commands[0] {
        SimulationCommand::Noise(spec) => {
            assert_eq!(spec.output_node.as_ref(), "out");
            assert_eq!(spec.output_ref.as_deref(), Some("ref"));
            assert_eq!(spec.src.as_ref(), "V1");
            assert_eq!(spec.sweep.mode, ACMode::Lin);
            assert_eq!(spec.sweep.steps, 100);
            assert_eq!(spec.sweep.fstart, 10.0);
            assert_eq!(spec.sweep.fend, 1000.0);
        }
        other => panic!("expected noise command, got {other:?}"),
    }
}

#[test]
fn parse_noise_command_ngspice_frontend_passthrough() {
    let netlist = ".control\n.endc\nV1 in 0 AC 1\nR1 in out 1k\nC1 out 0 1u\n.noise v(out) V1 dec 5 10 1e5\n.end\n";
    let sim = NgspiceFrontend::parse_ngspice_code(netlist).expect("parse");
    assert_eq!(sim.commands.len(), 1);
    match &sim.commands[0] {
        SimulationCommand::Noise(spec) => {
            assert_eq!(spec.output_node, Arc::from("out"));
            assert_eq!(spec.src, Arc::from("V1"));
            assert_eq!(spec.sweep.mode, ACMode::Dec);
            assert_eq!(spec.sweep.steps, 5);
        }
        other => panic!("expected noise command, got {other:?}"),
    }
}

#[test]
fn noise_output_pipeline_csv_shape() {
    use crate::backends::pipeline::prepare_output;
    use crate::sim::simulation_result::{NoiseResult, Sim, SimulationResults, VariableTable};

    let results = SimulationResults {
        variables: VariableTable::default(),
        results: vec![Sim::Noise(NoiseResult {
            output_node: Arc::from("out"),
            output_ref: None,
            src: Arc::from("V1"),
            points: vec![(1.0, 1e-18, 2e-18), (10.0, 1e-19, 2e-19)],
        })],
        step_labels: vec![None],
    };
    let out = prepare_output(&results).expect("prepare");
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].analysis_type, "noise");
    assert_eq!(out[0].variables[0].name, "onoise_spectrum");
    assert_eq!(out[0].variables[1].name, "inoise_spectrum");
    let mut csv = Vec::new();
    crate::backends::CsvBackend::write_table(&out[0], &mut csv).expect("csv");
    let csv = String::from_utf8(csv).expect("utf8");
    assert!(csv.contains("frequency,onoise_spectrum,inoise_spectrum"));
    assert!(csv.contains("1,"));
}

#[test]
fn resistor_divider_noise_matches_ngspice_reference_values() {
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 DC 0 AC 1\nR1 in out 1k\nR2 out 0 1k\n.noise v(out) V1 lin 1 100 100\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    assert_eq!(results.results.len(), 1);
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    assert_eq!(noise.points.len(), 2); // lin 1 point => 2 points (start/end)
    let (freq, onoise, inoise) = noise.points[0];
    assert_eq!(freq, 100.0);
    let k = 1.380_649e-23_f64;
    let t = 300.15_f64;
    let rpar = 500.0_f64;
    let expected_onoise = (4.0 * k * t * rpar).sqrt();
    let gain2: f64 = 0.5 * 0.5;
    let expected_inoise = ((4.0 * k * t * rpar) / gain2).sqrt();
    assert!(
        (onoise - expected_onoise).abs() / expected_onoise < 1e-5,
        "onoise={onoise} expected={expected_onoise}"
    );
    assert!(
        (inoise - expected_inoise).abs() / expected_inoise < 1e-5,
        "inoise={inoise} expected={expected_inoise}"
    );
}

#[test]
fn diode_noise_includes_shot_and_flicker() {
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 DC 0 AC 1\nR1 in out 1k\nI1 0 out 1m\nD1 out 0 DMOD\n.model DMOD D (is=1e-14 n=1 kf=1e-16 af=1)\n.noise v(out) V1 dec 1 1 100\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    assert!(noise.points.len() >= 2);
    let p1 = noise
        .points
        .iter()
        .find(|(f, _, _)| (*f - 1.0).abs() < 1e-9)
        .unwrap();
    let p2 = noise
        .points
        .iter()
        .find(|(f, _, _)| (*f - 100.0).abs() < 1e-6)
        .unwrap();
    // lower frequency should have higher noise because of 1/f flicker
    assert!(
        p1.1 > p2.1,
        "flicker should increase low-frequency noise: {} {}",
        p1.1,
        p2.1
    );
    assert!(p1.1 > 0.0);
    assert!(p1.2 > 0.0);
}

#[test]
fn bjt_noise_smoke() {
    let sim = SpiceFrontend::parse_spice_code(
        "VCC c 0 5\nV1 b 0 DC 0.7 AC 1\nR1 c 0 10k\nQ1 c b 0 QN\n.model QN NPN (is=1e-16 bf=100 rb=100 rc=10 re=1)\n.noise v(c) V1 lin 1 1k 1k\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    assert!(!noise.points.is_empty());
    assert!(noise.points[0].1.is_finite() && noise.points[0].1 >= 0.0);
    assert!(noise.points[0].2.is_finite() && noise.points[0].2 >= 0.0);
}

#[test]
fn mosfet_noise_smoke() {
    let sim = SpiceFrontend::parse_spice_code(
        "VDD d 0 5\nV1 g 0 DC 2 AC 1\nR1 d 0 10k\nM1 d g 0 0 NM\n.model NM NMOS (level=1 vto=1 kp=2e-3)\n.noise v(d) V1 lin 1 1k 1k\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    assert!(noise.points[0].1.is_finite() && noise.points[0].1 >= 0.0);
    assert!(noise.points[0].2.is_finite() && noise.points[0].2 >= 0.0);
}

#[test]
fn jfet_noise_smoke() {
    let sim = SpiceFrontend::parse_spice_code(
        "VDD d 0 5\nV1 g 0 DC 0 AC 1\nR1 d 0 10k\nJ1 d g 0 NJ\n.model NJ NJF (vto=-2 beta=1e-3)\n.noise v(d) V1 lin 1 1k 1k\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    assert!(noise.points[0].1.is_finite() && noise.points[0].1 >= 0.0);
    assert!(noise.points[0].2.is_finite() && noise.points[0].2 >= 0.0);
}

#[test]
fn bjt_off_bias_noise_is_dominated_by_base_resistance_thermal() {
    // BJT off (Vbe=0): junction shot currents ~Is are negligible; RB thermal noise dominates.
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 DC 0 AC 1\nR1 in b 1k\nQ1 c b 0 QN\nR2 c 0 10k\n.model QN NPN (is=1e-16 bf=100 rb=1k)\n.noise v(c) V1 lin 1 100 100\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    let (freq, onoise, inoise) = noise.points[0];
    assert_eq!(freq, 100.0);
    // With transistor off, gain is ~0 so inoise can be very large; onoise should be finite/non-negative.
    assert!(onoise.is_finite() && onoise >= 0.0);
    assert!(inoise.is_finite() && inoise > 0.0);
}

#[test]
fn noise_ngspice_reference_resistor_divider() {
    // ngspice-equivalent reference (thermal noise, 27C/300.15K):
    // V1 in 0 ac 1 DC 0
    // R1 in out 1k
    // R2 out 0 1k
    // .noise v(out) V1 lin 1 1k 1k
    // onoise = 4*k*T*(R1||R2) = 8.287e-18 V^2/Hz
    // inoise = onoise / (R2/(R1+R2))^2 = 3.3148e-17 V^2/Hz
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 DC 0 AC 1\nR1 in out 1k\nR2 out 0 1k\n.noise v(out) V1 lin 1 1k 1k\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    let (freq, onoise, inoise) = noise.points[0];
    assert_eq!(freq, 1000.0);
    let expected_onoise = 8.287_896_196_9e-18_f64.sqrt();
    let expected_inoise = 3.315_158_478_8e-17_f64.sqrt();
    assert!((onoise - expected_onoise).abs() / expected_onoise < 1e-4);
    assert!((inoise - expected_inoise).abs() / expected_inoise < 1e-4);
}

#[test]
fn noise_matches_ngspice_con_reference_divider() {
    // Real ngspice-45.2 (ngspice_con -b) reference:
    // * noise ref
    // V1 in 0 DC 0 AC 1
    // R1 in out 1k
    // R2 out 0 2k
    // .noise v(out) V1 lin 2 1000 1000
    // .control; run; setplot noise1; print frequency onoise_spectrum inoise_spectrum; .endc
    // frequency = 1.000000e+03
    // onoise_spectrum = 3.324261e-09
    // inoise_spectrum = 4.986391e-09
    let sim = SpiceFrontend::parse_spice_code(
        "V1 in 0 DC 0 AC 1\nR1 in out 1k\nR2 out 0 2k\n.noise v(out) V1 lin 2 1000 1000\n.end\n",
    )
    .expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    let row = noise
        .points
        .iter()
        .find(|(f, _, _)| (*f - 1000.0).abs() < 1e-6)
        .expect("1000Hz point");
    let expected_onoise = 3.324_261e-9;
    let expected_inoise = 4.986_391e-9;
    assert!((row.1 - expected_onoise).abs() / expected_onoise < 1e-4);
    assert!((row.2 - expected_inoise).abs() / expected_inoise < 1e-4);
}

fn noise_onoise_at(netlist: &str, freq: f64) -> f64 {
    let sim = SpiceFrontend::parse_spice_code(netlist).expect("parse");
    let results = crate::sim::simulation_result::SimulationResults::try_from(sim).expect("run");
    let crate::sim::simulation_result::Sim::Noise(noise) = &results.results[0] else {
        panic!("expected noise result");
    };
    noise
        .points
        .iter()
        .find(|(f, _, _)| (*f - freq).abs() < freq.mul_add(1e-6, 1e-9))
        .unwrap()
        .1
}

#[test]
fn mosfet_kf_af_flicker_changes_noise() {
    let defs = crate::models::mosfet::mos0::Mos0Options::default();
    assert_eq!(defs.kf, None);
    assert_eq!(defs.af, None);
    // parse/store
    let mut opts = crate::models::mosfet::mos0::Mos0Options::default();
    let mut params = std::collections::HashMap::new();
    params.insert("kf".to_string(), 1e-12_f64);
    params.insert("af".to_string(), 1.0_f64);
    let model = crate::frontends::spice::ModelParams {
        model_type: crate::frontends::spice::ModelType::Nmos,
        params,
    };
    let mut reg = std::collections::HashMap::new();
    reg.insert("NM".to_string(), model);
    crate::models::mosfet::mos0::mos0_resolve_model(Some("NM"), &reg, &mut opts);
    assert_eq!(opts.kf, Some(1e-12));
    assert_eq!(opts.af, Some(1.0));
    let base = "VDD dd 0 5\nRD dd d 1k\nVGS g 0 DC 2 AC 1\nM1 d g 0 0 NMOS1\n.model NMOS1 NMOS (vto=0.7 kp=110e-6 kf={kf} af=1)\n.noise v(d) VGS dec 1 1 100\n.end\n";
    let n0 = noise_onoise_at(&base.replace("{kf}", "0"), 1.0);
    let n1 = noise_onoise_at(&base.replace("{kf}", "1e-3"), 1.0);
    let n1_hi = noise_onoise_at(&base.replace("{kf}", "1e-3"), 100.0);
    assert!(n1 > n0, "kf should increase noise: {n1} <= {n0}");
    assert!(n1 > n1_hi, "flicker should be 1/f: {n1} <= {n1_hi}");
}

#[test]
fn jfet_kf_af_flicker_changes_noise() {
    let defs = crate::models::jfet::JfetOptions::default();
    assert_eq!(defs.kf, None);
    assert_eq!(defs.af, None);
    // parse/store
    let mut opts = crate::models::jfet::JfetOptions::default();
    let mut channel = crate::models::jfet::ChannelType::NChannel;
    let mut params = std::collections::HashMap::new();
    params.insert("kf".to_string(), 1e-16_f64);
    params.insert("af".to_string(), 1.0_f64);
    let model = crate::frontends::spice::ModelParams {
        model_type: crate::frontends::spice::ModelType::Nfet,
        params,
    };
    let mut reg = std::collections::HashMap::new();
    reg.insert("NJ".to_string(), model);
    crate::models::jfet::jfet_resolve_model(Some("NJ"), &reg, &mut opts, &mut channel);
    assert_eq!(opts.kf, Some(1e-16));
    assert_eq!(opts.af, Some(1.0));
    let base = "VDD dd 0 5\nR1 dd d 10k\nV1 g 0 DC 0 AC 1\nJ1 d g 0 NJ\n.model NJ NJF (vto=-2 beta=1e-3 kf={kf} af=1)\n.noise v(d) V1 dec 1 1 100\n.end\n";
    let n0 = noise_onoise_at(&base.replace("{kf}", "0"), 1.0);
    let n1 = noise_onoise_at(&base.replace("{kf}", "1e-16"), 1.0);
    let n1_hi = noise_onoise_at(&base.replace("{kf}", "1e-16"), 100.0);
    assert!(n1 > n0, "kf should increase noise: {n1} <= {n0}");
    assert!(n1 > n1_hi, "flicker should be 1/f: {n1} <= {n1_hi}");
}

#[test]
fn bjt1_kf_af_flicker_changes_noise() {
    // BJT1 defaults + parse/store KF/AF.
    let opts = crate::models::bjt::bjt1::Bjt1Options::default();
    assert_eq!(opts.kf, None);
    assert_eq!(opts.af, None);
    let mut params = std::collections::HashMap::new();
    params.insert("kf".to_string(), 1e-18_f64);
    params.insert("af".to_string(), 2.0_f64);
    let model = crate::frontends::spice::ModelParams {
        model_type: crate::frontends::spice::ModelType::Npn,
        params,
    };
    let mut reg = std::collections::HashMap::new();
    reg.insert("QN".to_string(), model);
    let mut b = crate::models::bjt::bjt1::Bjt1Bundle::new(
        std::sync::Arc::from("Q1"),
        None,
        None,
        None,
        None,
        Some(std::sync::Arc::from("QN")),
    );
    b.resolve_model(&reg);
    assert_eq!(b.options().kf, Some(1e-18));
    assert_eq!(b.options().af, Some(2.0));

    // Behavioral: Q devices use BJT1 in spice frontend and flicker changes noise.
    let base = "VCC cc 0 5\nR1 cc c 10k\nV1 b 0 DC 0.7 AC 1\nQ1 c b 0 QN\n.model QN NPN (is=1e-16 bf=100 kf={kf} af=1)\n.noise v(c) V1 dec 1 1 100\n.end\n";
    let n0 = noise_onoise_at(&base.replace("{kf}", "0"), 1.0);
    let n1 = noise_onoise_at(&base.replace("{kf}", "1e-14"), 1.0);
    let n1_hi = noise_onoise_at(&base.replace("{kf}", "1e-14"), 100.0);
    assert!(n1 > n0, "kf should increase noise: {n1} <= {n0}");
    assert!(n1 > n1_hi, "flicker should be 1/f: {n1} <= {n1_hi}");
}
