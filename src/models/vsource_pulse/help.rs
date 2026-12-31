use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "vpulse",
    kind: TopicKind::Source,
    summary: "Pulse voltage source (V ... PULSE)",
    aliases: &["pulse-v", "v-pulse", "pulse_voltage"],
    details: "Syntax:\n  V<name> <n+> <n-> PULSE(<v1> <v2> <td> <tr> <tf> <pw> <per> [<np>])\n  V<name> <n+> <n-> PULSE <v1> <v2> <td> <tr> <tf> <pw> <per> [<np>]\n\nParameters:\n  v1/v2: initial/pulsed volts, td: delay (s), tr/tf: rise/fall (s), pw: pulse width (s), per: period (s), np: cycles (optional)\n\nExample:\n  V1 in 0 PULSE(0 5 0 1n 1n 1u 2u)\n\nNotes:\n  - Parenthesized and bare forms are accepted.\n  - Used by transient analysis; DC value depends on source definition.",
};
