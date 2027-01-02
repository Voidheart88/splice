use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::frontends::spice::ModelType;
use crate::frontends::{Frontend, FrontendError, ModelParams, Simulation, SubCircuit, Variable};
use crate::models::controlled_sources::{CCCSOptions, CCVSOptions, VCCSOptions, VCVSOptions};
use crate::models::jfet::{ChannelType, JfetOptions};
use crate::models::variable_utils::VariableBuilder;
use crate::models::{
    Bjt0Bundle, CCCSBundle, CCVSBundle, CapacitorBundle, CoupledInductorsBundle, DiodeBundle,
    Element, Elements, ISourceBundle, ISourcePulseBundle, ISourceSinBundle, InductorBundle,
    Jfet0Bundle, Mos0Bundle, ResistorBundle, TempSourceBundle, Unit, VCCSBundle, VCVSBundle,
    VSourceBundle, VSourcePulseBundle, VSourceSinBundle,
};
use crate::sim::commands::{ACMode, AcSweep, NoiseSpec, SimulationCommand, StepSpec, StepTarget};
use crate::sim::options::SimulationOption;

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

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Num(String),
    Str(String),
    Bool(bool),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Comma,
    Eq,
    Plus,
    Minus,
    Star,
    Slash,
    Dot,
    Newline,
    Eof,
}

#[derive(Debug, Clone)]
struct SpTok {
    tok: Tok,
    line: usize,
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Ident(String),
    Str(String),
    Bool(bool),
    Array(Vec<Self>),
    Call {
        name: String,
        args: Vec<(Option<String>, Self)>,
    },
    UnaryMinus(Box<Self>),
    Bin(Box<Self>, char, Box<Self>),
}

#[derive(Debug, Clone)]
struct PortArg {
    name: Option<String>,
    value: String,
    line: usize,
}

#[derive(Debug, Clone)]
struct ParamArg {
    key: Option<String>,
    value: Expr,
}

#[derive(Debug, Clone)]
struct InstanceStmt {
    name: String,
    ports: Vec<PortArg>,
    params: Vec<ParamArg>,
    line: usize,
}

#[derive(Debug, Clone)]
struct SimStmt {
    kind: String,
    params: Vec<ParamArg>,
    line: usize,
}

#[derive(Debug, Clone)]
struct StepStmt {
    target: String,
    params: Vec<ParamArg>,
    line: usize,
}

#[derive(Debug, Clone)]
struct ModelStmt {
    name: String,
    kind: String,
    params: Vec<ParamArg>,
    line: usize,
}

#[derive(Debug, Clone)]
struct SubcktStmt {
    name: String,
    ports: Vec<String>,
    body: Vec<Stmt>,
    line: usize,
}

#[derive(Debug, Clone)]
enum Stmt {
    Option {
        key: String,
        value: Expr,
        line: usize,
    },
    Model(ModelStmt),
    Subckt(SubcktStmt),
    Param {
        key: String,
        value: Expr,
        line: usize,
    },
    Instance(InstanceStmt),
    Sim(SimStmt),
    Step(StepStmt),
    Ic {
        entries: Vec<ParamArg>,
        line: usize,
    },
}
fn lex(src: &str) -> Result<Vec<SpTok>, FrontendError> {
    let mut out = Vec::new();
    let mut chars = src.chars().peekable();
    let mut line = 1usize;
    while let Some(&ch) = chars.peek() {
        lex_one(ch, &mut chars, &mut out, &mut line)?;
    }
    out.push(SpTok {
        tok: Tok::Eof,
        line,
    });
    Ok(out)
}

fn lex_one(
    ch: char,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut Vec<SpTok>,
    line: &mut usize,
) -> Result<(), FrontendError> {
    if ch == ' ' || ch == '\t' || ch == '\r' {
        chars.next();
        return Ok(());
    }
    if ch == '\n' {
        out.push(SpTok {
            tok: Tok::Newline,
            line: *line,
        });
        *line += 1;
        chars.next();
        return Ok(());
    }
    if ch == '/' {
        return lex_slash(chars, out, *line);
    }
    if ch == '"' {
        return lex_string(chars, out, *line);
    }
    if ch.is_ascii_digit()
        || (ch == '.' && chars.clone().nth(1).is_some_and(|d| d.is_ascii_digit()))
    {
        return lex_number(chars, out, *line);
    }
    if ch.is_ascii_alphabetic() || ch == '_' {
        return lex_ident(chars, out, *line);
    }
    lex_punct(ch, chars, out, *line)
}

fn lex_punct(
    ch: char,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut Vec<SpTok>,
    line: usize,
) -> Result<(), FrontendError> {
    let tok = match ch {
        '(' => Tok::LParen,
        ')' => Tok::RParen,
        '{' => Tok::LBrace,
        '}' => Tok::RBrace,
        '[' => Tok::LBracket,
        ']' => Tok::RBracket,
        ':' => Tok::Colon,
        ',' => Tok::Comma,
        '=' => Tok::Eq,
        '+' => Tok::Plus,
        '-' => Tok::Minus,
        '*' => Tok::Star,
        '.' => Tok::Dot,
        _ => {
            return Err(FrontendError::ParseError(format!(
                "unexpected character '{ch}' at line {line}"
            )));
        }
    };
    chars.next();
    out.push(SpTok { tok, line });
    Ok(())
}

fn lex_slash(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut Vec<SpTok>,
    line: usize,
) -> Result<(), FrontendError> {
    chars.next();
    if chars.peek() == Some(&'/') {
        while let Some(&c) = chars.peek() {
            if c == '\n' {
                break;
            }
            chars.next();
        }
        return Ok(());
    }
    out.push(SpTok {
        tok: Tok::Slash,
        line,
    });
    Ok(())
}

fn lex_string(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut Vec<SpTok>,
    line: usize,
) -> Result<(), FrontendError> {
    chars.next();
    let mut s = String::new();
    loop {
        let Some(c) = chars.next() else {
            return Err(FrontendError::ParseError(format!(
                "unterminated string at line {line}"
            )));
        };
        if c == '"' {
            break;
        }
        if c == '\\' {
            s.push(lex_escape(chars, line)?);
        } else {
            s.push(c);
        }
    }
    out.push(SpTok {
        tok: Tok::Str(s),
        line,
    });
    Ok(())
}

fn lex_escape(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    line: usize,
) -> Result<char, FrontendError> {
    match chars.next() {
        Some('n') => Ok('\n'),
        Some('t') => Ok('\t'),
        Some('\\') => Ok('\\'),
        Some('"') => Ok('"'),
        Some(c) => Ok(c),
        None => Err(FrontendError::ParseError(format!(
            "unterminated string at line {line}"
        ))),
    }
}

fn lex_number(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut Vec<SpTok>,
    line: usize,
) -> Result<(), FrontendError> {
    let mut n = String::new();
    while let Some(&d) = chars.peek() {
        if d.is_ascii_digit() || d == '.' {
            n.push(d);
            chars.next();
        } else {
            break;
        }
    }
    lex_exponent(chars, &mut n);
    while let Some(&d) = chars.peek() {
        if d.is_ascii_alphabetic() {
            n.push(d);
            chars.next();
        } else {
            break;
        }
    }
    out.push(SpTok {
        tok: Tok::Num(n),
        line,
    });
    Ok(())
}

fn lex_exponent(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, n: &mut String) {
    let Some(&e) = chars.peek() else {
        return;
    };
    if e != 'e' && e != 'E' {
        return;
    }
    let mut look = chars.clone();
    look.next();
    let sign = look.peek().copied();
    let valid = sign == Some('+') || sign == Some('-') || sign.is_some_and(|d| d.is_ascii_digit());
    if !valid {
        return;
    }
    n.push(e);
    chars.next();
    if let Some(&s) = chars.peek()
        && (s == '+' || s == '-')
    {
        n.push(s);
        chars.next();
    }
    while let Some(&d) = chars.peek() {
        if d.is_ascii_digit() {
            n.push(d);
            chars.next();
        } else {
            break;
        }
    }
}

fn lex_ident(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut Vec<SpTok>,
    line: usize,
) -> Result<(), FrontendError> {
    let mut id = String::new();
    while let Some(&d) = chars.peek() {
        if d.is_ascii_alphanumeric() || d == '_' {
            id.push(d);
            chars.next();
        } else {
            break;
        }
    }
    let tok = match id.as_str() {
        "true" => Tok::Bool(true),
        "false" => Tok::Bool(false),
        _ => Tok::Ident(id),
    };
    out.push(SpTok { tok, line });
    Ok(())
}
struct P {
    toks: Vec<SpTok>,
    i: usize,
}

impl P {
    const fn new(toks: Vec<SpTok>) -> Self {
        Self { toks, i: 0 }
    }

    fn peek(&self) -> &Tok {
        self.toks.get(self.i).map(|t| &t.tok).unwrap_or(&Tok::Eof)
    }

    fn line(&self) -> usize {
        self.toks.get(self.i).map(|t| t.line).unwrap_or(0)
    }

    fn at(&self, t: &Tok) -> bool {
        self.peek() == t
    }

    fn bump(&mut self) -> SpTok {
        let t = self.toks.get(self.i).cloned().unwrap_or(SpTok {
            tok: Tok::Eof,
            line: 0,
        });
        if self.i < self.toks.len() {
            self.i += 1;
        }
        t
    }

    fn eat_newlines(&mut self) {
        while self.at(&Tok::Newline) {
            self.bump();
        }
    }

    fn expect_ident(&mut self, ctx: &str) -> Result<String, FrontendError> {
        let line = self.line();
        match self.bump().tok {
            Tok::Ident(s) => Ok(s),
            other => Err(FrontendError::ParseError(format!(
                "expected identifier {ctx} at line {line}, got {other:?}"
            ))),
        }
    }

