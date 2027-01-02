use std::fs;
use std::path::Path;

use crate::frontends::{Frontend, FrontendError, Simulation};

mod ast;
mod lex;
mod lower;
mod parse;

use lex::lex;
use lower::lower;
use parse::parse_program;

pub struct SpliceFrontend {
    pth: String,
}

impl SpliceFrontend {
    pub const fn new(pth: String) -> Self {
        Self { pth }
    }

    pub fn parse(code: &str) -> Result<Simulation, FrontendError> {
        let tokens = lex(code)?;
        let stmts = parse_program(&tokens)?;
        lower(stmts)
    }
}

impl Frontend for SpliceFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        let code = fs::read_to_string(Path::new(&self.pth))
            .map_err(|e| FrontendError::IoError(format!("{}: {e}", self.pth)))?;
        Self::parse(&code)
    }
}
