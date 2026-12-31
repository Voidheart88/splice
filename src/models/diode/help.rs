use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "diode",
    kind: TopicKind::Model,
    summary: "PN junction diode (D)",
    aliases: &["d"],
    details: "Syntax:\n  D<name> <anode> <cathode> <model_name> [area]\n  .model <name> D (IS=... N=... RS=... CJO=... TT=... BV=... IBV=... IKF=...)\n\nTerminals: 2 (anode, cathode)\n\nKey parameters (model card, defaults):\n  IS=1e-14 A, N=1, RS=0 ohm, IKF=0 (off), BV=inf, IBV=1e-3 A, NBV=1\n  CJO=0 F, VJ=1 V, M=0.5, FC=0.5, TT=0 s, EG=1.11 eV, XTI=3, TNOM=27 C\n\nExamples:\n  D1 in out DFAST\n  .model DFAST D (IS=1e-14 N=1 RS=10 IKF=0.1 CJO=2p TT=1n BV=50 IBV=1m)\n\nNotes:\n  - RS and IKF are applied in DC/TRAN/AC (ngspice-validated forms used by Splice).\n  - Default CJO=0 and TT=0 means no reactive capacitance when unstated.\n  - Area factor is supported on the instance; unsupported params are warned/ignored by frontend as applicable.",
};