    fn expect(&mut self, want: Tok, ctx: &str) -> Result<(), FrontendError> {
        let line = self.line();
        let got = self.bump().tok;
        if got == want {
            Ok(())
        } else {
            Err(FrontendError::ParseError(format!(
                "expected {want:?} {ctx} at line {line}, got {got:?}"
            )))
        }
    }
}
fn parse_number(raw: &str, line: usize) -> Result<f64, FrontendError> {
    let (mant, suf) = split_num_suffix(raw);
    let base = mant
        .parse::<f64>()
        .map_err(|_| FrontendError::ParseError(format!("invalid number '{raw}' at line {line}")))?;
    let mult = suffix_mult(suf, line)?;
    Ok(base * mult)
}

fn split_num_suffix(raw: &str) -> (&str, &str) {
    let idx = find_suffix_start(raw);
    raw.split_at(idx)
}

fn find_suffix_start(raw: &str) -> usize {
    let bytes = raw.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_alphabetic() {
        i -= 1;
    }
    // keep exponent 'e'/'E' if it is scientific notation
    if i > 0 && (bytes[i - 1] == b'e' || bytes[i - 1] == b'E') && i < bytes.len() {
        let exp_ok = raw[i..].chars().all(|c| c.is_ascii_digit());
        if !exp_ok {
            // could be '1e3' parsed as exponent earlier? no, lex_exponent consumed digits.
            // but suffix like "meg" starts with m not e.
        }
    }
    // if suffix starts at position where previous is e/E and looks like exponent, don't treat as suffix
    if i > 0 && (bytes[i - 1] == b'e' || bytes[i - 1] == b'E') {
        let before_e = &raw[..i - 1];
        let after_e = &raw[i..];
        let exp_digits = !after_e.is_empty() && after_e.chars().all(|c| c.is_ascii_digit());
        let mant_ok = !before_e.is_empty()
            && before_e
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == '+' || c == '-');
        if exp_digits && mant_ok {
            return raw.len();
        }
    }
    i
}

fn suffix_mult(suf: &str, line: usize) -> Result<f64, FrontendError> {
    match suf {
        "" => Ok(1.0),
        "f" => Ok(1e-15),
        "p" => Ok(1e-12),
        "n" => Ok(1e-9),
        "u" => Ok(1e-6),
        "m" => Ok(1e-3),
        "k" => Ok(1e3),
        "meg" => Ok(1e6),
        "g" => Ok(1e9),
        "t" => Ok(1e12),
        "M" | "MEG" => Err(FrontendError::ParseError(format!(
            "suffix '{suf}' is not allowed at line {line}; use 'meg'"
        ))),
        _ => Err(FrontendError::ParseError(format!(
            "unknown suffix '{suf}' at line {line}"
        ))),
    }
}

fn eval_expr(expr: &Expr, scope: &HashMap<String, f64>, line: usize) -> Result<f64, FrontendError> {
    match expr {
        Expr::Num(v) => Ok(*v),
        Expr::Ident(name) => scope.get(name).copied().ok_or_else(|| {
            FrontendError::ParseError(format!("unknown identifier '{name}' at line {line}"))
        }),
        Expr::UnaryMinus(inner) => Ok(-eval_expr(inner, scope, line)?),
        Expr::Bin(l, op, r) => eval_bin(l, *op, r, scope, line),
        Expr::Bool(b) => Err(FrontendError::ParseError(format!(
            "expected numeric expression, got bool {b} at line {line}"
        ))),
        Expr::Str(_) | Expr::Array(_) => Err(FrontendError::ParseError(format!(
            "expected numeric expression at line {line}"
        ))),
        Expr::Call { name, args } => Err(FrontendError::ParseError(format!(
            "unexpected call '{name}' ({} args) in numeric expression at line {line}",
            args.len()
        ))),
    }
}

fn eval_bin(
    l: &Expr,
    op: char,
    r: &Expr,
    scope: &HashMap<String, f64>,
    line: usize,
) -> Result<f64, FrontendError> {
    let lv = eval_expr(l, scope, line)?;
    let rv = eval_expr(r, scope, line)?;
    match op {
        '+' => Ok(lv + rv),
        '-' => Ok(lv - rv),
        '*' => Ok(lv * rv),
        '/' => Ok(lv / rv),
        _ => Err(FrontendError::ParseError(format!(
            "unknown operator '{op}' at line {line}"
        ))),
    }
}

fn expr_as_ident(expr: &Expr, line: usize) -> Result<String, FrontendError> {
    match expr {
        Expr::Ident(s) => Ok(s.clone()),
        _ => Err(FrontendError::ParseError(format!(
            "expected identifier at line {line}"
        ))),
    }
}

fn expr_as_stringish(expr: &Expr, line: usize) -> Result<String, FrontendError> {
    match expr {
        Expr::Ident(s) | Expr::Str(s) => Ok(s.clone()),
        _ => Err(FrontendError::ParseError(format!(
            "expected string/identifier at line {line}"
        ))),
    }
}
fn parse_program(toks: &[SpTok]) -> Result<Vec<Stmt>, FrontendError> {
    let mut p = P::new(toks.to_vec());
    let mut out = Vec::new();
    p.eat_newlines();
    while !matches!(p.peek(), Tok::Eof) {
        out.push(parse_stmt(&mut p)?);
        p.eat_newlines();
    }
    Ok(out)
}

fn parse_stmt(p: &mut P) -> Result<Stmt, FrontendError> {
    let line = p.line();
    let name = p.expect_ident("at statement start")?;
    parse_stmt_after_name(p, name, line)
}

fn parse_stmt_after_name(p: &mut P, name: String, line: usize) -> Result<Stmt, FrontendError> {
    match name.as_str() {
        "end" => Err(FrontendError::ParseError(format!(
            "'end' is not allowed at line {line}"
        ))),
        "option" => parse_option(p, line),
        "model" => parse_model(p, line),
        "sim" => parse_sim(p, name, line),
        "step" => parse_step(p, line),
        "ic" => parse_ic(p, line),
        "subckt" => parse_subckt(p, line),
        "param" => parse_param_stmt(p, line),
        _ => parse_instance(p, name, line),
    }
}

fn parse_option(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let key = p.expect_ident("option name")?;
    p.expect(Tok::Eq, "in option")?;
    let value = parse_expr(p)?;
    Ok(Stmt::Option { key, value, line })
}

#[rustfmt::skip]
fn parse_model(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let name = p.expect_ident("model name")?;
    let kind = p.expect_ident("model kind")?;
    let params = parse_param_block(p)?;
    Ok(Stmt::Model(ModelStmt { name, kind, params, line }))
}

fn parse_param_stmt(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let key = p.expect_ident("param name")?;
    if matches!(p.peek(), Tok::Eq) {
        p.bump();
    } else {
        p.expect(Tok::Colon, "after param name")?;
    }
    let value = parse_expr(p)?;
    Ok(Stmt::Param { key, value, line })
}

#[rustfmt::skip]
fn parse_subckt(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let name = p.expect_ident("subckt name")?;
    p.expect(Tok::LParen, "for subckt ports")?;
    let mut ports = Vec::new();
    if !matches!(p.peek(), Tok::RParen) {
        loop {
            ports.push(p.expect_ident("subckt port")?);
            if matches!(p.peek(), Tok::Comma) {
                p.bump();
                if matches!(p.peek(), Tok::RParen) { break; }
                continue;
            }
            break;
        }
    }
    p.expect(Tok::RParen, "to close subckt ports")?;
    p.expect(Tok::LBrace, "to open subckt body")?;
    p.eat_newlines();
    let mut body = Vec::new();
    while !matches!(p.peek(), Tok::RBrace | Tok::Eof) {
        body.push(parse_stmt(p)?);
        p.eat_newlines();
    }
    p.expect(Tok::RBrace, "to close subckt body")?;
    Ok(Stmt::Subckt(SubcktStmt { name, ports, body, line }))
}

fn parse_sim(p: &mut P, name: String, line: usize) -> Result<Stmt, FrontendError> {
    debug_assert_eq!(name, "sim");
    let kind = p.expect_ident("sim kind")?;
    let params = if matches!(p.peek(), Tok::LBrace) {
        parse_param_block(p)?
    } else {
        Vec::new()
    };
    Ok(Stmt::Sim(SimStmt { kind, params, line }))
}

fn parse_step(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let kind = p.expect_ident("step kind")?;
    if kind != "param" {
        return Err(FrontendError::ParseError(format!(
            "unsupported step kind '{kind}' at line {line}"
        )));
    }
    let target = parse_target(p, line)?;
    let params = parse_param_block(p)?;
    Ok(Stmt::Step(StepStmt {
        target,
        params,
        line,
    }))
}

fn parse_target(p: &mut P, line: usize) -> Result<String, FrontendError> {
    let mut s = p.expect_ident("step target")?;
    if s.is_empty() {
        return Err(FrontendError::ParseError(format!(
            "empty step target at line {line}"
        )));
    }
    if matches!(p.peek(), Tok::Dot) {
        p.bump();
        let part = p.expect_ident("step target param")?;
        s.push('.');
        s.push_str(&part);
    }
    Ok(s)
}

fn parse_ic(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let entries = parse_param_block(p)?;
    Ok(Stmt::Ic { entries, line })
}

fn parse_instance(p: &mut P, name: String, line: usize) -> Result<Stmt, FrontendError> {
    let (ports, params) = parse_instance_tail(p, &name, line)?;
    Ok(Stmt::Instance(InstanceStmt {
        name,
        ports,
        params,
        line,
    }))
}

