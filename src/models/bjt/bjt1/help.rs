use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "bjt",
    kind: TopicKind::Model,
    summary: "BJT Gummel-Poon model (Q, default SPICE BJT / BJT1)",
    aliases: &["q", "npn", "pnp", "bjt1", "gummel-poon", "gp"],
    details: "Syntax:\n  Q<name> <collector> <base> <emitter> <model_name> [params]\n  .model <name> NPN (IS=... BF=... NF=... VAF=... BR=... NR=... VAR=... IKF=... IKR=... ISE=... NE=... ISC=... NC=... RB=... IRB=... RBM=... RE=... RC=... CJE=... VJE=... MJE=... CJC=... VJC=... MJC=... TF=... TR=... FC=... XCJC=... CJS=... VJS=... MJS=... XTF=... VTF=... ITF=... PTF=... EG=... XTI=... XTB=... TNOM=...)\n  .model <name> PNP (...)\n\nTerminals: 3 (C, B, E)\n\nKey defaults:\n  IS=1e-16, BF=100, NF=1, VAF/VAR=inf, BR=1, NR=1, IKF/IKR=0 (off), ISE=ISC=0, NE=NC=1.5,\n  RB/RE/RC=0, IRB=0, RBM=RB, CJE/CJC/CJS=0, VJE/VJC/VJS=0.75, MJE/MJC=0.33, MJS=0,\n  TF/TR=0, FC=0.5, XCJC=1, XTF=0, VTF=inf, ITF=0, PTF=0, EG=1.11, XTI=3, XTB=0, TNOM=27\n\nExamples:\n  .model QN NPN (BF=200 IS=1e-14 VAF=100 CJE=5p CJC=2p TF=0.3n RB=10 RE=1 RC=2)\n  Q1 c b e QN\n\nNotes:\n  - Default SPICE Q model in Splice is BJT1 (Gummel-Poon, ngspice-oriented defaults/behavior).\n  - Applied in DC/TRAN/AC: transport, Early, high-injection (IKF/IKR), leakage (ISE/ISC), junction/diffusion caps, XCJC split, RB/IRB/RBM/RE/RC, TR, XTF/VTF/ITF, PTF AC excess phase, and EG/XTI/XTB/TNOM temperature scaling.\n  - RCO is applied as linear intrinsic series resistance (full Kull quasisaturation modulation not complete).\n  - 4th substrate terminal and full PTF TRAN excess-phase validation/bounds remain open work.",
};
