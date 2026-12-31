use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "resistor",
    kind: TopicKind::Model,
    summary: "Linear resistor (R)",
    aliases: &["r", "res"],
    details: "Syntax:\n  R<name> <n+> <n-> <value>\n  R<name> <n+> <n-> <model_name> [params]\n\nTerminals: 2 (n+, n-)\n\nParameters:\n  resistance/value: ohms, must be > 0 (instance value or model-resolved value)\n\nExamples:\n  R1 in out 1k\n  Rload vcc 0 4.7k\n\nNotes:\n  - Temperature-dependent resistor model cards are not implemented; use numeric/value form.\n  - Value accepts SPICE suffixes (k, meg, u, n, p, etc.).",
};