fn parse_instance_tail(
    p: &mut P,
    name: &str,
    line: usize,
) -> Result<(Vec<PortArg>, Vec<ParamArg>), FrontendError> {
    if matches!(p.peek(), Tok::LParen) {
        let ports = parse_port_args(p)?;
        let params = if matches!(p.peek(), Tok::LBrace) {
            parse_param_block(p)?
        } else {
            Vec::new()
        };
        return Ok((ports, params));
    }
    if matches!(p.peek(), Tok::LBrace) {
        return Ok((Vec::new(), parse_param_block(p)?));
    }
    Err(FrontendError::ParseError(format!(
        "expected '(' or '{{' after instance '{name}' at line {line}"
    )))
}
fn parse_port_args(p: &mut P) -> Result<Vec<PortArg>, FrontendError> {
    p.expect(Tok::LParen, "for port list")?;
    let mut out = Vec::new();
    if matches!(p.peek(), Tok::RParen) {
        p.bump();
        return Ok(out);
    }
    loop {
        out.push(parse_port_arg(p)?);
        if matches!(p.peek(), Tok::Comma) {
            p.bump();
            if matches!(p.peek(), Tok::RParen) {
                break;
            }
            continue;
        }
        break;
    }
    p.expect(Tok::RParen, "to close port list")?;
    Ok(out)
}

fn parse_port_arg(p: &mut P) -> Result<PortArg, FrontendError> {
    let line = p.line();
    let first = parse_port_value(p)?;
    if matches!(p.peek(), Tok::Colon) {
        p.bump();
        let value = parse_port_value(p)?;
        return Ok(PortArg {
            name: Some(first),
            value,
            line,
        });
    }
    Ok(PortArg {
        name: None,
        value: first,
        line,
    })
}

fn parse_port_value(p: &mut P) -> Result<String, FrontendError> {
    let line = p.line();
    match p.bump().tok {
        Tok::Ident(s) => Ok(s),
        Tok::Num(s) => Ok(s),
        other => Err(FrontendError::ParseError(format!(
            "expected port value at line {line}, got {other:?}"
        ))),
    }
}

fn parse_param_block(p: &mut P) -> Result<Vec<ParamArg>, FrontendError> {
    p.expect(Tok::LBrace, "for param block")?;
    p.eat_newlines();
    let mut out = Vec::new();
    let mut seen_named = false;
    while !matches!(p.peek(), Tok::RBrace | Tok::Eof) {
        let entry = parse_param_entry(p)?;
        if entry.key.is_some() {
            seen_named = true;
        } else if seen_named {
            return Err(FrontendError::ParseError(format!(
                "positional param after named param at line {}",
                p.line()
            )));
        }
        out.push(entry);
        eat_separators(p);
    }
    p.expect(Tok::RBrace, "to close param block")?;
    Ok(out)
}

fn eat_separators(p: &mut P) {
    while matches!(p.peek(), Tok::Comma | Tok::Newline) {
        p.bump();
    }
}

fn parse_param_entry(p: &mut P) -> Result<ParamArg, FrontendError> {
    if let Tok::Ident(name) = p.peek().clone()
        && matches!(p.toks.get(p.i + 1).map(|t| &t.tok), Some(Tok::Colon))
    {
        p.bump();
        p.bump();
        let value = parse_expr(p)?;
        return Ok(ParamArg {
            key: Some(name),
            value,
        });
    }
    let value = parse_expr(p)?;
    Ok(ParamArg { key: None, value })
}
fn parse_expr(p: &mut P) -> Result<Expr, FrontendError> {
    parse_add(p)
}

fn parse_add(p: &mut P) -> Result<Expr, FrontendError> {
    let mut node = parse_mul(p)?;
    while matches!(p.peek(), Tok::Plus | Tok::Minus) {
        let op = match p.bump().tok {
            Tok::Plus => '+',
            Tok::Minus => '-',
            _ => '+',
        };
        let rhs = parse_mul(p)?;
        node = Expr::Bin(Box::new(node), op, Box::new(rhs));
    }
    Ok(node)
}

fn parse_mul(p: &mut P) -> Result<Expr, FrontendError> {
    let mut node = parse_unary(p)?;
    while matches!(p.peek(), Tok::Star | Tok::Slash) {
        let op = match p.bump().tok {
            Tok::Star => '*',
            Tok::Slash => '/',
            _ => '*',
        };
        let rhs = parse_unary(p)?;
        node = Expr::Bin(Box::new(node), op, Box::new(rhs));
    }
    Ok(node)
}

fn parse_unary(p: &mut P) -> Result<Expr, FrontendError> {
    if matches!(p.peek(), Tok::Minus) {
        p.bump();
        return Ok(Expr::UnaryMinus(Box::new(parse_unary(p)?)));
    }
    if matches!(p.peek(), Tok::Plus) {
        p.bump();
        return parse_unary(p);
    }
    parse_primary(p)
}

fn parse_primary(p: &mut P) -> Result<Expr, FrontendError> {
    let line = p.line();
    match p.peek().clone() {
        Tok::Num(s) => {
            p.bump();
            Ok(Expr::Num(parse_number(&s, line)?))
        }
        Tok::Ident(s) => parse_ident_or_call(p, s),
        Tok::Str(s) => {
            p.bump();
            Ok(Expr::Str(s))
        }
        Tok::Bool(b) => {
            p.bump();
            Ok(Expr::Bool(b))
        }
        Tok::LParen => parse_paren_expr(p),
        Tok::LBracket => parse_array_expr(p),
        other => Err(FrontendError::ParseError(format!(
            "unexpected token {other:?} in expression at line {line}"
        ))),
    }
}

fn parse_ident_or_call(p: &mut P, s: String) -> Result<Expr, FrontendError> {
    p.bump();
    if !matches!(p.peek(), Tok::LParen) {
        return Ok(Expr::Ident(s));
    }
    p.bump();
    let args = parse_call_args(p)?;
    p.expect(Tok::RParen, "to close call")?;
    Ok(Expr::Call { name: s, args })
}

fn parse_call_args(p: &mut P) -> Result<Vec<(Option<String>, Expr)>, FrontendError> {
    let mut out = Vec::new();
    if matches!(p.peek(), Tok::RParen) {
        return Ok(out);
    }
    loop {
        out.push(parse_call_arg(p)?);
        if matches!(p.peek(), Tok::Comma) {
            p.bump();
            if matches!(p.peek(), Tok::RParen) {
                break;
            }
            continue;
        }
        break;
    }
    Ok(out)
}

fn parse_call_arg(p: &mut P) -> Result<(Option<String>, Expr), FrontendError> {
    if let Tok::Ident(name) = p.peek().clone()
        && matches!(p.toks.get(p.i + 1).map(|t| &t.tok), Some(Tok::Colon))
    {
        p.bump();
        p.bump();
        let v = parse_expr(p)?;
        return Ok((Some(name), v));
    }
    Ok((None, parse_expr(p)?))
}

fn parse_paren_expr(p: &mut P) -> Result<Expr, FrontendError> {
    p.bump();
    let first = parse_expr(p)?;
    if matches!(p.peek(), Tok::Comma) {
        let mut out = vec![first];
        while matches!(p.peek(), Tok::Comma) {
            p.bump();
            if matches!(p.peek(), Tok::RParen) {
                break;
            }
            out.push(parse_expr(p)?);
        }
        p.expect(Tok::RParen, "to close tuple")?;
        return Ok(Expr::Array(out));
    }
    p.expect(Tok::RParen, "to close expression")?;
    Ok(first)
}

