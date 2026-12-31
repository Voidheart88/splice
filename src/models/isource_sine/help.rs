use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "isin",
    kind: TopicKind::Source,
    summary: "Sinusoidal current source (I ... SIN)",
    aliases: &["sin-i", "i-sin", "sine_current"],
    details: "Syntax:\n  I<name> <n+> <n-> SIN(<io> <ia> <freq> [td] [theta] [phase])\n  I<name> <n+> <n-> SIN <io> <ia> <freq> [td] [theta] [phase]\n\nParameters: io/ia amperes, freq Hz, td seconds, theta 1/s, phase degrees.\n\nExample:\n  I1 0 out SIN(0 1m 1k)",
};
