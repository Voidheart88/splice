use super::*;

/// The per-family device store (Phase 1: growing family by family).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Elements {
    /// The resistor family.
    pub(crate) resistors: ResistorFamily,
    /// Thermal-coupled resistor family.
    pub(crate) thermal_resistors: ThermalResistorFamily,
    /// The diode family.
    pub(crate) diodes: DiodeFamily,
    /// The MOSFET family.
    pub(crate) mosfets: Mos0Family,
    /// The Bjt0 (Ebers-Moll) family.
    pub(crate) bjt0s: Bjt0Family,
    /// The Bjt1 (Gummel-Poon) family.
    pub(crate) bjt1s: Bjt1Family,
    /// The JFET0 family.
    pub(crate) jfets: Jfet0Family,
    /// The voltage-controlled switch family.
    pub(crate) sws: SwFamily,
    /// The current-controlled switch family.
    pub(crate) csws: CswFamily,
    /// The sinusoidal voltage source family.
    pub(crate) vsource_sins: VSourceSinFamily,
    /// The step voltage source family.
    pub(crate) vsource_steps: VSourceStepFamily,
    /// The pulse voltage source family.
    pub(crate) vsource_pulses: VSourcePulseFamily,
    pub(crate) vsource_pwls: VSourcePwlFamily,
    /// The voltage source family (the sweep-mutated value lives here).
    pub(crate) vsources: VSourceFamily,
    /// The current source family.
    pub(crate) isources: ISourceFamily,
    /// The sinusoidal current source family.
    pub(crate) isource_sins: ISourceSinFamily,
    /// The step current source family.
    pub(crate) isource_steps: ISourceStepFamily,
    /// The pulse current source family.
    pub(crate) isource_pulses: ISourcePulseFamily,
    pub(crate) isource_pwls: ISourcePwlFamily,
    /// The gain block family.
    pub(crate) gains: GainFamily,
    /// The summer block family.
    pub(crate) summers: SummerFamily,
    /// The VCVS family.
    pub(crate) vcvss: VCVSFamily,
    /// The VCCS family.
    pub(crate) vccss: VCCSFamily,
    /// The CCCS family.
    pub(crate) cccss: CCCSFamily,
    /// The CCVS family.
    pub(crate) ccvss: CCVSFamily,
    /// The capacitor family (the per-timestep state lives here).
    pub(crate) capacitors: CapacitorFamily,
    /// The inductor family (the per-timestep state lives here).
    pub(crate) inductors: InductorFamily,
    /// The coupled inductor family (the per-timestep state lives here).
    pub(crate) coupled_inductors: CoupledInductorsFamily,
    /// The integrator family (state-free stamps).
    pub(crate) integrators: IntegratorFamily,
    /// Deck-order record of every pattern-contributing element:
    /// `(family, index within the family array)`, in the order the elements
    /// were pushed. Drives [`Elements::push_patterns`] so the sparsity
    /// pattern reaches the solver in the same order the AoS walk produced.
    pub(super) deck: Vec<(PatternFamily, usize)>,
}
