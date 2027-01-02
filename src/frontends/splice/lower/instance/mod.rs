mod commands;
mod control;
mod devices;
mod passive;
mod sources;
mod subckt;
pub(in crate::frontends::splice::lower) use commands::*;
pub(in crate::frontends::splice::lower) use control::*;
use devices::*;
pub(in crate::frontends::splice::lower) use passive::*;
use sources::*;
use subckt::*;

use super::*;

pub(super) fn lower_instance(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let base = inst.name.rsplit("__").next().unwrap_or(&inst.name);
    let prefix = base.chars().next().unwrap_or('R');
    match prefix {
        'R' => lower_resistor(ctx, inst),
        'C' => lower_capacitor(ctx, inst),
        'L' => lower_inductor(ctx, inst),
        'V' => lower_vsource(ctx, inst),
        'I' => lower_isource(ctx, inst),
        'E' => lower_vcvs(ctx, inst),
        'G' => lower_vccs(ctx, inst),
        'F' => lower_cccs(ctx, inst),
        'H' => lower_ccvs(ctx, inst),
        'D' => lower_diode(ctx, inst),
        'Q' => lower_bjt(ctx, inst),
        'M' => lower_mosfet(ctx, inst),
        'J' => lower_jfet(ctx, inst),
        'K' => lower_coupling(ctx, inst),
        'X' => lower_subckt_instance(ctx, inst),
        _ => Err(FrontendError::ParseError(format!(
            "unsupported device '{}' at line {} (not implemented in this slice)",
            inst.name, inst.line
        ))),
    }
}
