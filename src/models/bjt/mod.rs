pub mod bjt0;
pub mod bjt1;
pub mod serde;
pub mod spice;

pub use bjt0::{BJTACParams, Bjt0Bundle, Bjt0Options, TransistorType};
pub use bjt1::{Bjt1Bundle, Bjt1Options};

use crate::models::Triples;
use crate::models::terminal_utils::match_three_terminal;
use crate::spot::Numeric;

#[cfg(test)]
mod tests;

/// Small-signal conductances for the hybrid-π AC model.
#[derive(Debug, Clone, Copy)]
struct AcConductances {
    gpi: Numeric,
    go: Numeric,
    gm: Numeric,
}

impl AcConductances {
    /// Full small-signal matrix when all terminals are connected.
    fn all(self, b: usize, c: usize, e: usize) -> Triples<Numeric, 16> {
        let (gpi, go, gm) = (self.gpi, self.go, self.gm);
        Triples::new(&[
            // Base-emitter conductance
            (b, b, gpi),
            (e, e, gpi),
            (b, e, -gpi),
            (e, b, -gpi),
            // Collector-emitter output conductance
            (c, c, go),
            (e, e, go),
            (c, e, -go),
            (e, c, -go),
            // VCCS: gm * v_be from collector to emitter
            (c, b, gm),
            (c, e, -gm),
            (e, b, -gm),
            (e, e, gm),
        ])
    }

    /// Base/emitter block with the collector grounded.
    fn first_third(self, b: usize, e: usize) -> Triples<Numeric, 16> {
        Triples::new(&[
            (b, b, self.gpi),
            (e, e, self.gpi),
            (b, e, -self.gpi),
            (e, b, -self.gpi),
        ])
    }

    /// Base/collector block with the emitter grounded.
    fn first_second(self, b: usize, c: usize) -> Triples<Numeric, 16> {
        // VCCS with emitter at ground
        Triples::new(&[(b, b, self.gpi), (c, c, self.go), (c, b, self.gm)])
    }
}

/// Hybrid-π AC stamp shared by both BJT models.
///
/// Stamps the base-emitter conductance `gpi`, the collector-emitter output
/// conductance `go` and the transconductance `gm` driven by `v_be`, for the
/// connected terminals only.
pub fn hybrid_pi_triples(
    b_idx: Option<usize>,
    c_idx: Option<usize>,
    e_idx: Option<usize>,
    params: &BJTACParams,
) -> Triples<Numeric, 16> {
    let ac = AcConductances {
        gpi: params.gpi,
        go: params.go,
        gm: params.gm,
    };

    match_three_terminal(b_idx, c_idx, e_idx)
        .all(move |b, c, e| ac.all(b, c, e))
        .first_second(move |b, c| ac.first_second(b, c))
        .first_third(move |b, e| ac.first_third(b, e))
        .second_third(move |c, e| {
            // Collector and emitter connected, base grounded
            Triples::new(&[(c, c, ac.go), (e, e, ac.go), (c, e, -ac.go), (e, c, -ac.go)])
        })
        .first_only(move |b| Triples::new(&[(b, b, ac.gpi)]))
        .second_only(move |c| Triples::new(&[(c, c, ac.go)]))
        .third_only(move |e| Triples::new(&[(e, e, ac.gpi + ac.go)]))
        .none(move || Triples::new(&[]))
        .build()
}
