use crate::help::{TopicHelp, TopicKind};

pub const TOPIC_SERVE: TopicHelp = TopicHelp {
    name: "serve",
    kind: TopicKind::Command,
    summary: "Run network server mode (CLI subcommand)",
    aliases: &["server"],
    details: "Syntax:\n  splice serve [--solver <name>]\n\nDescription:\n  Starts Splice network server loop (listens on SPLICE_NETWORK_ADDR).\n\nNotes:\n  - This is a CLI subcommand, not a SPICE netlist directive.",
};

pub const TOPIC_MCP: TopicHelp = TopicHelp {
    name: "mcp",
    kind: TopicKind::Command,
    summary: "Run MCP server over stdio (CLI subcommand)",
    aliases: &["model-context-protocol"],
    details: "Syntax:\n  splice mcp [--solver <name>]\n\nDescription:\n  Starts the Model Context Protocol server over stdio.\n\nNotes:\n  - This is a CLI subcommand, not a SPICE netlist directive.",
};

pub const TOPIC_MODELS: TopicHelp = TopicHelp {
    name: "models",
    kind: TopicKind::Command,
    summary: "List/show model and command help topics (CLI subcommand)",
    aliases: &["model-help", "help-models"],
    details: "Syntax:\n  splice models\n  splice models <name>\n\nDescription:\n  Lists supported topics (models, sources, commands) or shows detailed help for one topic.\n\nExamples:\n  splice models\n  splice models bjt\n  splice models .tran\n\nNotes:\n  - Topic lookup is case-insensitive and accepts aliases.\n  - `--help` remains the CLI usage help; `models` is the domain help command.",
};
