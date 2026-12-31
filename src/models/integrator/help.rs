use crate::help::{TopicHelp, TopicKind};
pub const TOPIC: TopicHelp = TopicHelp {
    name: "integrator",
    kind: TopicKind::Model,
    summary: "Integrator block (behavioral element)",
    aliases: &[],
    details: "Syntax:\n  (internal/API element) Integrator block\n\nDescription:\n  Integrates input signal over time. Primarily used by internal/netlist abstractions.\n\nNotes:\n  - Not a standard SPICE deck primitive; availability depends on frontend/API.",
};
