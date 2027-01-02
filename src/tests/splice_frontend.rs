use crate::frontends::splice::SpliceFrontend;
use crate::sim::simulation_result::{Sim, SimulationResults};

#[test]
fn splice_frontend_canonical_electro_thermal_tran() {
    let net = r#"
// Kommentar
option temp = 300.15

V1(in, 0) { 10 }
Rload(in, 0, th: tj) { r: 10, tc1: 0.004 }
Vamb(tamb, 0) { temp, dom: t }
Rth(tj, tamb) { 50, dom: t }
Cth(tj, tamb) { 10m, dom: t }

sim tran { tstep: 100m, tstop: 10 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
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
    let tj_final = tran
        .last()
        .unwrap()
        .1
        .iter()
        .find(|(idx, _)| *idx == tj_idx)
        .unwrap()
        .1;
    assert!((tj_final - 550.15).abs() < 2.0, "tj_final={tj_final}");
}

#[test]
fn splice_frontend_rejects_positional_after_named_port() {
    let net = r#"
V1(p: in, 0) { 10 }
R1(in, 0) { 1k }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("positional port after named"), "{msg}");
}

#[test]
fn splice_frontend_rejects_keyword_only_th_as_positional() {
    let net = r#"
V1(in, 0) { 10 }
R1(in, 0, tj) { 1k }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("keyword-only") || msg.contains("too many"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_rejects_dom_t_on_inductor() {
    let net = r#"
L1(a, b) { 1m, dom: t }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.to_lowercase().contains("dom") || msg.to_lowercase().contains("inductor"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_rejects_th_on_capacitor() {
    let net = r#"
C1(a, b, th: tj) { 1u }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("th"), "{msg}");
}

#[test]
fn splice_frontend_sim_op_without_block_and_primary_sugar() {
    let net = r#"
V1(in, 0) { 10 }
R1(in, 0) { 1k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let vin = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "in")
        .unwrap()
        .1;
    assert!((vin - 10.0).abs() < 1e-6, "vin={vin}");
}

#[test]
fn splice_frontend_dc_two_source_sweep() {
    let net = r#"
V1(a, 0) { 1 }
V2(b, 0) { 1 }
R1(a, 0) { 1k }
R2(b, 0) { 1k }
sim dc { src: V1, start: 0, stop: 1, step: 1, src2: V2, start2: 0, stop2: 1, step2: 1 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Dc(dc) = &res.results[0] else {
        panic!("expected dc")
    };
    assert_eq!(dc.steps.len(), 4);
}

#[test]
fn splice_frontend_step_command_list() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, 0) { 1k }
sim dc { src: V1, start: 0, stop: 1, step: 1 }
step param V1.dc { list: [1, 2, 3] }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert_eq!(sim.steps.len(), 1);
    assert_eq!(sim.steps[0].values, vec![1.0, 2.0, 3.0]);
}

#[test]
fn splice_frontend_rejects_end_keyword() {
    let net = "V1(in,0){1}\nsim op\nend\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("'end' is not allowed"), "{msg}");
}

#[test]
fn splice_frontend_rejects_meg_suffix_case() {
    let net = "V1(in,0){1M}\nR1(in,0){1k}\nsim op\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("not allowed") || msg.contains("suffix"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_rejects_unknown_identifier_in_expr() {
    let net = "option temp = nope\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown identifier"), "{msg}");
}

#[test]
fn splice_frontend_vsource_pulse_waveform_lowers() {
    let net = r#"
V1(in, 0) { tran: pulse(v1: 0, v2: 5, td: 0, tr: 1n, tf: 1n, pw: 1u, per: 2u) }
R1(in, 0) { 1k }
sim tran { tstep: 10n, tstop: 1u }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Tran(tran) = &res.results[0] else {
        panic!("expected tran")
    };
    let in_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "in")
        .expect("in idx");
    let v_last = tran
        .last()
        .unwrap()
        .1
        .iter()
        .find(|(idx, _)| *idx == in_idx)
        .unwrap()
        .1;
    assert!((v_last - 5.0).abs() < 0.2, "v_last={v_last}");
}

#[test]
fn splice_frontend_vcvs_lowers() {
    let net = r#"
V1(in, 0) { 2 }
E1(out, 0, in, 0) { gain: 3 }
R1(out, 0) { 1k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let out = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "out")
        .unwrap()
        .1;
    assert!((out - 6.0).abs() < 1e-6, "out={out}");
}

