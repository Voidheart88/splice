use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "coupled-inductors",
    kind: TopicKind::Model,
    summary: "Mutual coupling between inductors (K)",
    aliases: &["k", "coupling", "mutual"],
    details: "Syntax:\n  K<name> L<name1> L<name2> <coupling>\n\nTerminals: none (references two existing inductors)\n\nParameters:\n  coupling k: dimensionless, typically -1..1 (physical coupling magnitude <= 1)\n\nExample:\n  L1 in 0 1m\n  L2 out 0 1m\n  K1 L1 L2 0.98\n\nNotes:\n  - Both referenced inductors must exist.\n  - Coupling contributes mutual inductance terms in AC/TRAN stamp formulations.",
};
