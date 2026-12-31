use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "ipulse",
    kind: TopicKind::Source,
    summary: "Pulse current source (I ... PULSE)",
    aliases: &["pulse-i", "i-pulse", "pulse_current"],
    details: "Syntax:\n  I<name> <n+> <n-> PULSE(<i1> <i2> <td> <tr> <tf> <pw> <per> [<np>])\n  I<name> <n+> <n-> PULSE <i1> <i2> <td> <tr> <tf> <pw> <per> [<np>]\n\nParameters: i1/i2 amperes, td/tr/tf/pw/per seconds, np optional cycles.\n\nExample:\n  I1 0 out PULSE(0 1m 0 1n 1n 1u 2u)",
};
