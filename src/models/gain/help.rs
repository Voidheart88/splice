use crate::help::{TopicHelp, TopicKind};
pub const TOPIC: TopicHelp = TopicHelp {
    name: "gain",
    kind: TopicKind::Model,
    summary: "Gain block (behavioral element)",
    aliases: &["amp"],
    details: "Syntax:\n  (internal/API element) Gain block with gain factor k\n\nDescription:\n  Multiplies signal by a constant gain. Primarily used by internal/netlist abstractions.\n\nNotes:\n  - Not a standard SPICE deck primitive; availability depends on frontend/API.",
};
