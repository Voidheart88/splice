//! End-to-end tests over netlists: file or deck -> frontend -> simulation
//! -> results.
//!
//! Each frontend has its own parser, so each dialect gets its own test in
//! [`netlist_corpus`]: the pest SPICE parser runs the committed `.cir`
//! corpus, the ngspice parser runs inline ngspice-format decks.

mod netlist_corpus;
