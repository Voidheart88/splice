//! Splice CLI entry point.
//!
//! All behavior lives in the library ([`splice::run`]); this binary only
//! forwards the process exit status.

fn main() -> miette::Result<()> {
    splice::run()
}
