use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "istep",
    kind: TopicKind::Source,
    summary: "Step current source (I ... STEP)",
    aliases: &["step-i", "i-step", "step_current"],
    details: "Syntax:\n  I<name> <n+> <n-> STEP(<i1> <i2> [td] [tr])\n  I<name> <n+> <n-> STEP <i1> <i2> [td] [tr]\n\nParameters: i1/i2 amperes, td/tr seconds.\n\nExample:\n  I1 0 out STEP(0 1m 1u 1n)",
};
