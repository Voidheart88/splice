use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "vsin",
    kind: TopicKind::Source,
    summary: "Sinusoidal voltage source (V ... SIN)",
    aliases: &["sin-v", "v-sin", "sine_voltage"],
    details: "Syntax:\n  V<name> <n+> <n-> SIN(<vo> <va> <freq> [td] [theta] [phase])\n  V<name> <n+> <n-> SIN <vo> <va> <freq> [td] [theta] [phase]\n\nParameters:\n  vo: offset (V), va: amplitude (V), freq: Hz, td: delay (s), theta: damping (1/s), phase: degrees\n\nExample:\n  V1 in 0 SIN(0 1 1k)\n\nNotes:\n  - Parenthesized and bare forms are accepted.\n  - Used by transient analysis.",
};
