use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "isource",
    kind: TopicKind::Source,
    summary: "Independent DC current source (I)",
    aliases: &["i", "current-source", "idc"],
    details: "Syntax:\n  I<name> <n+> <n-> <dc_value>\n  I<name> <n+> <n-> DC <dc_value>\n  I<name> <n+> <n-> AC <mag> [phase]\n  I<name> <n+> <n-> <dc_value> AC <mag> [phase]\n\nTerminals: 2 (current flows from n+ to n- through source as defined by SPICE convention)\n\nParameters:\n  dc_value: amperes\n  AC mag/phase: used by AC analysis\n\nExamples:\n  I1 vdd out 1m\n  IAC out 0 AC 1\n\nNotes:\n  - For transient waveforms use ipulse/isin/istep source forms.",
};
