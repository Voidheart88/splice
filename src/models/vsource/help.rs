use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "vsource",
    kind: TopicKind::Source,
    summary: "Independent DC voltage source (V)",
    aliases: &["v", "voltage-source", "vdc"],
    details: "Syntax:\n  V<name> <n+> <n-> <dc_value>\n  V<name> <n+> <n-> DC <dc_value>\n  V<name> <n+> <n-> AC <mag> [phase]\n  V<name> <n+> <n-> <dc_value> AC <mag> [phase]\n\nTerminals: 2 (n+, n-)\n\nParameters:\n  dc_value: volts\n  AC mag/phase: used by AC analysis (phase degrees if specified)\n\nExamples:\n  V1 in 0 5\n  VAC in 0 DC 0 AC 1 0\n\nNotes:\n  - Voltage sources define branch-current unknowns.\n  - For transient waveforms use pulse/sin/step source forms (see vpulse/vsin/vstep).",
};
