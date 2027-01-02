use super::*;

#[cfg(test)]
impl super::Elements {
    /// `(family, ModelKind)` for every device family, in store field order.
    pub(crate) const MODEL_KINDS: &[(&'static str, ModelKind)] = &[
        ("resistors", ModelKind::Linear),
        ("diodes", ModelKind::NonlinearReactive),
        ("mosfets", ModelKind::NonlinearReactive),
        ("bjt0s", ModelKind::NonlinearReactive),
        ("bjt1s", ModelKind::NonlinearReactive),
        ("jfets", ModelKind::NonlinearReactive),
        ("sws", ModelKind::Nonlinear),
        ("csws", ModelKind::Nonlinear),
        ("vsources", ModelKind::Linear),
        ("vsource_sins", ModelKind::LinearReactive),
        ("vsource_steps", ModelKind::LinearReactive),
        ("vsource_pulses", ModelKind::LinearReactive),
        ("vsource_pwls", ModelKind::LinearReactive),
        ("isources", ModelKind::Linear),
        ("isource_sins", ModelKind::LinearReactive),
        ("isource_steps", ModelKind::LinearReactive),
        ("isource_pulses", ModelKind::LinearReactive),
        ("isource_pwls", ModelKind::LinearReactive),
        ("gains", ModelKind::Linear),
        ("summers", ModelKind::Linear),
        ("vcvss", ModelKind::Linear),
        ("vccss", ModelKind::Linear),
        ("cccss", ModelKind::Linear),
        ("ccvss", ModelKind::Linear),
        ("capacitors", ModelKind::LinearReactive),
        ("inductors", ModelKind::LinearReactive),
        ("coupled_inductors", ModelKind::LinearReactive),
        ("integrators", ModelKind::LinearReactive),
    ];
}

#[cfg(test)]
impl super::Elements {
    /// Test-only: build a store from a parsed element slice - the
    /// mechanical twin of the frontend push loop. This is NOT the deleted
    /// production adapter (the frontends push at creation since slice 4);
    /// it exists so the tests that construct circuits from bundles keep a
    /// one-line store build.
    pub(crate) fn from_elements(elements: &[Element]) -> Self {
        let mut store = Self::default();
        elements
            .iter()
            .for_each(|element| store.push_element(element));
        store
    }
}