fn parse_array_expr(p: &mut P) -> Result<Expr, FrontendError> {
    p.bump();
    let mut out = Vec::new();
    if matches!(p.peek(), Tok::RBracket) {
        p.bump();
        return Ok(Expr::Array(out));
    }
    loop {
        out.push(parse_expr(p)?);
        if matches!(p.peek(), Tok::Comma) {
            p.bump();
            if matches!(p.peek(), Tok::RBracket) {
                break;
            }
            continue;
        }
        break;
    }
    p.expect(Tok::RBracket, "to close array")?;
    Ok(Expr::Array(out))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dom {
    E,
    T,
}

struct LCtx {
    commands: Vec<SimulationCommand>,
    options: Vec<SimulationOption>,
    store: Elements,
    variables: Vec<Variable>,
    var_map: HashMap<Arc<str>, usize>,
    subcircuits: Vec<SubCircuit>,
    models: HashMap<String, ModelParams>,
    steps: Vec<StepSpec>,
    scope: HashMap<String, f64>,
    subckt_defs: HashMap<String, SubcktStmt>,
    ics: Vec<crate::frontends::InitialCondition>,
}

impl LCtx {
    fn new() -> Self {
        Self {
            commands: Vec::new(),
            options: Vec::new(),
            store: Elements::default(),
            variables: Vec::new(),
            var_map: HashMap::new(),
            subcircuits: Vec::new(),
            models: HashMap::new(),
            steps: Vec::new(),
            scope: HashMap::new(),
            subckt_defs: HashMap::new(),
            ics: Vec::new(),
        }
    }

    fn num(&self, e: &Expr, line: usize) -> Result<f64, FrontendError> {
        eval_expr(e, &self.scope, line)
    }
}

fn lower(stmts: Vec<Stmt>) -> Result<Simulation, FrontendError> {
    let mut ctx = LCtx::new();
    stmts
        .into_iter()
        .try_for_each(|s| lower_stmt(&mut ctx, s))?;
    if ctx.commands.is_empty() {
        ctx.commands.push(SimulationCommand::Op);
    }
    Ok(Simulation::new(
        ctx.commands,
        ctx.options,
        ctx.store,
        ctx.variables,
        ctx.subcircuits,
        ctx.models,
    )
    .with_steps(ctx.steps)
    .with_initial_conditions(ctx.ics))
}

fn validate_subckt_body(body: &[Stmt]) -> Result<(), FrontendError> {
    body.iter().try_for_each(|s| match s {
        Stmt::Option { line, .. } => Err(FrontendError::ParseError(format!(
            "option not allowed inside subckt at line {line}"
        ))),
        Stmt::Sim(sim) => Err(FrontendError::ParseError(format!(
            "sim not allowed inside subckt at line {}",
            sim.line
        ))),
        Stmt::Step(step) => Err(FrontendError::ParseError(format!(
            "step not allowed inside subckt at line {}",
            step.line
        ))),
        Stmt::Ic { line, .. } => Err(FrontendError::ParseError(format!(
            "ic not allowed inside subckt at line {line}"
        ))),
        Stmt::Subckt(sc) => validate_subckt_body(&sc.body),
        Stmt::Model(_) | Stmt::Param { .. } | Stmt::Instance(_) => Ok(()),
    })
}
fn lower_stmt(ctx: &mut LCtx, s: Stmt) -> Result<(), FrontendError> {
    match s {
        Stmt::Option { key, value, line } => lower_option(ctx, &key, &value, line),
        Stmt::Model(m) => lower_model(ctx, m),
        Stmt::Subckt(sc) => {
            validate_subckt_body(&sc.body)?;
            ctx.subckt_defs.insert(sc.name.clone(), sc);
            Ok(())
        }
        Stmt::Param { line, .. } => Err(FrontendError::ParseError(format!(
            "param is only allowed inside subckt at line {line}"
        ))),
        Stmt::Instance(inst) => lower_instance(ctx, inst),
        Stmt::Sim(sim) => lower_sim(ctx, sim),
        Stmt::Step(step) => lower_step(ctx, step),
        Stmt::Ic { entries, line } => entries.iter().try_for_each(|p| {
            let name = p.key.clone().ok_or_else(|| {
                FrontendError::ParseError(format!("ic entry must be named at line {line}"))
            })?;
            if name == "0" {
                let msg = format!("ic cannot target ground node at line {line}");
                return Err(FrontendError::ParseError(msg));
            }
            let val = ctx.num(&p.value, line)?;
            if ctx.ics.iter().any(|ic| ic.name.as_ref() == name.as_str()) {
                let msg = format!("duplicate ic entry '{name}' at line {line}");
                return Err(FrontendError::ParseError(msg));
            }
            ctx.ics.push(crate::frontends::InitialCondition {
                name: Arc::from(name.as_str()),
                value: val,
                kind: crate::frontends::IcTargetKind::Auto,
            });
            Ok(())
        }),
    }
}
fn lower_option(ctx: &mut LCtx, key: &str, value: &Expr, line: usize) -> Result<(), FrontendError> {
    match key {
        "temp" => {
            let k = ctx.num(value, line)?;
            ctx.options
                .push(SimulationOption::Temp(k - crate::spot::CELSIUS_OFFSET));
            ctx.scope.insert("temp".to_string(), k);
            Ok(())
        }
        "abstol" => {
            ctx.options
                .push(SimulationOption::AbsTol(ctx.num(value, line)?));
            Ok(())
        }
        "reltol" => {
            ctx.options
                .push(SimulationOption::RelTol(ctx.num(value, line)?));
            Ok(())
        }
        "gmin" => {
            ctx.options
                .push(SimulationOption::GMin(ctx.num(value, line)?));
            Ok(())
        }
        _ => Err(FrontendError::ParseError(format!(
            "unknown option '{key}' at line {line}"
        ))),
    }
}

fn lower_model(ctx: &mut LCtx, m: ModelStmt) -> Result<(), FrontendError> {
    let model_type = model_type_of(&m.kind, m.line)?;
    let mut params = HashMap::new();
    m.params
        .iter()
        .try_for_each(|p| -> Result<(), FrontendError> {
            let k = p.key.clone().ok_or_else(|| {
                FrontendError::ParseError(format!("model param must be named at line {}", m.line))
            })?;
            if k == "dom" {
                let msg = format!("dom is not allowed on model at line {}", m.line);
                return Err(FrontendError::ParseError(msg));
            }
            params.insert(k, ctx.num(&p.value, m.line)?);
            Ok(())
        })?;
    ctx.models
        .insert(m.name, ModelParams { model_type, params });
    Ok(())
}

fn model_type_of(kind: &str, line: usize) -> Result<ModelType, FrontendError> {
    match kind {
        "diode" => Ok(ModelType::Diode),
        "npn" => Ok(ModelType::Npn),
        "pnp" => Ok(ModelType::Pnp),
        "nmos" => Ok(ModelType::Nmos),
        "pmos" => Ok(ModelType::Pmos),
        "njf" => Ok(ModelType::Nfet),
        "pjf" => Ok(ModelType::Pfet),
        _ => Err(FrontendError::ParseError(format!(
            "unsupported model kind '{kind}' at line {line}"
        ))),
    }
}

fn get_param<'a>(params: &'a [ParamArg], key: &str) -> Option<&'a Expr> {
    params
        .iter()
        .find(|p| p.key.as_deref() == Some(key))
        .map(|p| &p.value)
}
fn has_param(params: &[ParamArg], key: &str) -> bool {
    params.iter().any(|p| p.key.as_deref() == Some(key))
}

fn param_num(
    ctx: &LCtx,
    params: &[ParamArg],
    key: &str,
    line: usize,
) -> Result<f64, FrontendError> {
    let v = get_param(params, key).ok_or_else(|| {
        FrontendError::ParseError(format!("missing param '{key}' at line {line}"))
    })?;
    ctx.num(v, line)
}
fn param_num_opt(
    ctx: &LCtx,
    params: &[ParamArg],
    key: &str,
    line: usize,
) -> Result<Option<f64>, FrontendError> {
    get_param(params, key).map(|v| ctx.num(v, line)).transpose()
}
fn param_primary(
    ctx: &LCtx,
    params: &[ParamArg],
    key: &str,
    line: usize,
) -> Result<f64, FrontendError> {
    if let Some(v) = get_param(params, key) {
        return ctx.num(v, line);
    }
    if let Some(p) = params.first()
        && p.key.is_none()
    {
        return ctx.num(&p.value, line);
    }
    Err(FrontendError::ParseError(format!(
        "missing param '{key}' at line {line}"
    )))
}
fn parse_dom(params: &[ParamArg], line: usize) -> Result<Dom, FrontendError> {
    let found = params.iter().find(|p| p.key.as_deref() == Some("dom"));
    found.map_or(Ok(Dom::E), |p| dom_from_expr(&p.value, line))
}

fn dom_from_expr(v: &Expr, line: usize) -> Result<Dom, FrontendError> {
    let s = expr_as_stringish(v, line)?;
    match s.as_str() {
        "e" => Ok(Dom::E),
        "t" => Ok(Dom::T),
        _ => Err(FrontendError::ParseError(format!(
            "invalid dom '{s}' at line {line} (expected e|t)"
        ))),
    }
}

#[rustfmt::skip]
fn bind_ports(ports: &[PortArg], sig: &[&str], keyword_only: &[&str], line: usize) -> Result<HashMap<String, String>, FrontendError> {
    let mut out = HashMap::new();
    let mut seen_named = false;
    let mut pos = 0usize;
    ports.iter().try_for_each(|p| -> Result<(), FrontendError> {
        if let Some(name) = &p.name {
            seen_named = true;
            let known = sig.iter().any(|s| s == name) || keyword_only.iter().any(|s| s == name);
            if !known { return Err(FrontendError::ParseError(format!("unknown port '{name}' at line {}", p.line))); }
            if out.contains_key(name) { return Err(FrontendError::ParseError(format!("duplicate port '{name}' at line {}", p.line))); }
            out.insert(name.clone(), p.value.clone());
            return Ok(());
        }
        if seen_named { return Err(FrontendError::ParseError(format!("positional port after named port at line {}", p.line))); }
        if pos >= sig.len() {
            if pos < sig.len() + keyword_only.len() {
                return Err(FrontendError::ParseError(format!("optional port '{}' is keyword-only at line {}", keyword_only[pos - sig.len()], p.line)));
            }
            return Err(FrontendError::ParseError(format!("too many ports at line {}", p.line)));
        }
        out.insert(sig[pos].to_string(), p.value.clone());
        pos += 1;
        Ok(())
    })?;
    sig.iter().try_for_each(|req| {
        if out.contains_key(*req) { Ok(()) } else { Err(FrontendError::ParseError(format!("missing port '{req}' at line {line}"))) }
    })?;
    Ok(out)
}

const fn unit_for(dom: Dom) -> Unit {
    match dom {
        Dom::E => Unit::Volt,
        Dom::T => Unit::Kelvin,
    }
}

fn resolve_node(
    ctx: &mut LCtx,
    name: &str,
    dom: Dom,
) -> Result<Option<crate::models::Variable>, FrontendError> {
    crate::frontends::get_variable_checked(
        name,
        unit_for(dom),
        &mut ctx.variables,
        &mut ctx.var_map,
    )
}
fn lower_instance(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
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

fn lower_resistor(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &["th"], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        let r = param_primary(ctx, &inst.params, "r", inst.line)?;
        let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::T)?;
        let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::T)?;
        ctx.store
            .push_element(&Element::Resistor(ResistorBundle::new(
                Arc::from(inst.name.as_str()),
                np,
                nn,
                r,
            )));
        return Ok(());
    }
    let r = param_primary(ctx, &inst.params, "r", inst.line)?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    if let Some(thn) = ports.get("th") {
        let tc1 = param_num_opt(ctx, &inst.params, "tc1", inst.line)?.unwrap_or(0.0);
        let tc2 = param_num_opt(ctx, &inst.params, "tc2", inst.line)?.unwrap_or(0.0);
        let thv = resolve_node(ctx, thn, Dom::T)?;
        ctx.store
            .push_element(&Element::Resistor(ResistorBundle::new_thermal(
                Arc::from(inst.name.as_str()),
                np,
                nn,
                r,
                thv,
                tc1,
                tc2,
            )));
    } else {
        ctx.store
            .push_element(&Element::Resistor(ResistorBundle::new(
                Arc::from(inst.name.as_str()),
                np,
                nn,
                r,
            )));
    }
    Ok(())
}

