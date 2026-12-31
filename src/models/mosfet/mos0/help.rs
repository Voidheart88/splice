use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "mosfet",
    kind: TopicKind::Model,
    summary: "MOSFET level-1 (Shichman-Hodges, M / MOS0)",
    aliases: &["m", "mos", "nmos", "pmos", "mos0", "level1", "mosfet0"],
    details: "Syntax:\n  M<name> <drain> <gate> <source> <bulk> <model_name> [W=...] [L=...]\n  .model <name> NMOS (LEVEL=1 VTO=... KP=... GAMMA=... PHI=... LAMBDA=... RD=... RS=... CBD=... CBS=... CGSO=... CGDO=... CGBO=... IS=... PB=... MJ=... TOX=... LD=... UO=... NSUB=...)\n  .model <name> PMOS (...)\n\nTerminals: 4 (D, G, S, B)\n\nKey defaults (MOS0/LEVEL=1):\n  VTO=0, KP=2e-5, GAMMA=0, PHI=0.6, LAMBDA=0, RD=0, RS=0, CBD=0, CBS=0,\n  CGSO=0, CGDO=0, CGBO=0, IS=1e-14, PB=0.8, MJ=0.5, W=1e-4, L=1e-4, TOX=1e-7, LD=0, UO=600, NSUB=0\n\nExample:\n  .model NM NMOS (LEVEL=1 VTO=1 KP=2e-3 LAMBDA=0.02)\n  M1 d g s 0 NM W=10u L=1u\n\nNotes:\n  - Splice currently implements MOSFET LEVEL=1 (MOS0) behavior.\n  - Bulk/body diode and capacitance behavior are included where modeled; see status/docs for parity limits.",
};
