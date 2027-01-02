use std::collections::HashMap;

use super::ast::*;
use crate::frontends::FrontendError;

pub(super) struct P {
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
pub(super) fn parse_number(raw: &str, line: usize) -> Result<f64, FrontendError> {
    let (mant, suf) = split_num_suffix(raw);
    let base = mant
        .parse::<f64>()
        .map_err(|_| FrontendError::ParseError(format!("invalid number '{raw}' at line {line}")))?;
    let mult = suffix_mult(suf, line)?;
    Ok(base * mult)
}

pub(super) fn split_num_suffix(raw: &str) -> (&str, &str) {
    let idx = find_suffix_start(raw);
    raw.split_at(idx)
}

pub(super) fn find_suffix_start(raw: &str) -> usize {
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

pub(super) fn suffix_mult(suf: &str, line: usize) -> Result<f64, FrontendError> {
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

pub(super) fn eval_expr(
    expr: &Expr,
    scope: &HashMap<String, f64>,
    line: usize,
) -> Result<f64, FrontendError> {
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

pub(super) fn eval_bin(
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

pub(super) fn expr_as_ident(expr: &Expr, line: usize) -> Result<String, FrontendError> {
    match expr {
        Expr::Ident(s) => Ok(s.clone()),
        _ => Err(FrontendError::ParseError(format!(
            "expected identifier at line {line}"
        ))),
    }
}

pub(super) fn expr_as_stringish(expr: &Expr, line: usize) -> Result<String, FrontendError> {
    match expr {
        Expr::Ident(s) | Expr::Str(s) => Ok(s.clone()),
        _ => Err(FrontendError::ParseError(format!(
            "expected string/identifier at line {line}"
        ))),
    }
}
pub(super) fn parse_program(toks: &[SpTok]) -> Result<Vec<Stmt>, FrontendError> {
    let mut p = P::new(toks.to_vec());
    let mut out = Vec::new();
    p.eat_newlines();
    while !matches!(p.peek(), Tok::Eof) {
        out.push(parse_stmt(&mut p)?);
        p.eat_newlines();
    }
    Ok(out)
}

pub(super) fn parse_stmt(p: &mut P) -> Result<Stmt, FrontendError> {
    let line = p.line();
    let name = p.expect_ident("at statement start")?;
    parse_stmt_after_name(p, name, line)
}

pub(super) fn parse_stmt_after_name(
    p: &mut P,
    name: String,
    line: usize,
) -> Result<Stmt, FrontendError> {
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

pub(super) fn parse_option(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let key = p.expect_ident("option name")?;
    p.expect(Tok::Eq, "in option")?;
    let value = parse_expr(p)?;
    Ok(Stmt::Option { key, value, line })
}

#[rustfmt::skip]
pub(super) fn parse_model(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let name = p.expect_ident("model name")?;
    let kind = p.expect_ident("model kind")?;
    let params = parse_param_block(p)?;
    Ok(Stmt::Model(ModelStmt { name, kind, params, line }))
}

pub(super) fn parse_param_stmt(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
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
pub(super) fn parse_subckt(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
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

pub(super) fn parse_sim(p: &mut P, name: String, line: usize) -> Result<Stmt, FrontendError> {
    debug_assert_eq!(name, "sim");
    let kind = p.expect_ident("sim kind")?;
    let params = if matches!(p.peek(), Tok::LBrace) {
        parse_param_block(p)?
    } else {
        Vec::new()
    };
    Ok(Stmt::Sim(SimStmt { kind, params, line }))
}

pub(super) fn parse_step(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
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

pub(super) fn parse_target(p: &mut P, line: usize) -> Result<String, FrontendError> {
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

pub(super) fn parse_ic(p: &mut P, line: usize) -> Result<Stmt, FrontendError> {
    let entries = parse_param_block(p)?;
    Ok(Stmt::Ic { entries, line })
}

pub(super) fn parse_instance(p: &mut P, name: String, line: usize) -> Result<Stmt, FrontendError> {
    let (ports, params) = parse_instance_tail(p, &name, line)?;
    Ok(Stmt::Instance(InstanceStmt {
        name,
        ports,
        params,
        line,
    }))
}

pub(super) fn parse_instance_tail(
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
pub(super) fn parse_port_args(p: &mut P) -> Result<Vec<PortArg>, FrontendError> {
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

pub(super) fn parse_port_arg(p: &mut P) -> Result<PortArg, FrontendError> {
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

pub(super) fn parse_port_value(p: &mut P) -> Result<String, FrontendError> {
    let line = p.line();
    match p.bump().tok {
        Tok::Ident(s) => Ok(s),
        Tok::Num(s) => Ok(s),
        other => Err(FrontendError::ParseError(format!(
            "expected port value at line {line}, got {other:?}"
        ))),
    }
}

pub(super) fn parse_param_block(p: &mut P) -> Result<Vec<ParamArg>, FrontendError> {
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

pub(super) fn eat_separators(p: &mut P) {
    while matches!(p.peek(), Tok::Comma | Tok::Newline) {
        p.bump();
    }
}

pub(super) fn parse_param_entry(p: &mut P) -> Result<ParamArg, FrontendError> {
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
pub(super) fn parse_expr(p: &mut P) -> Result<Expr, FrontendError> {
    parse_add(p)
}

pub(super) fn parse_add(p: &mut P) -> Result<Expr, FrontendError> {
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

pub(super) fn parse_mul(p: &mut P) -> Result<Expr, FrontendError> {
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

pub(super) fn parse_unary(p: &mut P) -> Result<Expr, FrontendError> {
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

pub(super) fn parse_primary(p: &mut P) -> Result<Expr, FrontendError> {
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

pub(super) fn parse_ident_or_call(p: &mut P, s: String) -> Result<Expr, FrontendError> {
    p.bump();
    if !matches!(p.peek(), Tok::LParen) {
        return Ok(Expr::Ident(s));
    }
    p.bump();
    let args = parse_call_args(p)?;
    p.expect(Tok::RParen, "to close call")?;
    Ok(Expr::Call { name: s, args })
}

pub(super) fn parse_call_args(p: &mut P) -> Result<Vec<(Option<String>, Expr)>, FrontendError> {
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

pub(super) fn parse_call_arg(p: &mut P) -> Result<(Option<String>, Expr), FrontendError> {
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

pub(super) fn parse_paren_expr(p: &mut P) -> Result<Expr, FrontendError> {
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

pub(super) fn parse_array_expr(p: &mut P) -> Result<Expr, FrontendError> {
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
pub(super) enum Dom {
    E,
    T,
}
