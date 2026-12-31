use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "bjt0",
    kind: TopicKind::Model,
    summary: "BJT Ebers-Moll legacy model (Q, kind=bjt0)",
    aliases: &["q0", "bjt-legacy", "ebers-moll"],
    details: "Syntax:\n  Q<name> <collector> <base> <emitter> <model_name> [params]\n  .model <name> NPN (kind=bjt0 IS=... BF=... BR=... NF=... NR=... CJE=... CJC=... VA=... TF=... TR=...)\n  .model <name> PNP (kind=bjt0 ...)\n\nTerminals: 3 (C, B, E)\n\nKey parameters (defaults):\n  IS=1e-16 A, BF=100, BR=1, NF=1, NR=1, VA=inf, CJE=0, VJE=0.75, MJE=0.33,\n  CJC=0, VJC=0.75, MJC=0.33, TF=0, TR=0\n\nExample:\n  .model QLEG NPN (kind=bjt0 BF=100 IS=1e-14)\n  Q1 c b e QLEG\n\nNotes:\n  - Explicit legacy/internal Ebers-Moll variant selected with kind=bjt0.\n  - SPICE `Q` without kind selects Bjt1 (Gummel-Poon) in this simulator; use kind=bjt0 for this variant.\n  - Supported surface is limited compared to full SPICE Gummel-Poon.",
};
