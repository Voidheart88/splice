use crate::spot::Numeric;

impl super::InductorFamily {
    pub(super) fn set_initial_current(&mut self, name: &str, value: Numeric) -> bool {
        let Some(i) = self
            .names
            .iter()
            .position(|n| n.as_ref().eq_ignore_ascii_case(name))
        else {
            return false;
        };
        self.previous_currents[i] = value;
        if let Some(h) = self.current_histories.get_mut(i) {
            if h.is_empty() {
                h.push(value);
            } else {
                h[0] = value;
            }
        }
        true
    }
}

impl super::Elements {
    pub fn set_inductor_initial_current(&mut self, name: &str, value: Numeric) -> bool {
        self.inductors.set_initial_current(name, value)
    }
}