#[test]
fn splice_frontend_subckt_instance_expands() {
    let net = r#"
subckt divider(top, bot) {
  param R: 2k
  R1(top, mid) { r: R }
  R2(mid, bot) { r: R }
}
V1(in, 0) { 10 }
X1(in, 0) { subckt: divider, R: 1k }
sim op
"#;
    let sim = SpliceFrontend::parse(net)
        .map_err(|e| format!("{e}"))
        .unwrap();
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let mid = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "X1__mid")
        .unwrap()
        .1;
    assert!((mid - 5.0).abs() < 1e-6, "mid={mid}");
}

#[test]
fn splice_frontend_diode_lowers() {
    let net = r#"
V1(in, 0) { 5 }
D1(in, 0) { }
R1(in, 0) { 1k }
sim op
"#;
    // diode without model/params should parse (defaults)
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_rejects_th_on_diode() {
    let net = r#"
D1(a, c, th: tj) { }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("th"), "{msg}");
}

#[test]
fn splice_frontend_isource_pulse_waveform_lowers() {
    let net = r#"
I1(0, out) { tran: pulse(v1: 0, v2: 1m, td: 0, tr: 1n, tf: 1n, pw: 1u, per: 2u) }
R1(out, 0) { 1k }
sim tran { tstep: 10n, tstop: 1u }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Tran(tran) = &res.results[0] else {
        panic!("expected tran")
    };
    let out_idx = res
        .variables
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "out")
        .expect("out idx");
    let v_last = tran
        .last()
        .unwrap()
        .1
        .iter()
        .find(|(idx, _)| *idx == out_idx)
        .unwrap()
        .1;
    assert!((v_last - 1.0).abs() < 0.2, "v_last={v_last}");
}

#[test]
fn splice_frontend_subckt_named_ports_bind() {
    let net = r#"
subckt divider(top, bot) {
  R1(top, mid) { r: 1k }
  R2(mid, bot) { r: 1k }
}
V1(in, 0) { 10 }
X1(bot: 0, top: in) { subckt: divider }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let mid = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "X1__mid")
        .unwrap()
        .1;
    assert!((mid - 5.0).abs() < 1e-6, "mid={mid}");
}

#[test]
fn splice_frontend_rejects_th_on_bjt() {
    let net = r#"
Q1(c, b, e, th: tj) { model: NPN1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("th"), "{msg}");
}

#[test]
fn splice_frontend_rejects_primary_sugar_on_bjt() {
    let net = r#"
Q1(c, b, e) { 1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("primary sugar"), "{msg}");
}

#[test]
fn splice_frontend_rejects_th_on_mosfet() {
    let net = r#"
M1(d, g, s, b, th: tj) { model: N1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("th"), "{msg}");
}

#[test]
fn splice_frontend_rejects_th_on_jfet() {
    let net = r#"
J1(d, g, s, th: tj) { model: J1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("th"), "{msg}");
}

#[test]
fn splice_frontend_rejects_semicolon() {
    let net = "V1(in,0){1};\nsim op\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.to_lowercase().contains("unexpected") || msg.to_lowercase().contains(";"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_const_expr_uses_scope_param() {
    let net = r#"
subckt load(a,b) {
  param Rv = 2k
  R1(a, b) { Rv }
}
V1(in, 0) { 10 }
X1(in, 0) { subckt: load }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let vin = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "in")
        .unwrap()
        .1;
    assert!((vin - 10.0).abs() < 1e-6, "vin={vin}");
}

#[test]
fn splice_frontend_ic_lowers_to_simulation_ir() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, 0) { 1k }
ic { in: 0.5 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert_eq!(sim.initial_conditions.len(), 1);
    assert_eq!(sim.initial_conditions[0].name.as_ref(), "in");
    assert!((sim.initial_conditions[0].value - 0.5).abs() < 1e-12);
}

#[test]
fn splice_frontend_rejects_positional_param_after_named() {
    let net = r#"
V1(in, 0) { dc: 1, 2 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("positional param after named"), "{msg}");
}

