use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "capacitor",
    kind: TopicKind::Model,
    summary: "Linear capacitor (C)",
    aliases: &["c", "cap"],
    details: "Syntax:\n  C<name> <n+> <n-> <value> [ic=<V>]\n\nTerminals: 2 (n+, n-)\n\nParameters:\n  capacitance/value: farads, > 0\n  ic (optional): initial capacitor voltage (V), used by transient/UIC flows\n\nExamples:\n  C1 out 0 1u\n  C2 n1 n2 10n ic=0\n\nNotes:\n  - DC: open circuit (after OP). AC: admittance j*w*C. TRAN: companion model using selected integration method.\n  - Linear capacitance only.",
};
