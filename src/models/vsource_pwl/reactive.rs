use super::VSourcePwlBundle;
use crate::spot::Numeric;

fn pwl_at(points: &[(Numeric, Numeric)], time: Numeric) -> Numeric {
    let Some((t0, v0)) = points.first().copied() else {
        return 0.0;
    };
    if time <= t0 {
        return v0;
    }
    points
        .windows(2)
        .find_map(|w| {
            let (t_prev, v_prev) = w[0];
            let (t, v) = w[1];
            if time > t {
                return None;
            }
            let dt = t - t_prev;
            if dt.abs() <= Numeric::EPSILON {
                return Some(v);
            }
            let frac = (time - t_prev) / dt;
            Some((v - v_prev).mul_add(frac, v_prev))
        })
        .unwrap_or_else(|| points.last().map_or(0.0, |p| p.1))
}

pub fn pwl_value(points: &[(Numeric, Numeric)], time: Option<&Numeric>) -> Numeric {
    time.map_or_else(
        || points.first().map_or(0.0, |p| p.1),
        |t| pwl_at(points, *t),
    )
}

impl VSourcePwlBundle {
    pub fn voltage_at_time(&self, time: Numeric) -> Numeric {
        pwl_at(&self.points, time)
    }
}
