mod lexer;
use crate::{Op, Result, Span, Ty};
use lexer::{Kind, Token};

pub(crate) struct Function {
    pub(crate) name: String,
    pub(crate) at: Span,
    pub(crate) args: Vec<(String, Span, Ty)>,
    pub(crate) ret: Ty,
    pub(crate) body: Vec<Stmt>,
}
pub(crate) struct Stmt {
    pub(crate) at: Span,
    pub(crate) kind: Statement,
}
pub(crate) enum Statement {
    Let(String, Expr),
    Assign(String, bool, Expr),
    Eval(Expr),
    Return(Option<Expr>),
}
pub(crate) struct Expr {
    pub(crate) at: Span,
    pub(crate) kind: Value,
}
pub(crate) enum Value {
    Int(i64),
    Text(String),
    Read(String, bool),
    Address(String, bool),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}
struct Parser {
    tokens: Vec<Token>,
    idx: usize,
}

pub(crate) fn parse(s: &str) -> Result<Vec<Function>> {
    let mut p = Parser {
        tokens: lexer::lex(s)?,
        idx: 0,
    };
    p.expect("package")?;
    p.expect("main")?;
    p.expect(";")?;
    let mut fs = vec![];
    while p.peek().kind != Kind::End {
        fs.push(p.function()?);
        if p.peek().kind != Kind::End {
            p.expect(";")?;
        }
    }
    Ok(fs)
}
impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.idx]
    }
    fn take(&mut self) -> Token {
        let token = self.peek().clone();
        if token.kind != Kind::End {
            self.idx += 1;
        }
        token
    }
    fn is(&self, s: &str) -> bool {
        match &self.peek().kind {
            Kind::Id(v) => v == s,
            Kind::Sym(v) => *v == s,
            _ => false,
        }
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.is(s) {
            self.idx += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.peek().at.error("E002", format!("expected '{s}'")))
        }
    }
    fn name(&mut self) -> Result<String> {
        let t = self.take();
        if let Kind::Id(n) = t.kind {
            if !matches!(
                n.as_str(),
                "func"
                    | "return"
                    | "mut"
                    | "package"
                    | "int"
                    | "var"
                    | "type"
                    | "unsafe"
                    | "defer"
                    | "go"
                    | "if"
                    | "for"
                    | "else"
                    | "import"
                    | "_"
                    | "const"
                    | "struct"
                    | "interface"
                    | "map"
                    | "chan"
                    | "break"
                    | "switch"
                    | "range"
                    | "continue"
                    | "select"
                    | "case"
                    | "default"
                    | "fallthrough"
                    | "goto"
            ) {
                return Ok(n);
            }
        }
        Err(t.at.error("E002", "expected identifier"))
    }
    fn function(&mut self) -> Result<Function> {
        self.expect("func")?;
        let at = self.peek().at;
        let name = self.name()?;
        self.expect("(")?;
        let mut args = Vec::new();
        if !self.eat(")") {
            loop {
                let mut names = vec![(self.peek().at, self.name()?)];
                while self.eat(",") {
                    names.push((self.peek().at, self.name()?));
                }
                let ty = if self.eat("&") {
                    if self.eat("mut") {
                        Ty::Unique
                    } else {
                        Ty::Shared
                    }
                } else {
                    Ty::Int
                };
                self.expect("int")?;
                for (at, n) in names {
                    args.push((n, at, ty))
                }
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let ret = if self.eat("int") { Ty::Int } else { Ty::Unit };
        self.expect("{")?;
        let mut body = vec![];
        while !self.eat("}") {
            let here = self.peek().at;
            let kind = self.statement()?;
            body.push(Stmt { kind, at: here });
            if !self.is("}") {
                self.expect(";")?;
            }
        }
        Ok(Function {
            name,
            at,
            args,
            ret,
            body,
        })
    }
    fn statement(&mut self) -> Result<Statement> {
        if self.eat("return") {
            return Ok(Statement::Return(if self.is(";") || self.is("}") {
                None
            } else {
                Some(self.expr(0, 0)?)
            }));
        }
        let left = self.expr(0, 0)?;
        if self.is(":=") || self.is("=") || self.is("++") || self.is("--") {
            let op = self.take();
            let Value::Read(name,indirect)=left.kind else{return Err(left.at.error("E002","expected assignment target"))};
            return match op.kind {
                Kind::Sym(":=") if !indirect => Ok(Statement::Let(name, self.expr(0, 0)?)),
                Kind::Sym("=") => Ok(Statement::Assign(name, indirect, self.expr(0, 0)?)),
                Kind::Sym("++" | "--") => {
                    let kind = if op.kind == Kind::Sym("++") {
                        Op::Add
                    } else {
                        Op::Sub
                    };
                    let a = Expr {
                        at: left.at,
                        kind: Value::Read(name.clone(), indirect),
                    };
                    let one = Expr {
                        at: op.at,
                        kind: Value::Int(1),
                    };
                    Ok(Statement::Assign(
                        name,
                        indirect,
                        Expr {
                            at: op.at,
                            kind: Value::Binary(kind, Box::new(a), Box::new(one)),
                        },
                    ))
                }
                _ => Err(op.at.error("E002", "invalid declaration")),
            };
        }
        Ok(Statement::Eval(left))
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<Expr> {
        let at = self.peek().at;
        if depth > 60 {
            return Err(at.error("E002", "expression nesting limit reached"));
        }
        let kind = if self.eat("(") {
            let x = self.expr(0, depth + 1)?;
            self.expect(")")?;
            x.kind
        } else if self.eat("&") {
            let write = self.eat("mut");
            Value::Address(self.name()?, write)
        } else if self.eat("*") {
            Value::Read(self.name()?, true)
        } else if self.eat("-") {
            let r = self.expr(3, depth + 1)?;
            Value::Binary(
                Op::Sub,
                Box::new(Expr {
                    kind: Value::Int(0),
                    at,
                }),
                Box::new(r),
            )
        } else {
            match self.peek().kind {
                Kind::Int(n) => {
                    self.take();
                    Value::Int(n)
                }
                Kind::Str(_) => {
                    let Kind::Str(t)=self.take().kind else{unreachable!()};
                    Value::Text(t)
                }
                Kind::Id(_) => {
                    let n = self.name()?;
                    if self.eat("(") {
                        let mut args = vec![];
                        if !self.eat(")") {
                            loop {
                                args.push(self.expr(0, depth + 1)?);
                                if self.eat(")") {
                                    break;
                                }
                                self.expect(",")?;
                            }
                        }
                        Value::Call(n, args)
                    } else {
                        Value::Read(n, false)
                    }
                }
                _ => return Err(at.error("E002", "expected expression")),
            }
        };
        let mut left = Expr { at, kind };
        loop {
            let (op, prec) = match self.peek().kind {
                Kind::Sym("+") => (Op::Add, 1),
                Kind::Sym("-") => (Op::Sub, 1),
                Kind::Sym("*") => (Op::Mul, 2),
                _ => break,
            };
            if prec < min {
                break;
            }
            self.take();
            let rhs = self.expr(prec + 1, depth + 1)?;
            left = Expr {
                at,
                kind: Value::Binary(op, Box::new(left), Box::new(rhs)),
            };
        }
        Ok(left)
    }
}
