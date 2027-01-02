use crate::frontends::FrontendError;
use crate::models::spice_utils::parse_spice_value;

use super::{SpiceFrontend, SpiceIcList};

impl SpiceFrontend {
    fn parse_ic_token(token: &str) -> Result<crate::frontends::InitialCondition, FrontendError> {
        let t = token.trim();
        let (kind, body) = if let Some(body) = t.strip_prefix("v(").or_else(|| t.strip_prefix("V("))
        {
            (crate::frontends::IcTargetKind::Node, body)
        } else if let Some(body) = t.strip_prefix("i(").or_else(|| t.strip_prefix("I(")) {
            (crate::frontends::IcTargetKind::BranchCurrent, body)
        } else {
            return Err(FrontendError::ParseError(format!(
                "unsupported .ic token '{t}'"
            )));
        };
        let Some((name, val)) = body.split_once(")=") else {
            return Err(FrontendError::ParseError(format!(
                "unsupported .ic token '{t}'"
            )));
        };
        let name = name.trim();
        let value: f64 = parse_spice_value(val.trim())
            .ok_or_else(|| FrontendError::ParseError(format!("invalid .ic value '{t}'")))?;
        if name.is_empty() {
            return Err(FrontendError::ParseError(".ic name is empty".into()));
        }
        let ic = match kind {
            crate::frontends::IcTargetKind::Node => {
                crate::frontends::InitialCondition::node(name, value)
            }
            crate::frontends::IcTargetKind::BranchCurrent => {
                crate::frontends::InitialCondition::branch_current(name, value)
            }
            crate::frontends::IcTargetKind::Auto => {
                crate::frontends::InitialCondition::auto(name, value)
            }
        };
        Ok(ic)
    }

    fn parse_ic_line(line: &str) -> Option<Result<SpiceIcList, FrontendError>> {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let b3 = trimmed.as_bytes().get(3).copied();
        let is_ic = lower.starts_with(".ic")
            && (trimmed.len() == 3 || b3.is_some_and(|b| b.is_ascii_whitespace()));
        if !is_ic {
            return None;
        }
        let rest = trimmed[3..].trim();
        let parsed = rest
            .split_whitespace()
            .map(Self::parse_ic_token)
            .collect::<Result<SpiceIcList, FrontendError>>();
        Some(parsed)
    }

    fn push_ic_line(
        line: &str,
        out: &mut String,
        ics: &mut SpiceIcList,
    ) -> Result<(), FrontendError> {
        if let Some(parsed) = Self::parse_ic_line(line) {
            ics.extend(parsed?);
        } else {
            out.push_str(line);
        }
        out.push('\n');
        Ok(())
    }

    pub(super) fn extract_ic_directives(
        deck: &str,
    ) -> Result<(String, SpiceIcList), FrontendError> {
        let mut out = String::new();
        let mut ics: SpiceIcList = Vec::new();
        deck.lines()
            .try_for_each(|line| Self::push_ic_line(line, &mut out, &mut ics))?;
        Ok((out, ics))
    }
}
