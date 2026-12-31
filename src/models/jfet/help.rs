use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "jfet",
    kind: TopicKind::Model,
    summary: "Junction field-effect transistor (J)",
    aliases: &["j", "njf", "pjf"],
    details: "Syntax:\n  J<name> <drain> <gate> <source> <model_name> [area]\n  .model <name> NJF (VTO=... BETA=... LAMBDA=... RD=... RS=... CGS=... CGD=... PB=... IS=... B=... KF=... AF=... FC=... TNOM=...)\n  .model <name> PJF (...)\n\nTerminals: 3 (D, G, S)\n\nKey defaults:\n  VTO=-2 (NJF) / +2 (PJF), BETA=1e-4, LAMBDA=0, RD=0, RS=0, CGS=CGD=0, PB=1, IS=1e-14,\n  B=1, KF=0, AF=1, FC=0.5, TNOM=27\n\nExample:\n  .model JN NJF (VTO=-2 BETA=1e-3 LAMBDA=0.01 CGS=5p CGD=2p)\n  J1 d g s JN\n\nNotes:\n  - Gate junction is modeled by diode-like gate junction behavior; CGS/CGD support capacitance behavior.\n  - Polarity is determined by NJF/PJF model type.",
};
