use crate::help::{TopicHelp, TopicKind};

pub const TOPIC_MODEL: TopicHelp = TopicHelp {
    name: "model",
    kind: TopicKind::Command,
    summary: "Model card definition (.model)",
    aliases: &[".model", "model-card"],
    details: "Syntax:\n  .model <name> <type> (<param>=<value> ...)\n\nCommon types:\n  D (diode), NPN/PNP (BJT), NJF/PJF (JFET), NMOS/PMOS (MOSFET), SW, CSW\n\nExamples:\n  .model D1N4148 D (IS=2.52e-9 N=1.752 RS=0.568 CJO=4e-12 TT=6e-9 BV=100 IBV=1e-5)\n  .model QN NPN (BF=200 IS=1e-14 VAF=100)\n\nNotes:\n  - Model names are resolved case-insensitively by the frontend.\n  - Unknown parameters are typically warned and ignored; supported params depend on model kind.",
};

pub const TOPIC_SUBCKT: TopicHelp = TopicHelp {
    name: "subckt",
    kind: TopicKind::Command,
    summary: "Subcircuit definition/call (.subckt/.ends, X)",
    aliases: &[".subckt", ".ends", "x", "subcircuit"],
    details: "Syntax:\n  .subckt <name> <pin1> <pin2> ... [params]\n  ...elements...\n  .ends [name]\n  X<name> <node1> <node2> ... <subckt_name> [params]\n\nDescription:\n  Defines a reusable subcircuit and instantiates it with X elements.\n\nExample:\n  .subckt DIV top mid bot\n  R1 top mid 1k\n  R2 mid bot 1k\n  .ends\n  X1 in out 0 DIV\n\nNotes:\n  - Nested subcircuits and parameter substitution are supported in the SPICE frontend (subject to current parser limits).",
};

pub const TOPIC_INCLUDE: TopicHelp = TopicHelp {
    name: "include",
    kind: TopicKind::Command,
    summary: "Include another netlist file (.include)",
    aliases: &[".include", "inc"],
    details: "Syntax:\n  .include \"path\"\n  .include path\n\nDescription:\n  Includes and parses another SPICE/netlist file.\n\nExample:\n  .include \"models.lib\"\n\nNotes:\n  - Path handling depends on frontend/runtime environment.",
};

pub const TOPIC_END: TopicHelp = TopicHelp {
    name: "end",
    kind: TopicKind::Command,
    summary: "End of netlist (.end)",
    aliases: &[".end"],
    details: "Syntax:\n  .end\n\nDescription:\n  Marks end of SPICE netlist input.\n\nExample:\n  .end",
};