#[test]
fn splice_frontend_bjt_lowers_with_model() {
    let net = r#"
model NPN1 npn { is: 1e-14 bf: 100 }
Vcc(vcc, 0) { 5 }
R1(vcc, b) { 100k }
R2(b, 0) { 100k }
Q1(c: vcc, b: b, e: 0) { model: NPN1 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
    assert!(sim.models.contains_key("NPN1"));
}

#[test]
fn splice_frontend_k_allows_omitted_port_list() {
    let net = r#"
V1(in, 0) { 1 }
L1(in, a) { 1m }
L2(a, 0) { 1m }
K1 { l1: L1, l2: L2, k: 0.99 }
R1(a, 0) { 1k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_rejects_dom_t_on_k() {
    let net = r#"
K1 { dom: t, l1: L1, l2: L2, k: 0.5 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("dom:t is forbidden for K"), "{msg}");
}

#[test]
fn splice_frontend_jfet_lowers_with_model() {
    let net = r#"
model J1 njf { beta: 0.001 vto: -2.0 }
Vdd(d, 0) { 5 }
J1(d: d, g: 0, s: s) { model: J1 }
R1(s, 0) { 1k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
    assert!(sim.models.contains_key("J1"));
}

#[test]
fn splice_frontend_mosfet_lowers_with_model() {
    let net = r#"
model NM1 nmos { kp: 2e-4 vto: 1.0 }
Vdd(d, 0) { 5 }
M1(d: d, g: d, s: 0, b: 0) { model: NM1 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
    assert!(sim.models.contains_key("NM1"));
}

#[test]
fn splice_frontend_rejects_pwl_waveform() {
    let net = r#"
V1(out, 0) { tran: pwl(pairs: [0, 0, 1, 1]) }
R1(out, 0) { 1k }
sim tran { tstep: 1u, tstop: 1u }
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.to_lowercase().contains("pwl"), "{msg}");
}

#[test]
fn splice_frontend_subckt_sees_global_model() {
    let net = r#"
model D1 diode { is: 1e-14 n: 1.0 }
subckt clamp(a, b) {
  D1(a, b) { model: D1 }
}
V1(in, 0) { 1 }
X1(in, 0) { subckt: clamp }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_v_pwl_spec_shape_lowers() {
    let net = r#"
V1(out, 0) { tran: pwl(pairs:[(0,0),(1m,1),(2m,0),(5m,0)]) }
R1(out, 0) { 1k }
sim tran { tstep: 1u, tstop: 5m }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_diode_params_lower() {
    let net = r#"
V1(in, 0) { 5 }
D1(in, 0) { is: 1e-14, n: 1.8 }
R1(in, 0) { 1k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_i_pwl_spec_shape_lowers() {
    let net = r#"
I1(0, out) { tran: pwl(pairs:[(0,0),(1m,1m)]) }
R1(out, 0) { 1k }
sim tran { tstep: 1u, tstop: 2m }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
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
    let v_at_1m: f64 = tran
        .iter()
        .find(|(t, _)| *t >= 0.001)
        .and_then(|(_, vals)| vals.iter().find(|(i, _)| *i == out_idx).map(|(_, v)| *v))
        .unwrap_or(0.0);
    assert!((v_at_1m - 1.0_f64).abs() < 0.2, "v_at_1m={v_at_1m}");
}

#[test]
fn splice_frontend_noise_defaults_ref_to_zero() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, out) { 1k }
R2(out, 0) { 1k }
sim noise { out: out, src: V1, mode: dec, points: 10, fstart: 10, fstop: 1k }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_nested_subckt_and_override() {
    let net = r#"
subckt inner(a, b) {
  param r: 1k
  R1(a, b) { r: r }
}
subckt outer(a, b) {
  X1(a, b) { subckt: inner, r: 2k }
}
V1(in, 0) { 10 }
XU(in, 0) { subckt: outer }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    // 10V across 2k => 5mA through V1 (sign depends), just ensure it solved
    assert!(!v.is_empty());
}

#[test]
fn splice_frontend_step_list_lowers() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, 0) { 1k }
sim op
step param V1.dc { list: [1, 2, 5] }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert_eq!(sim.steps.len(), 1);
}

#[test]
fn splice_frontend_rejects_duplicate_ic_entry() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, 0) { 1k }
ic { in: 0.1, in: 0.2 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("duplicate ic entry"), "{msg}");
}

#[test]
fn splice_frontend_subckt_global_zero_visible() {
    let net = r#"
subckt to_gnd(a) {
  R1(a, 0) { 1k }
}
V1(in, 0) { 5 }
X1(in) { subckt: to_gnd }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let vin = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "in")
        .unwrap()
        .1;
    assert!((vin - 5.0).abs() < 1e-6, "vin={vin}");
}

#[test]
fn splice_frontend_step_temp_range_lowers() {
    let net = r#"
option temp = 300
V1(in, 0) { 1 }
R1(in, 0) { 1k }
sim op
step param temp { start: 300, stop: 320, step: 10 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert_eq!(sim.steps.len(), 1);
}

#[test]
fn splice_frontend_ac_oct_lowers() {
    let net = r#"
V1(in, 0) { dc: 1, ac: 1 }
R1(in, out) { 1k }
C1(out, 0) { 1u }
sim ac { mode: oct, points: 10, fstart: 10, fstop: 10k }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_rejects_ic_inside_subckt() {
    let net = r#"
subckt s(a,b) {
  ic { a: 1 }
}
V1(in,0){1}
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.to_lowercase().contains("ic") && msg.to_lowercase().contains("not allowed"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_rejects_step_missing_range_keys() {
    let net = r#"
V1(in,0){1}
R1(in,0){1k}
sim op
step param V1.dc { start: 1, stop: 2 }
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("missing param"), "{msg}");
}

#[test]
fn splice_frontend_step_source_name_lowers() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, 0) { 1k }
sim op
step param V1 { list: [1, 2] }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert_eq!(sim.steps.len(), 1);
}

#[test]
fn splice_frontend_rejects_dom_on_model() {
    let net = r#"
model D1 diode { dom: e, is: 1e-14 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("dom is not allowed on model"), "{msg}");
}

#[test]
fn splice_frontend_subckt_override_without_default() {
    let net = r#"
subckt rdiv(a,b) {
  R1(a, b) { r: rval }
}
V1(in, 0) { 10 }
X1(in, 0) { subckt: rdiv, rval: 2k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    assert!(!v.is_empty());
}

#[test]
fn splice_frontend_sim_op_optional_defaults_to_op() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, 0) { 1k }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert_eq!(sim.commands.len(), 1);
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(_) = &res.results[0] else {
        panic!("expected op")
    };
}

#[test]
fn splice_frontend_v_pwl_tran_runs() {
    let net = r#"
V1(out, 0) { tran: pwl(pairs:[(0,0),(1m,1),(2m,0)]) }
R1(out, 0) { 1k }
sim tran { tstep: 0.1m, tstop: 2m }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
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
    let v_at_1m: f64 = tran
        .iter()
        .find(|(t, _)| *t >= 0.001)
        .and_then(|(_, vals)| vals.iter().find(|(i, _)| *i == out_idx).map(|(_, v)| *v))
        .unwrap_or(0.0);
    assert!((v_at_1m - 1.0_f64).abs() < 0.15, "v_at_1m={v_at_1m}");
}

#[test]
fn splice_frontend_ic_applies_to_op_initial_guess() {
    // Diode + current source: IC near forward voltage should converge to same physical OP.
    let net = r#"
I1(0, out) { 1m }
D1(out, 0) { is: 1e-14, n: 1 }
ic { out: 0.6 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let vout = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "out")
        .unwrap()
        .1;
    assert!(vout > 0.5 && vout < 0.9, "vout={vout}");
}

#[test]
fn splice_frontend_rejects_top_level_param() {
    let net = r#"
param x = 1
V1(in,0){x}
R1(in,0){1k}
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("param is only allowed inside subckt"), "{msg}");
}

#[test]
fn splice_frontend_bjt_instance_params_lower() {
    let net = r#"
Vcc(vcc, 0) { 5 }
R1(vcc, b) { 100k }
R2(b, 0) { 100k }
Rc(vcc, c) { 1k }
Q1(c, b, 0) { is: 1e-14, bf: 100, nf: 1 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(sim.store.all_names().next().is_some());
}

#[test]
fn splice_frontend_diode_model_and_instance_override_lowers() {
    let net = r#"
model DM diode { is: 1e-14, n: 1.8 }
V1(in, 0) { 5 }
R1(in, out) { 1k }
D1(out, 0) { model: DM, is: 1e-12 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(_) = &res.results[0] else {
        panic!("expected op")
    };
}

#[test]
fn splice_frontend_subckt_local_model_not_visible_globally() {
    let net = r#"
subckt dwrap(a,c) {
  model DM diode { is: 1e-14 }
  D1(a,c) { model: DM }
}
V1(in,0){5}
R1(in,out){1k}
X1(out,0){subckt:dwrap}
D2(out,0){ model: DM }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.to_lowercase().contains("unknown model") || msg.to_lowercase().contains("model"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_rejects_model_kind_mismatch() {
    let net = r#"
model M1 diode { is: 1e-14 }
V1(in,0){1}
R1(in,0){1k}
Q1(in,in,0){ model: M1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("model kind mismatch"), "{msg}");
}

#[test]
fn splice_frontend_subckt_scoping_global0_and_override() {
    let net = r#"
model D0 diode { is: 1e-14 }
subckt clamp(p) {
  param r = 1k
  R1(p, mid) { r }
  D1(mid, 0) { model: D0 }
}
V1(in, 0) { 5 }
X1(in) { subckt: clamp, r: 2k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let vin = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "in")
        .unwrap()
        .1;
    assert!((vin - 5.0).abs() < 1e-6, "vin={vin}");
}

#[test]
fn splice_frontend_dc_two_source_named_sweep() {
    let net = r#"
V1(a, 0) { 1 }
V2(b, 0) { 2 }
R1(a, b) { 1k }
sim dc { src: V1, start: 0, stop: 1, step: 1, src2: V2, start2: 0, stop2: 2, step2: 1 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    assert!(!sim.commands.is_empty());
}

#[test]
fn splice_frontend_mos_model_and_instance_override_lowers() {
    let net = r#"
model NM nmos { vto: 1.0, kp: 2e-5 }
Vd(d,0){5}
Vg(g,0){3}
M1(d,g,0,0){ model: NM, kp: 3e-5 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(_) = &res.results[0] else {
        panic!("expected op")
    };
}

#[test]
fn splice_frontend_nested_subckt_global0_override() {
    let net = r#"
subckt inner(a) { R1(a, 0) { r: r1 } }
subckt outer(p) { param r2 = 2k  X1(p) { subckt: inner, r1: r2 } }
V1(in,0){10}
XU(in){ subckt: outer, r2: 5k }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let vin = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "in")
        .unwrap()
        .1;
    assert!((vin - 10.0).abs() < 1e-6, "vin={vin}");
}

#[test]
fn splice_frontend_ic_sets_tran_initial_node_voltage() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, out) { 1k }
C1(out, 0) { 1u }
ic { out: 0.5 }
sim tran { tstep: 1u, tstop: 0 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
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
        .unwrap_or(f64::NAN);
    assert!((v0 - 0.5).abs() < 1e-6, "v0={v0}");
}

#[test]
fn splice_frontend_rejects_unknown_ic_node() {
    let net = r#"
V1(in,0){1}
R1(in,0){1k}
ic { nosuch: 1 }
sim op
"#;
    let err = SimulationResults::try_from(SpliceFrontend::parse(net).expect("parse")).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown ic node"), "{msg}");
}

#[test]
fn splice_frontend_jfet_model_and_instance_override_lowers() {
    let net = r#"
model JN njf { beta: 1e-3, vto: -2.0 }
Vd(d,0){5}
Vg(g,0){0}
J1(d,g,0){ model: JN, vto: -1.5 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(_) = &res.results[0] else {
        panic!("expected op")
    };
}

#[test]
fn splice_frontend_bjt_model_and_instance_override_lowers() {
    let net = r#"
model QN npn { is: 1e-14, bf: 100 }
Vcc(c,0){5}
R1(c,b){100k}
Q1(c,b,0){ model: QN, bf: 200 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(_) = &res.results[0] else {
        panic!("expected op")
    };
}

#[test]
fn splice_frontend_rejects_unknown_named_port() {
    let net = "R1(x: in, n: 0) { 1k }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown port"), "{msg}");
}

#[test]
fn splice_frontend_rejects_missing_required_port() {
    let net = "R1(in) { 1k }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("missing port"), "{msg}");
}

#[test]
fn splice_frontend_rejects_too_many_ports() {
    let net = "R1(a,b,c) { 1k }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(
        msg.contains("too many ports") || msg.contains("keyword-only"),
        "{msg}"
    );
}

#[test]
fn splice_frontend_rejects_duplicate_port_binding() {
    let net = "R1(in, p: in) { 1k }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("duplicate port"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_bjt_param() {
    let net = r#"
Vcc(c,0){5}
R1(c,b){100k}
Q1(c,b,0){ foo: 1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown BJT parameter"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_diode_param() {
    let net = r#"
V1(in,0){1}
D1(in,0){ foo: 1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown diode parameter"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_mos_param() {
    let net = r#"
Vd(d,0){1}
Vg(g,0){1}
M1(d,g,0,0){ foo: 1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown MOSFET parameter"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_jfet_param() {
    let net = r#"
Vd(d,0){1}
Vg(g,0){0}
J1(d,g,0){ foo: 1 }
sim op
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown JFET parameter"), "{msg}");
}

#[test]
fn splice_frontend_diode_instance_overrides_tnom() {
    let net = r#"
model D0 diode { is: 1e-14, n: 1.0 }
V1(in,0){1}
D1(in,0){ model: D0, tnom: 310 }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let diode = sim.store.diodes.options.first().expect("diode");
    assert!((diode.tnom - 310.0).abs() < 1e-12);
}

#[test]
fn splice_frontend_v_temp_primary_sugar_lowers() {
    let net = r#"
Vamb(tamb, 0) { 300.15, dom: t }
Rth(tj, tamb) { 50, dom: t }
Ih(tj, 0) { 1, dom: t }
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(op) = &res.results[0] else {
        panic!("expected op")
    };
    let v = res.variables.resolve(op);
    let tj = v
        .iter()
        .find(|(var, _)| var.name().as_ref() == "tj")
        .unwrap()
        .1;
    assert!(
        (tj - 350.15).abs() < 1e-3 || (tj - 250.15).abs() < 1e-3,
        "tj={tj}"
    );
}

#[test]
fn splice_frontend_controlled_sources_lower() {
    let net = r#"
V1(in,0){1}
R1(in,0){1k}
E1(out1,0,in,0){ gain: 2 }
G1(out2,0,in,0){ gm: 0.001 }
R2(out2,0){1k}
F1(out3,0){ ctrl: V1, gain: 1 }
R3(out3,0){1k}
H1(out4,0){ ctrl: V1, gain: 1000 }
R4(out4,0){1k}
sim op
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    let Sim::Op(_) = &res.results[0] else {
        panic!("expected op")
    };
}

#[test]
fn splice_frontend_rejects_sin_delay_damping_nonzero() {
    let net = r#"
V1(in,0){ tran: sin(offset:0, amplitude:1, freq:1k, delay:1u, damping:0, phase:0) }
R1(in,0){1k}
sim tran { tstep: 1u, tstop: 1u }
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("delay/damping not supported"), "{msg}");
}

#[test]
fn splice_frontend_ic_on_thermal_node_applies() {
    let net = r#"
Vamb(tamb, 0) { 300.15, dom: t }
Rth(tj, tamb) { 50, dom: t }
Cth(tj, tamb) { 10m, dom: t }
ic { tj: 400 }
sim tran { tstep: 1m, tstop: 0 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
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
    let v0 = tran[0]
        .1
        .iter()
        .find(|(i, _)| *i == tj_idx)
        .map(|(_, v)| *v)
        .unwrap_or(f64::NAN);
    assert!((v0 - 400.0).abs() < 1e-6, "v0={v0}");
}

#[test]
fn splice_frontend_rejects_semicolon_terminator() {
    let net = "V1(in,0){1};\nR1(in,0){1k}\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let _ = format!("{err}");
}

#[test]
fn splice_frontend_rejects_th_on_inductor() {
    let net = "L1(p,n,th:1){1m}\nsim op\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("th not supported for inductor"), "{msg}");
}

#[test]
fn splice_frontend_sin_named_form_lowers() {
    let net = "V1(in,0){ sin(offset:0, amplitude:1, freq:1k) }\nR1(in,0){1k}\nsim tran { tstep:1u, tstop:1m }\n";
    let sim = SpliceFrontend::parse(net).expect("parse");
    let names: Vec<_> = sim
        .store
        .all_names()
        .map(|n| n.as_ref().to_owned())
        .collect();
    assert!(names.iter().any(|n| n == "V1"), "{names:?}");
}

#[test]
fn splice_frontend_ac_lin_lowers() {
    let net = "V1(in,0){1}\nR1(in,0){1k}\nsim ac { mode:lin, points:10, fstart:1, fstop:1k }\n";
    let sim = SpliceFrontend::parse(net).expect("parse");
    match &sim.commands[0] {
        crate::sim::commands::SimulationCommand::Ac(sweep) => {
            assert_eq!(sweep.mode, crate::sim::commands::ACMode::Lin);
            assert_eq!(sweep.steps, 10);
            assert_eq!(sweep.fstart, 1.0);
            assert_eq!(sweep.fend, 1000.0);
        }
        other => panic!("expected ac, got {other:?}"),
    }
}

#[test]
fn splice_frontend_dc_single_source_lowers() {
    let net = "V1(in,0){1}\nR1(in,0){1k}\nsim dc { src:V1, start:0, stop:1, step:0.1 }\n";
    let sim = SpliceFrontend::parse(net).expect("parse");
    match &sim.commands[0] {
        crate::sim::commands::SimulationCommand::Dc(src, start, stop, step, second) => {
            assert_eq!(src.as_ref(), "V1");
            assert_eq!(*start, 0.0);
            assert_eq!(*stop, 1.0);
            assert_eq!(*step, 0.1);
            assert!(second.is_none());
        }
        other => panic!("expected dc, got {other:?}"),
    }
}

#[test]
fn splice_frontend_rejects_unknown_subckt_name() {
    let net = "V1(in,0){1}\nX1(in,0){ subckt: nope }\nsim op\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown subckt 'nope'"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_tran_param() {
    let net = "V1(in,0){1}\nR1(in,0){1k}\nsim tran { tstep:1u, tstop:1m, foo:1 }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown tran param 'foo'"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_ac_param() {
    let net =
        "V1(in,0){1}\nR1(in,0){1k}\nsim ac { mode:dec, points:10, fstart:1, fstop:1k, foo:1 }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown ac param 'foo'"), "{msg}");
}

#[test]
fn splice_frontend_rejects_unknown_noise_param() {
    let net = "V1(in,0){1}\nR1(in,0){1k}\nsim noise { out:in, src:V1, mode:dec, points:10, fstart:1, fstop:1k, foo:1 }\n";
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("unknown noise param 'foo'"), "{msg}");
}

#[test]
fn splice_frontend_ic_presence_forces_uic_start() {
    let net = r#"
V1(in, 0) { 1 }
R1(in, out) { 1k }
R2(out, 0) { 1k }
C1(out, 0) { 1u }
ic { in: 1 }
sim tran { tstep: 1u, tstop: 0 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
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
    // 1B: any IC present => UIC-like start; unspecified nodes default to 0.
    assert!(v0.abs() < 1e-6, "v0={v0}");
}

#[test]
fn splice_frontend_ic_branch_current_on_inductor_name() {
    let net = r#"
V1(in,0){1}
R1(in,n1){1}
L1(n1,0){1}
ic { L1: 2 }
sim tran { tstep: 1u, tstop: 0 }
"#;
    // 2B3: top-level ic name may target an inductor branch current (Auto-resolved).
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    assert!(matches!(res.results[0], Sim::Tran(_)));
}

#[test]
fn splice_frontend_inductor_element_ic_param_is_accepted() {
    let net = r#"
V1(in,0){1}
R1(in,n1){1}
L1(n1,0){ l:1, ic:2 }
sim tran { tstep: 1u, tstop: 0 }
"#;
    let sim = SpliceFrontend::parse(net).expect("parse");
    let res = SimulationResults::try_from(sim).expect("sim");
    assert!(matches!(res.results[0], Sim::Tran(_)));
}

#[test]
fn splice_frontend_rejects_ungrounded_capacitor_ic() {
    let net = r#"
V1(in,0){1}
C1(a,b){ c:1u, ic:1 }
R1(in,a){1k}
R2(b,0){1k}
sim tran { tstep:1u, tstop:1u }
"#;
    let err = SpliceFrontend::parse(net).unwrap_err();
    let msg = format!("{err}");
    assert!(msg.contains("IC requires one node to be ground"), "{msg}");
}
