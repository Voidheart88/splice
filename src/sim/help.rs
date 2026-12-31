use crate::help::{TopicHelp, TopicKind};

pub const TOPIC_OP: TopicHelp = TopicHelp {
    name: "op",
    kind: TopicKind::Command,
    summary: "Operating point analysis (.op)",
    aliases: &[".op", "dcop", "operating-point"],
    details: "Syntax:\n  .op\n\nDescription:\n  Computes the DC operating point (nonlinear solution with capacitors open and inductors shorted).\n\nExample:\n  .op\n\nNotes:\n  - Use as a SPICE directive in the netlist.\n  - If no analysis command is given, simulator behavior depends on frontend/default flow.",
};

pub const TOPIC_DC: TopicHelp = TopicHelp {
    name: "dc",
    kind: TopicKind::Command,
    summary: "DC sweep analysis (.dc)",
    aliases: &[".dc", "dc-sweep"],
    details: "Syntax:\n  .dc <source_name> <start> <stop> <step>\n  .dc <src1> <start1> <stop1> <step1> <src2> <start2> <stop2> <step2>\n\nDescription:\n  Sweeps one (or two nested) source values and solves DC operating point at each step.\n\nExamples:\n  .dc V1 0 5 0.1\n  .dc V1 0 5 1 V2 0 3 1\n\nNotes:\n  - Source name must match an existing independent source.",
};

pub const TOPIC_AC: TopicHelp = TopicHelp {
    name: "ac",
    kind: TopicKind::Command,
    summary: "Small-signal AC analysis (.ac)",
    aliases: &[".ac", "ac-sweep"],
    details: "Syntax:\n  .ac <dec|lin|oct> <points> <fstart> <fstop>\n\nDescription:\n  Runs small-signal frequency sweep around the DC operating point.\n\nExamples:\n  .ac dec 10 1 1Meg\n  .ac lin 100 50 1k\n\nNotes:\n  - Requires an AC excitation in the source definition (e.g. `AC 1`).\n  - Output is complex (magnitude/phase representation by backends).",
};

pub const TOPIC_TRAN: TopicHelp = TopicHelp {
    name: "tran",
    kind: TopicKind::Command,
    summary: "Transient analysis (.tran)",
    aliases: &[".tran", "transient"],
    details: "Syntax:\n  .tran <tstep> <tstop>\n\nDescription:\n  Time-domain simulation from t=0 to tstop using numerical integration and Newton solve per step.\n\nExample:\n  .tran 1u 10m\n\nNotes:\n  - UIC (use initial conditions) is not currently a supported .tran flag.\n  - Timestep may be adapted internally by the simulator.",
};

pub const TOPIC_OPTIONS: TopicHelp = TopicHelp {
    name: "options",
    kind: TopicKind::Command,
    summary: "Simulator options (.options)",
    aliases: &[".options", ".option", "option", "opts"],
    details: "Syntax:\n  .options <name>=<value> ...\n\nCommon options:\n  gmin=<S>         minimum conductance to ground (default off/0)\n  rshunt=<ohm>     shunt resistance to ground (default off)\n  reltol=<value>   Newton relative tolerance (default 1e-3)\n  abstol=<A/V>     Newton absolute tolerance (default 1e-6)\n  maxiter=<n>      Newton max iterations (default 100)\n  temp=<C>         simulation temperature (default 27C unless set)\n  method=<name>    integration method (trap/trapezoidal or gear2/bdf2)\n  autotune=<0|1>   adaptive solver tuning (default 0)\n\nExample:\n  .options reltol=1e-4 abstol=1e-9 maxiter=200 gmin=1e-12\n\nNotes:\n  - Unsupported/unknown options may be ignored depending on frontend.",
};

pub const TOPIC_TEMP: TopicHelp = TopicHelp {
    name: "temp",
    kind: TopicKind::Command,
    summary: "Temperature directive (.temp)",
    aliases: &[".temp", "temperature"],
    details: "Syntax:\n  .temp <value_celsius>\n\nDescription:\n  Sets simulation temperature in degrees Celsius.\n\nExample:\n  .temp 50\n\nNotes:\n  - Equivalent to setting `temp` via `.options temp=...`.",
};

pub const TOPIC_STEP: TopicHelp = TopicHelp {
    name: "step",
    kind: TopicKind::Command,
    summary: "Parameter sweep (.step)",
    aliases: &[".step", "sweep"],
    details: "Syntax:\n  .step <source_name|temp> <start> <stop> <increment>\n  .step <source_name|temp> list <v1> <v2> ...\n\nDescription:\n  Repeats the requested analysis/analyses for each stepped value. Supported targets: independent voltage/current sources (V/I) and simulation temperature (temp).\n\nExamples:\n  .step V1 1 5 1\n  .step I1 list 1m 2m 5m\n  .step temp 0 100 25\n\nNotes:\n  - Source names are matched case-insensitively.\n  - Results are emitted per step and labeled with the step target/value (CSV includes a step_* column).\n  - Multiple .step directives are currently not supported (explicit error).\n  - Original source/temp value is restored after the sweep.",
};
pub const TOPIC_NOISE: TopicHelp = TopicHelp {
    name: "noise",
    kind: TopicKind::Command,
    summary: "Noise analysis (.noise)",
    aliases: &[".noise"],
    details: "Syntax:\n  .noise v(out[,ref]) <src> <dec|lin|oct> <points> <fstart> <fstop> [ptspersum]\n\nDescription:\n  Runs DC operating point, linearizes the circuit, and computes ngspice-style noise spectra over frequency: output noise density and input-referred noise density.\n\nExamples:\n  .noise v(out) V1 dec 10 1 1e6\n  .noise v(out,0) V1 lin 100 10 10k\n\nNotes:\n  - <src> is an independent V/I source (case-insensitive).\n  - Output columns: frequency, onoise_spectrum, inoise_spectrum (V/rtHz, ngspice-style).\n  - Temperature uses simulation settings temp (Kelvin internally).\n  - Modeled: R thermal; D shot+RS thermal+flicker (KF/AF); BJT shot+RB/RC/RE thermal (and BJT0 flicker KF/AF); MOSFET/JFET channel thermal (approx) + no flicker where params absent. Ideal C/L/K/sources/controlled sources are noiseless. Some device formulas are approximations.",
};
