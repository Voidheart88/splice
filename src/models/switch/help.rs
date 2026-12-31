use crate::help::{TopicHelp, TopicKind};

pub const TOPIC: TopicHelp = TopicHelp {
    name: "switch",
    kind: TopicKind::Model,
    summary: "Voltage/current-controlled switches (S/W, SW/CSW)",
    aliases: &["s", "w", "sw", "csw", "vswitch", "iswitch"],
    details: "Syntax:\n  Voltage-controlled switch (SW):\n    S<name> <n+> <n-> <nc+> <nc-> <model_name> [ON|OFF]\n    .model <name> SW (VT=... VH=... RON=... ROFF=...)\n  Current-controlled switch (CSW):\n    W<name> <n+> <n-> <vsource_name> <model_name> [ON|OFF]\n    .model <name> CSW (IT=... IH=... RON=... ROFF=...)\n\nTerminals:\n  S: 4 (switch terminals + control terminals)\n  W: 2 switch terminals, controlled by current through a named voltage source\n\nKey defaults:\n  SW: VT=0, VH=0, RON=1, ROFF=1e12\n  CSW: IT=0, IH=0, RON=1, ROFF=1e12\n\nExamples:\n  .model SM SW (VT=2 VH=0.2 RON=1 ROFF=1e6)\n  S1 out 0 ctrl 0 SM OFF\n  .model CM CSW (IT=1m IH=0.1m RON=1 ROFF=1e6)\n  W1 out 0 VSENSE CM\n\nNotes:\n  - ON/OFF can set initial state; hysteresis controlled by VT/VH or IT/IH.\n  - CSW measures current through the referenced voltage source.",
};
