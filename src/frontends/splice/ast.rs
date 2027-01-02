#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tok {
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
pub(super) struct SpTok {
    pub(super) tok: Tok,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) enum Expr {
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
pub(super) struct PortArg {
    pub(super) name: Option<String>,
    pub(super) value: String,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) struct ParamArg {
    pub(super) key: Option<String>,
    pub(super) value: Expr,
}

#[derive(Debug, Clone)]
pub(super) struct InstanceStmt {
    pub(super) name: String,
    pub(super) ports: Vec<PortArg>,
    pub(super) params: Vec<ParamArg>,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) struct SimStmt {
    pub(super) kind: String,
    pub(super) params: Vec<ParamArg>,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) struct StepStmt {
    pub(super) target: String,
    pub(super) params: Vec<ParamArg>,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) struct ModelStmt {
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) params: Vec<ParamArg>,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) struct SubcktStmt {
    pub(super) name: String,
    pub(super) ports: Vec<String>,
    pub(super) body: Vec<Stmt>,
    pub(super) line: usize,
}

#[derive(Debug, Clone)]
pub(super) enum Stmt {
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
