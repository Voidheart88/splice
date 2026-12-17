//! End-to-end tests over netlists: file or deck -> frontend -> simulation
//! -> results.
//!
//! Each frontend has its own parser, so each dialect gets its own test in
//! [`netlist_corpus`]: the pest SPICE parser runs the committed `.cir`
//! corpus, the ngspice parser runs inline ngspice-format decks.
//!
//! Size and performance tests do not belong here - they are conducted by
//! the Python scripts (`scripts/e12_ladder_bench.py`,
//! `scripts/ngspice_correctness.py`). The corpus keeps only netlists that
//! run quickly; a netlist whose analysis takes minutes is a size test and
//! should live there.

mod netlist_corpus;
