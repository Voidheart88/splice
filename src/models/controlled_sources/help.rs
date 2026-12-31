use crate::help::{TopicHelp, TopicKind};

pub const TOPIC_VCVS: TopicHelp = TopicHelp {
    name: "vcvs",
    kind: TopicKind::Source,
    summary: "Voltage-controlled voltage source (E)",
    aliases: &["e", "vsvs"],
    details: "Syntax:\n  E<name> <n+> <n-> <nc+> <nc-> <gain>\n\nTerminals: 4 (output +/-, control +/-)\n\nParameters:\n  gain: voltage gain (V/V)\n\nExample:\n  E1 out 0 in 0 10\n\nNotes:\n  - Output voltage is gain * (V(nc+) - V(nc-)).",
};

pub const TOPIC_VCCS: TopicHelp = TopicHelp {
    name: "vccs",
    kind: TopicKind::Source,
    summary: "Voltage-controlled current source (G)",
    aliases: &["g", "vsis"],
    details: "Syntax:\n  G<name> <n+> <n-> <nc+> <nc-> <transconductance>\n\nTerminals: 4 (output +/-, control +/-)\n\nParameters:\n  transconductance: gain (A/V, siemens)\n\nExample:\n  G1 out 0 in 0 1m\n\nNotes:\n  - Output current is gm * (V(nc+) - V(nc-)).",
};

pub const TOPIC_CCCS: TopicHelp = TopicHelp {
    name: "cccs",
    kind: TopicKind::Source,
    summary: "Current-controlled current source (F)",
    aliases: &["f", "isis"],
    details: "Syntax:\n  F<name> <n+> <n-> <vsource_name> <gain>\n\nTerminals: 2 output terminals; control is current through named voltage source\n\nParameters:\n  gain: current gain (A/A)\n\nExample:\n  F1 out 0 VSENSE 5\n\nNotes:\n  - The controlling voltage source must exist in the netlist.",
};

pub const TOPIC_CCVS: TopicHelp = TopicHelp {
    name: "ccvs",
    kind: TopicKind::Source,
    summary: "Current-controlled voltage source (H)",
    aliases: &["h", "isvs"],
    details: "Syntax:\n  H<name> <n+> <n-> <vsource_name> <transresistance>\n\nTerminals: 2 output terminals; control is current through named voltage source\n\nParameters:\n  transresistance: gain (V/A, ohms)\n\nExample:\n  H1 out 0 VSENSE 1k\n\nNotes:\n  - The controlling voltage source must exist in the netlist.",
};
