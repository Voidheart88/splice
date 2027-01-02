use super::ast::{SpTok, Tok};
use crate::frontends::FrontendError;

pub(super) fn lex(src: &str) -> Result<Vec<SpTok>, FrontendError> {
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

pub(super) fn lex_one(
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

pub(super) fn lex_punct(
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

pub(super) fn lex_slash(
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

pub(super) fn lex_string(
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

pub(super) fn lex_escape(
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

pub(super) fn lex_number(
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

pub(super) fn lex_exponent(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, n: &mut String) {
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

pub(super) fn lex_ident(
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
