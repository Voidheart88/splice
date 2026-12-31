use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "vstep",
    kind: TopicKind::Source,
    summary: "Step voltage source (V ... STEP)",
    aliases: &["step-v", "v-step", "step_voltage"],
    details: "Syntax:\n  V<name> <n+> <n-> STEP(<v1> <v2> [td] [tr])\n  V<name> <n+> <n-> STEP <v1> <v2> [td] [tr]\n\nParameters:\n  v1/v2: initial/final volts, td: delay (s, default 0), tr: rise time (s, default 0)\n\nExample:\n  V1 in 0 STEP(0 5 1u 1n)\n\nNotes:\n  - Used by transient analysis.",
};