fn lower_capacitor(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &["th"], inst.line)?;
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for capacitor yet at line {}",
            inst.line
        )));
    }
    let dom = parse_dom(&inst.params, inst.line)?;
    let c = param_primary(ctx, &inst.params, "c", inst.line)?;
    let n0 = ports.get("p").unwrap().clone();
    let n1 = ports.get("n").unwrap().clone();
    if let Some(icv) = get_param(&inst.params, "ic") {
        let v = ctx.num(icv, inst.line)?;
        if n1 == "0" {
            ctx.ics.push(crate::frontends::InitialCondition {
                name: Arc::from(n0.as_str()),
                value: v,
                kind: crate::frontends::IcTargetKind::Node,
            });
        } else if n0 == "0" {
            ctx.ics.push(crate::frontends::InitialCondition {
                name: Arc::from(n1.as_str()),
                value: -v,
                kind: crate::frontends::IcTargetKind::Node,
            });
        } else {
            return Err(FrontendError::ParseError(format!(
                "capacitor {}: IC requires one node to be ground (4B1) at line {}",
                inst.name, inst.line
            )));
        }
    }
    let np = resolve_node(ctx, &n0, dom)?;
    let nn = resolve_node(ctx, &n1, dom)?;
    ctx.store
        .push_element(&Element::Capacitor(CapacitorBundle::new(
            Arc::from(inst.name.as_str()),
            np,
            nn,
            c,
        )));
    Ok(())
}

fn lower_inductor(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &["th"], inst.line)?;
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for inductor yet at line {}",
            inst.line
        )));
    }
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for inductor at line {}",
            inst.line
        )));
    }
    let l = param_primary(ctx, &inst.params, "l", inst.line)?;
    let ic = get_param(&inst.params, "ic")
        .map(|icv| ctx.num(icv, inst.line))
        .transpose()?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let mut ind = InductorBundle::new(Arc::from(inst.name.as_str()), np, nn, l);
    if let Some(v) = ic {
        ind.previous_current = v;
    }
    ctx.store.push_element(&Element::Inductor(ind));
    Ok(())
}
fn params_first_positional(
    ctx: &LCtx,
    params: &[ParamArg],
    line: usize,
) -> Result<Option<f64>, FrontendError> {
    match params.first() {
        Some(p) if p.key.is_none() => Ok(Some(ctx.num(&p.value, line)?)),
        _ => Ok(None),
    }
}

fn call_arg<'a>(args: &'a [(Option<String>, Expr)], name: &str, pos: usize) -> Option<&'a Expr> {
    if let Some((_, e)) = args.iter().find(|(k, _)| k.as_deref() == Some(name)) {
        return Some(e);
    }
    args.get(pos)
        .and_then(|(k, e)| if k.is_none() { Some(e) } else { None })
}

fn lower_v_pulse(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Element, FrontendError> {
    let v1 = call_arg(args, "v1", 0)
        .ok_or_else(|| FrontendError::ParseError(format!("pulse missing v1 at line {line}")))?;
    let v2 = call_arg(args, "v2", 1)
        .ok_or_else(|| FrontendError::ParseError(format!("pulse missing v2 at line {line}")))?;
    let td = call_arg(args, "td", 2)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let tr = call_arg(args, "tr", 3)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let tf = call_arg(args, "tf", 4)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let pw = call_arg(args, "pw", 5)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let per = call_arg(args, "per", 6)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let b = VSourcePulseBundle::builder(Arc::from(name), branch)
        .nodes(np, nn)
        .initial_value(ctx.num(v1, line)?)
        .pulsed_value(ctx.num(v2, line)?)
        .delay_time(td)
        .rise_time(tr)
        .fall_time(tf)
        .pulse_width(pw)
        .period(per)
        .build();
    Ok(Element::VSourcePulse(b))
}

fn lower_v_sin(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Element, FrontendError> {
    let offset = call_arg(args, "offset", 0)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let amplitude = call_arg(args, "amplitude", 1)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let freq = call_arg(args, "freq", 2)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let delay = call_arg(args, "delay", 3)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let damping = call_arg(args, "damping", 4)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    if delay != 0.0 || damping != 0.0 {
        return Err(FrontendError::ParseError(format!(
            "sin delay/damping not supported by existing IR at line {line}"
        )));
    }
    let phase = call_arg(args, "phase", 5)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let b = VSourceSinBundle::builder(Arc::from(name), branch)
        .nodes(np, nn)
        .dc_offset(offset)
        .amplitude(amplitude)
        .frequency(freq)
        .phase(phase)
        .build();
    Ok(Element::VSourceSin(b))
}

fn pwl_point(ctx: &LCtx, it: &Expr, line: usize) -> Result<(f64, f64), FrontendError> {
    let Expr::Array(v) = it else {
        let msg = format!("pwl pair must be a tuple [t,v] at line {line}");
        return Err(FrontendError::ParseError(msg));
    };
    if v.len() != 2 {
        let msg = format!("pwl pair must have 2 values at line {line}");
        return Err(FrontendError::ParseError(msg));
    }
    Ok((ctx.num(&v[0], line)?, ctx.num(&v[1], line)?))
}

fn pwl_points(
    ctx: &LCtx,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Vec<(f64, f64)>, FrontendError> {
    let pairs = call_arg(args, "pairs", 0)
        .ok_or_else(|| FrontendError::ParseError(format!("pwl missing pairs at line {line}")))?;
    let items = match pairs {
        Expr::Array(v) => v,
        _ => {
            let msg = format!("pwl pairs must be an array at line {line}");
            return Err(FrontendError::ParseError(msg));
        }
    };
    if items.is_empty() {
        let msg = format!("pwl pairs must not be empty at line {line}");
        return Err(FrontendError::ParseError(msg));
    }
    items.iter().map(|it| pwl_point(ctx, it, line)).collect()
}

fn lower_v_pwl(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Element, FrontendError> {
    let points = pwl_points(ctx, args, line)?;
    Ok(Element::VSourcePwl(
        crate::models::VSourcePwlBundle::builder(Arc::from(name), branch)
            .nodes(np, nn)
            .points(points)
            .build(),
    ))
}

fn lower_v_tran(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    expr: &Expr,
    line: usize,
) -> Result<Option<Element>, FrontendError> {
    let Expr::Call { name: fname, args } = expr else {
        return Ok(None);
    };
    match fname.as_str() {
        "pulse" => Ok(Some(lower_v_pulse(ctx, name, branch, np, nn, args, line)?)),
        "sin" => Ok(Some(lower_v_sin(ctx, name, branch, np, nn, args, line)?)),
        "pwl" => Ok(Some(lower_v_pwl(ctx, name, branch, np, nn, args, line)?)),
        _ => Err(FrontendError::ParseError(format!(
            "unknown waveform '{fname}' at line {line}"
        ))),
    }
}

fn lower_vsource(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    let name_arc = Arc::from(inst.name.as_str());
    if dom == Dom::T {
        if has_param(&inst.params, "dc")
            || has_param(&inst.params, "ac")
            || has_param(&inst.params, "tran")
        {
            return Err(FrontendError::ParseError(format!(
                "electrical source params not allowed with dom:t at line {}",
                inst.line
            )));
        }
        let temp = param_primary(ctx, &inst.params, "temp", inst.line)?;
        let idx = ctx.variables.len();
        let branch = VariableBuilder::with_index(idx).create_branch(
            &inst.name,
            Unit::Ampere,
            &mut ctx.var_map,
            &mut ctx.variables,
        );
        let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::T)?;
        let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::T)?;
        ctx.store
            .push_element(&Element::TempSource(TempSourceBundle::new(
                name_arc, branch, np, nn, temp,
            )));
        return Ok(());
    }
    let pos = params_first_positional(ctx, &inst.params, inst.line)
        .ok()
        .flatten();
    let dc = param_num_opt(ctx, &inst.params, "dc", inst.line)?
        .or(pos)
        .unwrap_or(0.0);
    let ac = param_num_opt(ctx, &inst.params, "ac", inst.line)?.unwrap_or(0.0);
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(
        &inst.name,
        Unit::Ampere,
        &mut ctx.var_map,
        &mut ctx.variables,
    );
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    if let Some(tran) = get_param(&inst.params, "tran")
        && let Some(elem) = lower_v_tran(
            ctx,
            &inst.name,
            branch.clone(),
            np.clone(),
            nn.clone(),
            tran,
            inst.line,
        )?
    {
        ctx.store.push_element(&elem);
        return Ok(());
    }
    let acv = if ac == 0.0 { None } else { Some(ac) };
    ctx.store.push_element(&Element::VSource(VSourceBundle::new(
        name_arc, branch, np, nn, dc, acv,
    )));
    Ok(())
}

#[rustfmt::skip]
fn lower_i_pulse(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, args: &[(Option<String>, Expr)], line: usize) -> Result<Element, FrontendError> {
    let v1 = call_arg(args, "v1", 0).ok_or_else(|| FrontendError::ParseError(format!("pulse missing v1 at line {line}")))?;
    let v2 = call_arg(args, "v2", 1).ok_or_else(|| FrontendError::ParseError(format!("pulse missing v2 at line {line}")))?;
    let td = call_arg(args, "td", 2).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let tr = call_arg(args, "tr", 3).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let tf = call_arg(args, "tf", 4).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let pw = call_arg(args, "pw", 5).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let per = call_arg(args, "per", 6).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let b = ISourcePulseBundle::builder(Arc::from(name)).nodes(np, nn).initial_value(ctx.num(v1, line)?).pulsed_value(ctx.num(v2, line)?).delay_time(td).rise_time(tr).fall_time(tf).pulse_width(pw).period(per).build();
    Ok(Element::ISourcePulse(b))
}
#[rustfmt::skip]
fn lower_i_sin(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, args: &[(Option<String>, Expr)], line: usize) -> Result<Element, FrontendError> {
    let offset = call_arg(args, "offset", 0).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let amplitude = call_arg(args, "amplitude", 1).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let freq = call_arg(args, "freq", 2).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let phase = call_arg(args, "phase", 5).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let b = ISourceSinBundle::builder(Arc::from(name)).nodes(np, nn).dc_offset(offset).amplitude(amplitude).frequency(freq).phase(phase).build();
    Ok(Element::ISourceSin(b))
}
#[rustfmt::skip]
fn lower_i_pwl(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, args: &[(Option<String>, Expr)], line: usize) -> Result<Element, FrontendError> {
    let points = pwl_points(ctx, args, line)?;
    Ok(Element::ISourcePwl(crate::models::ISourcePwlBundle::builder(Arc::from(name)).nodes(np, nn).points(points).build()))
}
#[rustfmt::skip]
fn lower_i_tran(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, expr: &Expr, line: usize) -> Result<Option<Element>, FrontendError> {
    let Expr::Call { name: fname, args } = expr else { return Ok(None); };
    match fname.as_str() {
        "pulse" => Ok(Some(lower_i_pulse(ctx, name, np, nn, args, line)?)),
        "sin" => Ok(Some(lower_i_sin(ctx, name, np, nn, args, line)?)),
        "pwl" => Ok(Some(lower_i_pwl(ctx, name, np, nn, args, line)?)),
        _ => Err(FrontendError::ParseError(format!("unknown waveform '{fname}' at line {line}"))),
    }
}
#[rustfmt::skip]
fn lower_isource(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        let pos = params_first_positional(ctx, &inst.params, inst.line).ok().flatten();
        let pwr = param_num_opt(ctx, &inst.params, "p", inst.line)?.or(pos)
            .ok_or_else(|| FrontendError::ParseError(format!("missing param 'p' at line {}", inst.line)))?;
        let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::T)?;
        let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::T)?;
        ctx.store.push_element(&Element::ISource(ISourceBundle::new(Arc::from(inst.name.as_str()), np, nn, pwr)));
        return Ok(());
    }
    let pos = params_first_positional(ctx, &inst.params, inst.line).ok().flatten();
    let dc = param_num_opt(ctx, &inst.params, "dc", inst.line)?.or(pos).unwrap_or(0.0);
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    if let Some(tran) = get_param(&inst.params, "tran")
        && let Some(elem) = lower_i_tran(ctx, &inst.name, np.clone(), nn.clone(), tran, inst.line)?
    {
        ctx.store.push_element(&elem);
        return Ok(());
    }
    ctx.store.push_element(&Element::ISource(ISourceBundle::new(Arc::from(inst.name.as_str()), np, nn, dc)));
    Ok(())
}

