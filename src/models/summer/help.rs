use crate::help::{TopicHelp, TopicKind};
pub const TOPIC: TopicHelp = TopicHelp {
    name: "summer",
    kind: TopicKind::Model,
    summary: "Summer block (behavioral element)",
    aliases: &["sum"],
    details: "Syntax:\n  (internal/API element) Summer block\n\nDescription:\n  Sums input signals. Primarily used by internal/netlist abstractions.\n\nNotes:\n  - Not a standard SPICE deck primitive; availability depends on frontend/API.",
};
