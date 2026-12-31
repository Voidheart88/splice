use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "inductor",
    kind: TopicKind::Model,
    summary: "Linear inductor (L)",
    aliases: &["l", "ind"],
    details: "Syntax:\n  L<name> <n+> <n-> <value> [ic=<A>]\n\nTerminals: 2 (n+, n-), plus internal branch current unknown\n\nParameters:\n  inductance/value: henries, > 0\n  ic (optional): initial inductor current (A), used by transient/UIC flows\n\nExamples:\n  L1 out 0 1m\n  L2 n1 n2 10u ic=0\n\nNotes:\n  - DC: short circuit. AC: impedance j*w*L. TRAN: companion model using selected integration method.\n  - Linear inductance only.",
};