#[rustfmt::skip]
fn lower_vcvs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n","cp","cn"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for VCVS at line {}", inst.line))); }
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(&inst.name, Unit::Ampere, &mut ctx.var_map, &mut ctx.variables);
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cp = resolve_node(ctx, ports.get("cp").unwrap(), Dom::E)?;
    let cn = resolve_node(ctx, ports.get("cn").unwrap(), Dom::E)?;
    ctx.store.push_element(&Element::VCVS(VCVSBundle::new(Arc::from(inst.name.as_str()), branch, np, nn, cp, cn, Some(VCVSOptions { gain }))));
    Ok(())
}

#[rustfmt::skip]
fn lower_vccs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n","cp","cn"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for VCCS at line {}", inst.line))); }
    let gm = param_primary(ctx, &inst.params, "gm", inst.line)?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cp = resolve_node(ctx, ports.get("cp").unwrap(), Dom::E)?;
    let cn = resolve_node(ctx, ports.get("cn").unwrap(), Dom::E)?;
    ctx.store.push_element(&Element::VCCS(VCCSBundle::new(Arc::from(inst.name.as_str()), np, nn, cp, cn, Some(VCCSOptions { transconductance: gm }))));
    Ok(())
}

#[rustfmt::skip]
fn find_branch_var(ctx: &LCtx, ctrl: &str, line: usize) -> Result<crate::models::Variable, FrontendError> {
    let key = format!("{ctrl}#branch");
    ctx.var_map.get(key.as_str()).map(|idx| ctx.variables[*idx].clone())
        .ok_or_else(|| FrontendError::ParseError(format!("unknown controlling source '{ctrl}' at line {line}")))
}

#[rustfmt::skip]
fn lower_cccs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for CCCS at line {}", inst.line))); }
    let ctrl = get_param(&inst.params, "ctrl").ok_or_else(|| FrontendError::ParseError(format!("missing ctrl at line {}", inst.line))).and_then(|e| expr_as_ident(e, inst.line))?;
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cb = find_branch_var(ctx, &ctrl, inst.line)?;
    ctx.store.push_element(&Element::CCCS(CCCSBundle::new(Arc::from(inst.name.as_str()), np, nn, Some(cb), Some(CCCSOptions { gain }))));
    Ok(())
}

#[rustfmt::skip]
fn lower_ccvs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for CCVS at line {}", inst.line))); }
    let ctrl = get_param(&inst.params, "ctrl").ok_or_else(|| FrontendError::ParseError(format!("missing ctrl at line {}", inst.line))).and_then(|e| expr_as_ident(e, inst.line))?;
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(&inst.name, Unit::Ampere, &mut ctx.var_map, &mut ctx.variables);
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cb = find_branch_var(ctx, &ctrl, inst.line)?;
    ctx.store.push_element(&Element::CCVS(CCVSBundle::new(Arc::from(inst.name.as_str()), branch, np, nn, Some(cb), Some(CCVSOptions { gain }))));
    Ok(())
}

fn reject_primary_sugar(inst: &InstanceStmt, kind: &str) -> Result<(), FrontendError> {
    if inst.params.first().is_some_and(|p| p.key.is_none()) {
        return Err(FrontendError::ParseError(format!(
            "primary sugar not allowed for {kind} at line {}",
            inst.line
        )));
    }
    Ok(())
}

fn lower_bjt(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["c", "b", "e"], &["s", "th"], inst.line)?;
    let allowed = [
        "model", "is", "bf", "nf", "br", "nr", "vaf", "var", "rb", "re", "rc", "cje", "cjc", "dom",
    ];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown BJT parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for BJT yet at line {}",
            inst.line
        )));
    }
    if ports.contains_key("s") {
        return Err(FrontendError::ParseError(format!(
            "substrate port not supported for BJT yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "BJT")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for BJT at line {}",
            inst.line
        )));
    }
    let nc = resolve_node(ctx, ports.get("c").unwrap(), Dom::E)?;
    let nb = resolve_node(ctx, ports.get("b").unwrap(), Dom::E)?;
    let ne = resolve_node(ctx, ports.get("e").unwrap(), Dom::E)?;
    let model_name_str = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name_str.as_ref().and_then(|n| ctx.models.get(n));
    if let Some(n) = &model_name_str
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && !matches!(mp.model_type, ModelType::Npn | ModelType::Pnp)
    {
        return Err(FrontendError::ParseError(format!(
            "model kind mismatch for BJT at line {}",
            inst.line
        )));
    }
    if let Some(n) = &model_name_str
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    let model_name = model_name_str.map(|s| Arc::from(s.as_str()));
    let mut opts = crate::models::bjt::bjt0::Bjt0Options::default();
    if let Some(v) = model_params.and_then(|m| m.params.get("is")).copied() {
        opts.is = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("bf")).copied() {
        opts.beta = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("nf")).copied() {
        opts.n = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("br")).copied() {
        opts.br = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("nr")).copied() {
        opts.nr = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("vaf")).copied() {
        opts.early_voltage = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("var")).copied() {
        opts.var = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("rb")).copied() {
        opts.rb = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("re")).copied() {
        opts.re = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("rc")).copied() {
        opts.rc = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("cje")).copied() {
        opts.cje = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("cjc")).copied() {
        opts.cjc = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "is", inst.line)? {
        opts.is = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "bf", inst.line)? {
        opts.beta = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "nf", inst.line)? {
        opts.n = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "br", inst.line)? {
        opts.br = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "nr", inst.line)? {
        opts.nr = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vaf", inst.line)? {
        opts.early_voltage = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "var", inst.line)? {
        opts.var = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "rb", inst.line)? {
        opts.rb = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "re", inst.line)? {
        opts.re = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "rc", inst.line)? {
        opts.rc = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cje", inst.line)? {
        opts.cje = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cjc", inst.line)? {
        opts.cjc = Some(v);
    }
    ctx.store.push_element(&Element::Bjt0(Bjt0Bundle::new(
        Arc::from(inst.name.as_str()),
        nb,
        nc,
        ne,
        Some(opts),
        model_name,
    )));
    Ok(())
}

fn lower_mosfet(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["d", "g", "s", "b"], &["th"], inst.line)?;
    let allowed = [
        "model", "w", "l", "vto", "kp", "lambda", "gamma", "phi", "dom",
    ];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown MOSFET parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for MOSFET yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "MOSFET")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for MOSFET at line {}",
            inst.line
        )));
    }
    let nd = resolve_node(ctx, ports.get("d").unwrap(), Dom::E)?;
    let ng = resolve_node(ctx, ports.get("g").unwrap(), Dom::E)?;
    let ns = resolve_node(ctx, ports.get("s").unwrap(), Dom::E)?;
    let nb = resolve_node(ctx, ports.get("b").unwrap(), Dom::E)?;
    let model_name = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name.as_ref().and_then(|n| ctx.models.get(n));
    let mut opts = crate::models::mosfet::mos0::Mos0Options::default();
    if let Some(n) = &model_name
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && !matches!(mp.model_type, ModelType::Nmos | ModelType::Pmos)
    {
        return Err(FrontendError::ParseError(format!(
            "model kind mismatch for MOSFET at line {}",
            inst.line
        )));
    }

    if let Some(v) = model_params.and_then(|m| m.params.get("w")).copied() {
        opts.width = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("l")).copied() {
        opts.length = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("kp")).copied() {
        opts.kp = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("vto")).copied() {
        opts.vt0 = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("lambda")).copied() {
        opts.lambda = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("gamma")).copied() {
        opts.gamma = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("phi")).copied() {
        opts.phi = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "w", inst.line)? {
        opts.width = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "l", inst.line)? {
        opts.length = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "kp", inst.line)? {
        opts.kp = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vto", inst.line)? {
        opts.vt0 = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "lambda", inst.line)? {
        opts.lambda = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "gamma", inst.line)? {
        opts.gamma = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "phi", inst.line)? {
        opts.phi = v;
    }
    let mut m = Mos0Bundle::new(Arc::from(inst.name.as_str()), ng, nd, ns, nb, Some(opts));
    m.set_model_name(model_name.map(|s| Arc::from(s.as_str())));
    ctx.store.push_element(&Element::Mos0(m));
    Ok(())
}

