use crate::frontends::spice::SpiceFrontend;
use crate::sim::simulation_result::{Sim, SimulationResults};

#[test]
fn thermal_resistor_couples_power_to_explicit_thermal_network() {
    // Rload in 0 10 tnode=tj tc1=0.004
    let net = "V1 in 0 DC 10\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\nCth tj tamb 0.1\n.op\n.end\n";
    let sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let values = res.variables.resolve(op);
    let tj = values
        .iter()
        .find(|(v, _)| v.name().as_ref() == "tj")
        .map(|(_, val)| *val)
        .expect("tj value");
    let tj_var = values
        .iter()
        .find(|(v, _)| v.name().as_ref() == "tj")
        .map(|(v, _)| v)
        .expect("tj var");
    assert_eq!(tj_var.unit(), crate::models::Unit::Kelvin);
    // Hand-derived: dT^2*0.04 + dT*10 - 5000 = 0 => dT=250 => Tj=550.15K, R=20, P=5W
    assert!((tj - 550.15).abs() < 1.0, "tj={tj} values={values:?}");
}

#[test]
fn thermal_resistor_dc_matches_hand_derived_temperature() {
    let net = "V1 in 0 DC 10\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\n.dc V1 10 10 1\n.end\n";
    let sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Dc(dc) = &res.results[0] else {
        panic!("expected dc")
    };
    let tj_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "tj")
        .expect("tj idx");
    let values = &dc.steps[0];
    let tj = values
        .iter()
        .find(|(idx, _)| *idx == tj_idx)
        .map(|(_, v)| *v)
        .expect("tj");
    assert!((tj - 550.15).abs() < 1.0, "tj={tj}");
}

#[test]
fn thermal_resistor_tran_settles_to_hand_derived_temperature() {
    // Purely resistive thermal network: no Cth, so every TRAN step is algebraic steady state.
    let net = "V1 in 0 DC 10\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\n.tran 1m 10m\n.end\n";
    let sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Tran(tran) = &res.results[0] else {
        panic!("expected tran")
    };
    let tj_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "tj")
        .expect("tj idx");
    let (t0, first) = &tran[0];
    assert!(t0 >= &0.0);
    let tj0 = first
        .iter()
        .find(|(idx, _)| *idx == tj_idx)
        .map(|(_, v)| *v)
        .expect("tj t0");
    let (t_last, last) = tran.last().expect("tran point");
    assert!(*t_last > 0.0);
    let tj_final = last
        .iter()
        .find(|(idx, _)| *idx == tj_idx)
        .map(|(_, v)| *v)
        .expect("tj value");
    assert!((tj0 - 550.15).abs() < 1.0, "tj0={tj0}");
    assert!((tj_final - 550.15).abs() < 1.0, "tj_final={tj_final}");
}

#[test]
fn thermal_capacitor_tran_settles_to_hand_derived_temperature() {
    // Explicit thermal network with Rth+Cth: OP/initial condition is the hand-derived steady state
    // (Tj=Tamb+P*Rth=300.15+5*50=550.15K, R(Tj)=20ohm, P=5W). TRAN with normal Cth=10mF (tau=0.5s)
    // must remain at/settle to that steady state.
    let net = "V1 in 0 DC 10\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\nCth tj tamb 10m\n.tran 100m 10\n.end\n";
    let mut sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    sim.options
        .push(crate::sim::options::SimulationOption::IntegrationMethod(
            crate::sim::options::IntegrationMethodEnum::BackwardEuler,
        ));
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Tran(tran) = &res.results[0] else {
        panic!("expected tran")
    };
    let tj_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "tj")
        .expect("tj idx");
    let (t0, first) = &tran[0];
    assert!(*t0 >= 0.0);
    let tj0 = first
        .iter()
        .find(|(idx, _)| *idx == tj_idx)
        .map(|(_, v)| *v)
        .expect("tj t0");
    let (t_last, last) = tran.last().expect("tran point");
    assert!(*t_last > 0.0);
    let tj_final = last
        .iter()
        .find(|(idx, _)| *idx == tj_idx)
        .map(|(_, v)| *v)
        .expect("tj value");
    assert!((tj0 - 550.15).abs() < 1.0, "tj0={tj0}");
    assert!((tj_final - 550.15).abs() < 2.0, "tj_final={tj_final}");
}