fn lower_jfet(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["d", "g", "s"], &["th"], inst.line)?;
    let allowed = ["model", "beta", "vto", "lambda", "kf", "af", "dom"];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown JFET parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for JFET yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "JFET")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for JFET at line {}",
            inst.line
        )));
    }
    let nd = resolve_node(ctx, ports.get("d").unwrap(), Dom::E)?;
    let ng = resolve_node(ctx, ports.get("g").unwrap(), Dom::E)?;
    let ns = resolve_node(ctx, ports.get("s").unwrap(), Dom::E)?;
    let model_name = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name.as_ref().and_then(|n| ctx.models.get(n));
    let mut opts = JfetOptions::default();
    if let Some(n) = &model_name
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && !matches!(mp.model_type, ModelType::Nfet | ModelType::Pfet)
    {
        return Err(FrontendError::ParseError(format!(
            "model kind mismatch for JFET at line {}",
            inst.line
        )));
    }

    if let Some(v) = model_params.and_then(|m| m.params.get("beta")).copied() {
        opts.beta = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("vto")).copied() {
        opts.vto = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("lambda")).copied() {
        opts.lambda = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("is")).copied() {
        opts.is = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("n")).copied() {
        opts.n = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("cgd")).copied() {
        opts.cgd = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("cgs")).copied() {
        opts.cgs = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "beta", inst.line)? {
        opts.beta = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vto", inst.line)? {
        opts.vto = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "lambda", inst.line)? {
        opts.lambda = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "is", inst.line)? {
        opts.is = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "n", inst.line)? {
        opts.n = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cgd", inst.line)? {
        opts.cgd = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cgs", inst.line)? {
        opts.cgs = v;
    }
    ctx.store
        .push_element(&Element::Jfet0(Jfet0Bundle::with_indices(
            Arc::from(inst.name.as_str()),
            nd,
            ng,
            ns,
            ChannelType::NChannel,
            opts,
            model_name.map(|s| Arc::from(s.as_str())),
        )));
    Ok(())
}

fn lower_diode(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["a", "c"], &["th"], inst.line)?;
    let allowed = [
        "model", "is", "n", "rs", "bv", "ibv", "cjo", "vj", "m", "tt", "eg", "xti", "tnom", "ikf",
        "isr", "nr", "kf", "af", "dom",
    ];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown diode parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for diode yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "diode")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for diode at line {}",
            inst.line
        )));
    }
    let na = resolve_node(ctx, ports.get("a").unwrap(), Dom::E)?;
    let nc = resolve_node(ctx, ports.get("c").unwrap(), Dom::E)?;
    let model_name = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name.as_ref().and_then(|n| ctx.models.get(n));
    if let Some(n) = &model_name
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && mp.model_type != ModelType::Diode
    {
        let msg = format!("model kind mismatch for diode at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    let mut opts = crate::models::diode::DiodeOptions::default();
    if let Some(v) = model_params.and_then(|m| m.params.get("is")).copied() {
        opts.is = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("n")).copied() {
        opts.n = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("rs")).copied() {
        opts.rs = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("bv")).copied() {
        opts.bv = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("ibv")).copied() {
        opts.ibv = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("cjo")).copied() {
        opts.cjo = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("vj")).copied() {
        opts.vj = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("m")).copied() {
        opts.m = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("tt")).copied() {
        opts.tt = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("eg")).copied() {
        opts.eg = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("xti")).copied() {
        opts.xti = v;
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("kf")).copied() {
        opts.kf = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("af")).copied() {
        opts.af = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.params.get("tnom")).copied() {
        opts.tnom = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "is", inst.line)? {
        opts.is = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "n", inst.line)? {
        opts.n = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "rs", inst.line)? {
        opts.rs = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "bv", inst.line)? {
        opts.bv = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "ibv", inst.line)? {
        opts.ibv = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cjo", inst.line)? {
        opts.cjo = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vj", inst.line)? {
        opts.vj = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "m", inst.line)? {
        opts.m = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "tt", inst.line)? {
        opts.tt = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "tnom", inst.line)? {
        opts.tnom = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "eg", inst.line)? {
        opts.eg = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "xti", inst.line)? {
        opts.xti = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "tnom", inst.line)? {
        opts.tnom = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "ikf", inst.line)? {
        opts.ikf = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "isr", inst.line)? {
        opts.isr = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "nr", inst.line)? {
        opts.nr = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "kf", inst.line)? {
        opts.kf = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "af", inst.line)? {
        opts.af = Some(v);
    }
    ctx.store.push_element(&Element::Diode(DiodeBundle::new(
        Arc::from(inst.name.as_str()),
        na,
        nc,
        Some(opts),
        model_name.map(|s| Arc::from(s.as_str())),
    )));
    Ok(())
}

#[rustfmt::skip]
fn lower_subckt_instance(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let subckt_name = get_param(&inst.params, "subckt")
        .ok_or_else(|| FrontendError::ParseError(format!("missing subckt param at line {}", inst.line)))
        .and_then(|e| expr_as_ident(e, inst.line))?;
    let def = ctx.subckt_defs.get(&subckt_name).cloned()
        .ok_or_else(|| FrontendError::ParseError(format!("unknown subckt '{subckt_name}' at line {}", inst.line)))?;
    let sig: Vec<&str> = def.ports.iter().map(|s| s.as_str()).collect();
    let mut bound: HashMap<String, String> = HashMap::new();
    let mut seen_named = false;
    let mut pos = 0usize;
    inst.ports.iter().try_for_each(|p| -> Result<(), FrontendError> {
        if let Some(name) = &p.name {
            seen_named = true;
            if !sig.iter().any(|s| s == name) { return Err(FrontendError::ParseError(format!("unknown subckt port '{name}' at line {}", p.line))); }
            if bound.contains_key(name) { return Err(FrontendError::ParseError(format!("duplicate subckt port '{name}' at line {}", p.line))); }
            bound.insert(name.clone(), p.value.clone());
            return Ok(());
        }
        if seen_named { return Err(FrontendError::ParseError(format!("positional port after named port at line {}", p.line))); }
        if pos >= sig.len() { return Err(FrontendError::ParseError(format!("too many ports at line {}", p.line))); }
        bound.insert(sig[pos].to_string(), p.value.clone());
        pos += 1;
        Ok(())
    })?;
    sig.iter().try_for_each(|req| {
        if bound.contains_key(*req) { Ok(()) } else { Err(FrontendError::ParseError(format!("missing port '{req}' at line {}", inst.line))) }
    })?;
    let mut node_map = HashMap::new();
    node_map.insert("0".to_string(), "0".to_string());
    bound.into_iter().try_for_each(|(k, v)| -> Result<(), FrontendError> { node_map.insert(k, v); Ok(()) })?;
    let mut local_scope = ctx.scope.clone();
    collect_subckt_defaults(&def, &mut local_scope, &inst.line)?;
    apply_subckt_overrides(ctx, &inst, &mut local_scope)?;
    let saved_scope = ctx.scope.clone();
    ctx.scope = local_scope;
    let mut model_map: HashMap<String, String> = HashMap::new();
    let mut subckt_map: HashMap<String, String> = HashMap::new();
    let res = def.body.iter().cloned().try_for_each(|stmt| {
        lower_subckt_stmt(ctx, &inst.name, &node_map, &mut model_map, &mut subckt_map, stmt)
    });
    ctx.scope = saved_scope;
    res
}
fn collect_subckt_defaults(
    def: &SubcktStmt,
    scope: &mut HashMap<String, f64>,
    line: &usize,
) -> Result<(), FrontendError> {
    let base = if def.line == 0 { *line } else { def.line };
    def.body.iter().try_for_each(|s| {
        if let Stmt::Param {
            key,
            value,
            line: pline,
        } = s
        {
            let use_line = if *pline == 0 { base } else { *pline };
            let v = eval_expr(value, scope, use_line)?;
            scope.insert(key.clone(), v);
        }
        Ok(())
    })
}

fn apply_subckt_overrides(
    ctx: &LCtx,
    inst: &InstanceStmt,
    scope: &mut HashMap<String, f64>,
) -> Result<(), FrontendError> {
    inst.params
        .iter()
        .try_for_each(|p| -> Result<(), FrontendError> {
            let Some(key) = p.key.as_ref() else {
                return Ok(());
            };
            if key == "subckt" {
                return Ok(());
            }
            let v = ctx.num(&p.value, inst.line)?;
            scope.insert(key.clone(), v);
            Ok(())
        })
}

fn map_node(name: &str, inst_name: &str, node_map: &HashMap<String, String>) -> String {
    if name == "0" {
        return "0".to_string();
    }
    if let Some(mapped) = node_map.get(name) {
        return mapped.clone();
    }
    format!("{inst_name}__{name}")
}

fn rewrite_inst(
    inst: &InstanceStmt,
    inst_name: &str,
    node_map: &HashMap<String, String>,
) -> InstanceStmt {
    let mut out = inst.clone();
    out.name = format!("{inst_name}__{}", inst.name);
    out.ports = inst
        .ports
        .iter()
        .map(|p| PortArg {
            name: p.name.clone(),
            value: map_node(&p.value, inst_name, node_map),
            line: p.line,
        })
        .collect();
    out
}

fn rewrite_model_ref(inst: &InstanceStmt, model_map: &HashMap<String, String>) -> InstanceStmt {
    let mut out = inst.clone();
    out.params = out
        .params
        .into_iter()
        .map(|mut p| {
            if p.key.as_deref() == Some("model")
                && let Expr::Ident(name) = &p.value
                && let Some(mapped) = model_map.get(name)
            {
                p.value = Expr::Ident(mapped.clone());
            }
            p
        })
        .collect();
    out
}

fn rewrite_subckt_ref(inst: &InstanceStmt, subckt_map: &HashMap<String, String>) -> InstanceStmt {
    let mut out = inst.clone();
    out.params = out
        .params
        .into_iter()
        .map(|mut p| {
            if p.key.as_deref() == Some("subckt")
                && let Expr::Ident(name) = &p.value
                && let Some(mapped) = subckt_map.get(name)
            {
                p.value = Expr::Ident(mapped.clone());
            }
            p
        })
        .collect();
    out
}

fn lower_subckt_stmt(
    ctx: &mut LCtx,
    inst_name: &str,
    node_map: &HashMap<String, String>,
    model_map: &mut HashMap<String, String>,
    subckt_map: &mut HashMap<String, String>,
    stmt: Stmt,
) -> Result<(), FrontendError> {
    match stmt {
        Stmt::Param { .. } => Ok(()),
        Stmt::Model(mut m) => {
            let local = m.name.clone();
            let renamed = format!("{inst_name}__{}", m.name);
            m.name = renamed.clone();
            model_map.insert(local, renamed);
            lower_model(ctx, m)
        }
        Stmt::Instance(inst) => {
            let rewritten = rewrite_inst(
                &rewrite_subckt_ref(&rewrite_model_ref(&inst, model_map), subckt_map),
                inst_name,
                node_map,
            );
            lower_instance(ctx, rewritten)
        }
        Stmt::Subckt(mut sc) => {
            let local = sc.name.clone();
            let renamed = format!("{inst_name}__{}", sc.name);
            sc.name = renamed.clone();
            subckt_map.insert(local, renamed.clone());
            ctx.subckt_defs.insert(renamed, sc);
            Ok(())
        }
        Stmt::Option { .. } | Stmt::Sim(_) | Stmt::Step(_) | Stmt::Ic { .. } => Err(
            FrontendError::ParseError("sim/step/ic/option not allowed inside subckt".into()),
        ),
    }
}

fn lower_coupling(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for K at line {}",
            inst.line
        )));
    }
    if !inst.ports.is_empty() {
        return Err(FrontendError::ParseError(format!(
            "K must not have ports at line {}",
            inst.line
        )));
    }
    let l1 = get_param(&inst.params, "l1")
        .ok_or_else(|| FrontendError::ParseError(format!("missing l1 at line {}", inst.line)))
        .and_then(|e| expr_as_ident(e, inst.line))?;
    let l2 = get_param(&inst.params, "l2")
        .ok_or_else(|| FrontendError::ParseError(format!("missing l2 at line {}", inst.line)))
        .and_then(|e| expr_as_ident(e, inst.line))?;
    let k = param_num(ctx, &inst.params, "k", inst.line)?;
    ctx.store
        .push_element(&Element::CoupledInductors(CoupledInductorsBundle::new(
            Arc::from(inst.name.as_str()),
            Arc::from(l1.as_str()),
            Arc::from(l2.as_str()),
            k,
        )));
    Ok(())
}
fn lower_sim(ctx: &mut LCtx, sim: SimStmt) -> Result<(), FrontendError> {
    match sim.kind.as_str() {
        "op" => {
            ctx.commands.push(SimulationCommand::Op);
            Ok(())
        }
        "tran" => lower_sim_tran(ctx, &sim),
        "dc" => lower_sim_dc(ctx, &sim),
        "ac" => lower_sim_ac(ctx, &sim),
        "noise" => lower_sim_noise(ctx, &sim),
        _ => Err(FrontendError::ParseError(format!(
            "unknown sim kind '{}' at line {}",
            sim.kind, sim.line
        ))),
    }
}

#[rustfmt::skip]
fn lower_sim_tran(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut tstep = None;
    let mut tstop = None;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("tran params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "tstep" => { tstep = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "tstop" => { tstop = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "uic" | "tstart" | "maxstep" => { let _ = ctx.num(&p.value, sim.line).ok(); Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown tran param '{k}' at line {}", sim.line))),
        }
    })?;
    let tstep = tstep.ok_or_else(|| FrontendError::ParseError(format!("missing tstep at line {}", sim.line)))?;
    let tstop = tstop.ok_or_else(|| FrontendError::ParseError(format!("missing tstop at line {}", sim.line)))?;
    ctx.commands.push(SimulationCommand::Tran(tstep, tstop, false));
    Ok(())
}

#[rustfmt::skip]
fn lower_sim_dc(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut src=None; let mut start=None; let mut stop=None; let mut step=None;
    let mut src2=None; let mut start2=None; let mut stop2=None; let mut step2=None;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("dc params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "src" => { src = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "start" => { start = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "stop" => { stop = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "step" => { step = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "src2" => { src2 = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "start2" => { start2 = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "stop2" => { stop2 = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "step2" => { step2 = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown dc param '{k}' at line {}", sim.line))),
        }
    })?;
    let second = match (src2, start2, stop2, step2) {
        (None,None,None,None) => None,
        (Some(s2), Some(a2), Some(b2), Some(c2)) => Some((Arc::from(s2.as_str()), a2, b2, c2)),
        _ => return Err(FrontendError::ParseError(format!("incomplete src2 sweep at line {}", sim.line))),
    };
    let src = Arc::from(src.ok_or_else(|| FrontendError::ParseError("missing dc src".into()))?.as_str());
    ctx.commands.push(SimulationCommand::Dc(src, start.unwrap_or(0.0), stop.unwrap_or(0.0), step.unwrap_or(1.0), second));
    Ok(())
}

#[rustfmt::skip]
fn parse_mode(mode: &str) -> Result<ACMode, FrontendError> {
    match mode {
        "dec" => Ok(ACMode::Dec),
        "lin" => Ok(ACMode::Lin),
        "oct" => Ok(ACMode::Oct),
        _ => Err(FrontendError::ParseError(format!("unknown ac mode '{mode}'"))),
    }
}

#[rustfmt::skip]
fn lower_sim_ac(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut mode="dec".to_string(); let mut points=10.0; let mut fstart=1.0; let mut fstop=1.0;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("ac params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "mode" => { mode = expr_as_ident(&p.value, sim.line)?; Ok(()) }
            "points" => { points = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstart" => { fstart = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstop" => { fstop = ctx.num(&p.value, sim.line)?; Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown ac param '{k}' at line {}", sim.line))),
        }
    })?;
    let sweep = AcSweep { fstart, fend: fstop, steps: points as usize, mode: parse_mode(&mode)? };
    ctx.commands.push(SimulationCommand::Ac(sweep));
    Ok(())
}

#[rustfmt::skip]
fn lower_sim_noise(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut out=None; let mut src=None; let mut mode="dec".to_string(); let mut points=10.0; let mut fstart=1.0; let mut fstop=1.0;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("noise params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "out" => { out = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "ref" => { let _ = expr_as_ident(&p.value, sim.line)?; Ok(()) }
            "src" => { src = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "mode" => { mode = expr_as_ident(&p.value, sim.line)?; Ok(()) }
            "points" => { points = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstart" => { fstart = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstop" => { fstop = ctx.num(&p.value, sim.line)?; Ok(()) }
            "ptspersum" => { let _ = ctx.num(&p.value, sim.line)?; Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown noise param '{k}' at line {}", sim.line))),
        }
    })?;
    let src = Arc::from(src.ok_or_else(|| FrontendError::ParseError("missing noise src".into()))?.as_str());
    let out_name = out.ok_or_else(|| FrontendError::ParseError("missing noise out".into()))?;
    let out_spec = if out_name.starts_with('V') || out_name.starts_with('v') { out_name } else { format!("V({out_name})") };
    let sweep = AcSweep { fstart, fend: fstop, steps: points as usize, mode: parse_mode(&mode)? };
    ctx.commands.push(SimulationCommand::Noise(NoiseSpec::new(Arc::from(out_spec.as_str()), None, src, sweep)));
    Ok(())
}

fn lower_step(ctx: &mut LCtx, step: StepStmt) -> Result<(), FrontendError> {
    let target = step_target_of(&step.target, step.line)?;
    let values = step_values(ctx, &step)?;
    ctx.steps.push(StepSpec::new(target, values));
    Ok(())
}

fn step_target_of(target: &str, line: usize) -> Result<StepTarget, FrontendError> {
    if target == "temp" || target == "option.temp" {
        return Ok(StepTarget::Temp);
    }
    if let Some((name, param)) = target.split_once('.') {
        if param == "dc" {
            return Ok(StepTarget::Source(Arc::from(name)));
        }
        return Err(FrontendError::ParseError(format!(
            "unsupported step target '{target}' at line {line}"
        )));
    }
    Ok(StepTarget::Source(Arc::from(target)))
}

fn step_values(ctx: &LCtx, step: &StepStmt) -> Result<Vec<f64>, FrontendError> {
    let list = step
        .params
        .iter()
        .find(|p| p.key.as_deref() == Some("list"));
    if let Some(p) = list {
        return step_values_from_list(ctx, &p.value, step.line);
    }
    step_values_from_range(ctx, step)
}

fn step_values_from_list(ctx: &LCtx, expr: &Expr, line: usize) -> Result<Vec<f64>, FrontendError> {
    match expr {
        Expr::Array(items) => items.iter().map(|it| ctx.num(it, line)).collect(),
        _ => Err(FrontendError::ParseError(format!(
            "step list must be array at line {line}"
        ))),
    }
}

fn step_values_from_range(ctx: &LCtx, step: &StepStmt) -> Result<Vec<f64>, FrontendError> {
    let start = param_num(ctx, &step.params, "start", step.line)?;
    let stop = param_num(ctx, &step.params, "stop", step.line)?;
    let st = param_num(ctx, &step.params, "step", step.line)?;
    if st == 0.0 {
        return Err(FrontendError::ParseError(
            "step step must not be zero".into(),
        ));
    }
    let mut v = start;
    let mut out = Vec::new();
    let cont = |v: f64, stop: f64, st: f64| {
        if st > 0.0 {
            v <= st.abs().mul_add(1e-9, stop)
        } else {
            v >= st.abs().mul_add(-1e-9, stop)
        }
    };
    while cont(v, stop, st) {
        out.push(v);
        v += st;
    }
    Ok(out)
}