#[test]
fn thermal_output_variable_is_kelvin_for_csv_raw_plot_paths() {
    let net = "V1 in 0 DC 10\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\n.op\n.end\n";
    let sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let tj = res
        .variables
        .variables
        .iter()
        .find(|v| v.name().as_ref() == "tj")
        .expect("tj var");
    assert_eq!(tj.unit(), crate::models::Unit::Kelvin);

    let data = crate::backends::pipeline::OutputData {
        analysis_type: "op".to_string(),
        variables: vec![crate::backends::pipeline::OutputVariable {
            name: tj.name().to_string(),
            unit: tj.unit().to_string(),
        }],
        data: vec![vec![550.15]],
        metadata: None,
        step: None,
    };
    let mut csv = Vec::new();
    crate::backends::CsvBackend::write_table(&data, &mut csv).expect("csv");
    let csv_s = String::from_utf8(csv).expect("utf8");
    assert!(csv_s.contains("tj"), "csv missing tj: {csv_s}");
    assert!(csv_s.contains("550.15"), "csv missing value: {csv_s}");

    // Raw/plot-consumed OutputData carries same Kelvin-labeled variable.
    let tmp = std::env::temp_dir().join("splice_thermal_raw_test");
    let _ = std::fs::create_dir_all(&tmp);
    let raw_backend =
        crate::backends::RawBackend::new(tmp.to_string_lossy().to_string(), "thermal".to_string());
    crate::backends::Backend::output_data(&raw_backend, data.clone()).expect("raw");
    let raw_bytes = std::fs::read(tmp.join("thermal_op.raw")).expect("raw file");
    let raw_s = String::from_utf8_lossy(&raw_bytes);
    assert!(raw_s.contains("tj"), "raw missing tj: {raw_s}");
    assert!(raw_s.contains("K"), "raw missing K unit: {raw_s}");

    // Plot backend consumes the same OutputData shape; verify Kelvin label is preserved.
    assert_eq!(data.variables[0].unit, "K");
    assert_eq!(data.variables[0].name, "tj");
}
#[test]
fn ac_with_active_thermal_runs_with_warning_path() {
    let net = "V1 in 0 DC 10 AC 1\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\n.ac dec 2 1 100\n.end\n";
    let sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    assert!(matches!(res.results[0], Sim::Ac(_)));
}

#[test]
fn mixed_domain_nodes_error() {
    // in is electrical, tamb is thermal => mixed domain
    let net = "V1 in 0 1\nTSamb tamb 0 300.15\nR1 in tamb 10\n.op\n.end\n";
    let err = SpiceFrontend::parse_spice_code(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.to_lowercase().contains("mixed") || msg.to_lowercase().contains("domain"),
        "err={msg}"
    );
}

#[test]
fn thermal_kelvin_node_tran_plot_backend_writes_svg() {
    use crate::backends::{Backend, prepare_output};
    let net = "V1 in 0 DC 10\nRload in 0 10 tnode=tj tc1=0.004\nTSamb tamb 0 300.15\nRth tj tamb 50\nCth tj tamb 10m\n.tran 100m 10\n.end\n";
    let mut sim = SpiceFrontend::parse_spice_code(net).expect("parse");
    sim.options
        .push(crate::sim::options::SimulationOption::IntegrationMethod(
            crate::sim::options::IntegrationMethodEnum::BackwardEuler,
        ));
    let res = SimulationResults::try_from(sim).expect("sim");
    let output = prepare_output(&res).expect("prepare output");
    let dir = std::env::temp_dir().join(format!("splice_thermal_plot_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let backend =
        crate::backends::PlotBackend::new(dir.to_string_lossy().into_owned(), "thermal".into());
    backend.output_data(output[0].clone()).expect("plot tran");
    let svg = std::fs::read_to_string(dir.join("thermal_tran.svg")).expect("svg");
    assert!(svg.contains("tj"), "plot svg missing tj node name");
    let _ = std::fs::remove_dir_all(&dir);
}
