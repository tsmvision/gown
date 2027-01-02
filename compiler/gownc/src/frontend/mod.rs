// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// The binary precedence table adapts src/go/token/token.go from Go 1.27.5.
// See ../llvm/scheduler/LICENSE and ../llvm/scheduler/PATENTS.
mod doc;
pub(crate) mod embed;
pub(crate) use doc::public_api;
mod format;
pub use format::format_files;
mod instances;
mod lexer;
mod unicode;
use crate::{Callback, Direction, Element, Float, Integer, Linkage, Mode, Op, Result, Span};
use lexer::{Kind, Token};

pub(crate) struct Module {
    pub(crate) embeds: Vec<embed::Binding>,
    pub(crate) package: String,
    pub(crate) package_at: Span,
    pub(crate) imports: Vec<Import>,
    pub(crate) constants: Vec<Const>,
    pub(crate) records: Vec<Record>,
    pub(crate) interfaces: Vec<Interface>,
    pub(crate) functions: Vec<Function>,
}
pub(crate) struct Import {
    pub(crate) path: String,
    pub(crate) alias: Option<String>,
    pub(crate) at: Span,
}
pub(crate) struct Const {
    pub(crate) at: Span,
    pub(crate) name: String,
    pub(crate) init: std::rc::Rc<Expr>,
    pub(crate) index: usize,
    pub(crate) repeated: bool,
}
pub(crate) struct Record {
    pub(crate) repr_c: bool,
    pub(crate) cleanup: Option<(String, Span)>,
    pub(crate) at: Span,
    pub(crate) name: String,
    pub(crate) fields: Vec<Field>,
}
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum FieldKind {
    Integer(Integer),
    Buffer(Element),
    String,
    Nested(String),
    Collection(crate::OwnedItem),
    // Resolve the element after imports and earlier record declarations.
    RecordSlice(String),
    File(String), // Source qualifier, resolved in the importing file.
}
pub(crate) struct Field {
    pub(crate) name: String,
    pub(crate) at: Span,
    pub(crate) kind: FieldKind,
    pub(crate) embedded: bool,
    pub(crate) key: String,
}
// Scalar callbacks keep input positions through generic specialization.
// A text mapper always borrows one string and returns a fresh owner.
#[derive(Clone)]
pub(crate) enum CallbackType {
    Scalar {
        inputs: Vec<(String, Span)>,
        result: Option<String>,
    },
    TextMapper,
    ByteMapper,
}

#[derive(Clone)]
pub(crate) enum Type {
    Callback(CallbackType),
    Named(String),
    Map(Box<Type>, Box<Type>),
    Channel(Direction, Box<Type>),
    Signal,
    Array(Box<Expr>, Integer),
    Owners(Option<Box<Expr>>, Box<Type>),
    Buffer(Element),
}
#[derive(Clone)]
pub(crate) struct Param {
    pub(crate) variadic: bool,
    pub(crate) name: String,
    pub(crate) at: Span,
    pub(crate) mode: Mode,
    pub(crate) ty: Type,
}
#[derive(Clone)]
pub(crate) struct TypeParameter {
    pub(crate) name: String,
    pub(crate) terms: Vec<(String, Span)>,
}

#[derive(Clone)]
pub(crate) struct Function {
    pub(crate) linkage: Linkage,
    pub(crate) generic: Option<TypeParameter>,
    pub(crate) name: String,
    pub(crate) at: Span,
    pub(crate) receiver: Option<Param>,
    pub(crate) args: Vec<Param>,
    pub(crate) ret: Vec<Type>,
    pub(crate) result_names: Vec<(Span, String)>,
    pub(crate) borrowed: bool,
    pub(crate) body: Vec<Stmt>,
}
#[derive(Clone)]
pub(crate) struct Stmt {
    pub(crate) at: Span,
    pub(crate) kind: Statement,
}
#[derive(Clone)]
pub(crate) struct Case {
    pub(crate) at: Span,
    // An empty expression list is reserved for the default clause.
    pub(crate) matches: Vec<Expr>,
    pub(crate) body: Vec<Stmt>,
}

#[derive(Clone)]
pub(crate) struct SelectCase {
    pub(crate) at: Span,
    pub(crate) comm: Option<Stmt>,
    pub(crate) body: Vec<Stmt>,
}

#[derive(Clone)]
pub(crate) enum Statement {
    Unsafe(Vec<Stmt>),
    Let(String, Expr),
    Var(String, Type, Option<Expr>),
    Assign(Path, Expr),
    Multi(Vec<Path>, Vec<Expr>),
    Unpack(Vec<String>, Expr),
    Update(Path, Op, Expr),
    Eval(Expr),
    Return(Vec<Expr>),
    If(Option<Box<Stmt>>, Expr, Vec<Stmt>, Vec<Stmt>),
    Switch(Option<Box<Stmt>>, Option<Expr>, Vec<Case>),
    Select(Vec<SelectCase>),
    For(
        Option<Box<Stmt>>,
        Option<Expr>,
        Option<Box<Stmt>>,
        Vec<Stmt>,
    ),
    Range(Vec<(Span, String)>, Expr, Vec<Stmt>),
    Defer(Expr, bool),
    Go(Expr),
    Send(Expr, Span, Expr),
    Break,
    Continue,
}
#[derive(Clone)]
pub(crate) struct Path {
    pub(crate) name: String,
    pub(crate) part: Part,
}
#[derive(Clone)]
pub(crate) enum Part {
    Whole,
    Raw { write: bool, offset: u64 },
    Deref,
    Field(String),
    Index(Box<Expr>),
}
#[derive(Clone)]
pub(crate) struct Expr {
    pub(crate) at: Span,
    pub(crate) kind: Value,
}
#[derive(Clone)]
pub(crate) enum Receiver {
    Name(String),
    // A package member followed by a method name, as in pkg.Order.Read(x).
    Member(Box<(String, String)>),
    Result(Box<Expr>),
}
#[derive(Clone, Copy)]
pub(crate) enum Logic {
    And,
    Or,
}

#[derive(Clone, Copy)]
pub(crate) enum LayoutQuery {
    Size,
    Alignment,
    Offset,
}

#[derive(Clone)]
pub(crate) enum Value {
    Layout(LayoutQuery, Path),
    Nil,
    Int(i64),
    Large(u64),
    Real(String),
    Negative(Box<Expr>),
    FloatCast(Float, Box<Expr>),
    Bool(bool),
    Text(String),
    Read(Path),
    Address(Path, bool),
    View(String, Option<Box<Expr>>, Option<Box<Expr>>, Mode),
    Binary(Op, Box<Expr>, Box<Expr>),
    Logical(Logic, Vec<Expr>),
    Not(Box<Expr>),
    Complement(Box<Expr>),
    Convert(Integer, Box<Expr>),
    Call(Option<Receiver>, String, Vec<Expr>),
    Spread(Box<Expr>),
    Function(String),
    // An explicitly instantiated function in callback argument position.
    Instance(Box<Path>, String, Span),
    Record(String, Vec<(String, Span, Expr)>),
    Array(Box<Expr>, Integer, Vec<Expr>),
    Buffer(Element, Vec<Expr>),
    Make(Element, Vec<Expr>),
    NewOwners(Type, Vec<Expr>),
    Owners(Type, Vec<Expr>),
    MakeMap(Type),
    MakeChannel(Type, Option<Box<Expr>>),
    Signal,
    Receive(Box<Expr>),
}
pub(crate) struct Interface {
    pub(crate) at: Span,
    pub(crate) name: String,
    pub(crate) methods: Vec<Method>,
}

pub(crate) struct Method {
    pub(crate) at: Span,
    pub(crate) name: String,
    pub(crate) mode: Mode,
    pub(crate) signature: Signature,
}

pub(crate) struct Signature {
    pub(crate) args: Vec<Param>,
    pub(crate) borrowed: bool,
    pub(crate) ret: Vec<Type>,
    pub(crate) result_names: Vec<(Span, String)>,
}

struct Parser {
    os_package: Option<String>,
    tokens: Vec<Token>,
    idx: usize,
    in_header: bool,
    in_dimension: bool,
    in_unsafe: bool,
    literals: Vec<Function>,
    literal_depth: Option<usize>,
    type_parameter: Option<String>,
    instance: Option<(String, &'static str)>,
}

pub(crate) fn parse(s: &str, library: bool) -> Result<Module> {
    parse_files(&[s], library)
}

// Adapt Go 1.27.5 src/go/ast/filter.go MergePackageFiles. Parse files
// independently in the order supplied by the loader. Share generic domains
// across method files and retain every declaration for duplicate checking.
pub(crate) fn parse_files(files: &[&str], library: bool) -> Result<Module> {
    let mut parsers = Vec::new();
    let mut result: Option<Module> = None;
    let mut domains = std::collections::HashMap::new();
    let mut seen = std::collections::HashMap::new();
    let mut offset = 0;
    let mut directives = std::collections::BTreeMap::new();
    for s in files {
        embed::directives(s, offset, &mut directives)?;
        let mut tokens = lexer::lex(s).map_err(|mut d| {
            d.span.line += offset;
            for (at, _) in &mut d.related {
                at.line += offset;
            }
            d
        })?;
        for t in &mut tokens {
            t.at.line += offset;
        }
        offset += crate::source_lines(s);
        let mut p = Parser {
            os_package: None,
            tokens,
            idx: 0,
            in_header: false,
            in_dimension: false,
            in_unsafe: false,
            literals: Vec::new(),
            literal_depth: None,
            type_parameter: None,
            instance: None,
        };
        p.expect("package")?;
        let package_at = p.peek().at;
        let package = if library {
            p.name()?
        } else {
            p.expect("main")?;
            "main".into()
        };
        p.expect(";")?;
        let mut imports = vec![];
        while p.eat("import") {
            if p.eat("(") {
                while !p.eat(")") {
                    imports.push(p.import()?);
                    if !p.is(")") {
                        p.expect(";")?;
                    }
                }
            } else {
                imports.push(p.import()?);
            }
            p.expect(";")?;
        }

        if let Some(first) = &result {
            if first.package != package {
                return Err(package_at
                    .error(
                        "E101",
                        format!("package '{package}' does not match '{}'", first.package),
                    )
                    .note(first.package_at, "first package declaration"));
            }
        } else {
            let module = Module {
                embeds: vec![],
                package,
                package_at,
                imports: Vec::new(),
                constants: vec![],
                records: vec![],
                interfaces: vec![],
                functions: vec![],
            };

            result = Some(module);
        }
        let module = result.as_mut().unwrap();
        let mut here = std::collections::HashSet::new();
        let embed = imports
            .iter()
            .find(|i| i.path == "embed")
            .map(|i| i.alias.clone().unwrap_or_else(|| "embed".into()));
        for imp in imports {
            let local = imp
                .alias
                .as_deref()
                .unwrap_or_else(|| imp.path.rsplit('/').next().unwrap());
            if here.insert(imp.path.clone()) {
                let pair = (imp.path.clone(), local.to_owned());
                if seen.insert(pair, imp.at).is_some() {
                    continue;
                }
            }
            module.imports.push(imp);
        }
        for (name, choices) in p.domains()? {
            if domains.insert(name.clone(), choices).is_some() {
                return Err(package_at.error("E101", format!("duplicate generic type '{name}'")));
            }
        }
        parsers.push((p, embed));
    }
    let mut module =
        result.ok_or_else(|| Span { line: 1, column: 1 }.error("E101", "empty package"))?;
    let mut literals = Vec::new();
    // A qualified File is a resource only when its import resolves to os.
    // Other packages can export ordinary records with the same name.
    let os_package = module
        .imports
        .iter()
        .find(|i| i.path == "os")
        .map(|i| i.alias.clone().unwrap_or_else(|| "os".into()));
    for (mut p, embed) in parsers {
        p.os_package = os_package.clone();
        p.literals = literals;
        while p.peek().kind != Kind::End {
            if let Some(spec) = directives.remove(&p.peek().at.line) {
                module
                    .embeds
                    .push(embed::declaration(&mut p, embed.as_deref(), spec)?);
            } else if p.eat("const") {
                p.constants(&mut module.constants)?;
            } else if p.is("type")
                && matches!(p.tokens.get(p.idx+2).map(|t|&t.kind),Some(Kind::Id(n)) if n=="interface")
            {
                module.interfaces.push(p.interface()?);
            } else if p.is("type") || p.is("@") {
                p.records(&mut module.records, &domains)?;
            } else if p.eat("extern") {
                p.abi()?;
                p.expect("{")?;
                while !p.eat("}") {
                    module.functions.push(p.function(Linkage::Import)?);
                    if !p.is("}") {
                        p.expect(";")?;
                    }
                }
            } else {
                let linkage = if p.eat("export") {
                    p.abi()?;
                    Linkage::Export
                } else {
                    Linkage::Internal
                };
                if linkage != Linkage::Internal || !p.methods(&mut module.functions, &domains)? {
                    module.functions.push(p.function(linkage)?);
                }
            }
            p.expect(";")?;
        }

        literals = p.literals;
    }
    if let Some((_, (at, _))) = directives.into_iter().next() {
        return Err(at.error("E002", "//go:embed requires a package-level variable"));
    }
    module.functions.extend(literals);
    for (i, fun) in module.functions.iter_mut().enumerate() {
        if fun.name == "init" && fun.receiver.is_none() {
            if !fun.args.is_empty()
                || !fun.ret.is_empty()
                || fun.linkage != Linkage::Internal
                || fun.generic.is_some()
            {
                return Err(fun
                    .at
                    .error("E101", "expected func init() with no parameters or results"));
            }
            fun.name = format!("init.{i}");
        }
    }
    Ok(module)
}
// Go's token.Precedence orders arithmetic above comparisons. Compound
// assignments use exactly the additive and multiplicative operators.
fn arithmetic(token: &str) -> Option<(Op, u8)> {
    Some(match token {
        "|" => (Op::BitOr, 2),
        "^" => (Op::BitXor, 2),
        "&" => (Op::BitAnd, 3),
        "&^" => (Op::BitClear, 3),
        "<<" => (Op::Shl, 3),
        ">>" => (Op::Shr, 3),
        "+" => (Op::Add, 2),
        "-" => (Op::Sub, 2),
        "*" => (Op::Mul, 3),
        "/" => (Op::Div, 3),
        "%" => (Op::Rem, 3),
        _ => return None,
    })
}

fn compound(token: &str) -> Option<Op> {
    arithmetic(token.strip_suffix('=')?).map(|(op, _)| op)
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
            if s == "{" && self.is(";") && self.peek().end == 0 {
                return Err(self
                    .peek()
                    .at
                    .error("E002", "unexpected newline before '{'")
                    .note(
                        self.tokens[self.idx - 1].at,
                        "a semicolon is inserted after this token",
                    )
                    .help("put the opening brace on the same line as the preceding token"));
            }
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
                    | "int64"
                    | "int8"
                    | "int16"
                    | "int32"
                    | "uint8"
                    | "uint16"
                    | "uint32"
                    | "uint64"
                    | "float32"
                    | "float64"
                    | "string"
                    | "error"
                    | "nil"
                    | "bool"
                    | "byte"
                    | "true"
                    | "false"
                    | "var"
                    | "type"
                    | "extern"
                    | "export"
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

    fn interface(&mut self) -> Result<Interface> {
        self.expect("type")?;
        let at = self.peek().at;
        let name = self.name()?;
        self.expect("interface")?;
        self.expect("{")?;
        let mut methods = Vec::new();
        let mut seen = std::collections::HashMap::new();
        while !self.eat("}") {
            let mode = if self.eat("mut") {
                Mode::Unique
            } else {
                Mode::Shared
            };
            let pos = self.peek().at;
            let method = self.name()?;
            if self.is("[") {
                return Err(self.peek().at.error("E102", "an interface method cannot declare type parameters")
                    .note(pos, "interface method declared here")
                    .help("declare the generic method on a concrete record and use a fixed signature here"));
            }
            if let Some(first) = seen.insert(method.clone(), pos) {
                return Err(pos
                    .error("E101", format!("duplicate interface method '{method}'"))
                    .note(first, "first declaration"));
            }
            let signature = self.signature(Linkage::Internal, None, true, false)?;
            methods.push(Method {
                at: pos,
                name: method,
                mode,
                signature,
            });
            if !self.is("}") {
                self.expect(";")?;
            }
        }
        if methods.is_empty() {
            return Err(at.error("E102", "an interface needs at least one method"));
        }
        methods.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Interface { at, name, methods })
    }

    fn record(&mut self) -> Result<Record> {
        let mut repr_c = false;
        let mut cleanup = None;
        if self.eat("@") {
            if self.eat("drop") {
                self.expect("(")?;
                let at = self.peek().at;
                cleanup = Some((self.name()?, at));
            } else {
                self.expect("repr")?;
                self.expect("(")?;
                if !self.eat("C") {
                    return Err(self.peek().at.error("E301", "only @repr(C) is supported"));
                }
                if self.is(",") {
                    return Err(self
                        .peek()
                        .at
                        .error("E301", "custom C alignment and packing are unsupported")
                        .help("use @repr(C) with natural field alignment"));
                }
                repr_c = true;
            }
            self.expect(")")?;
            // A newline after the annotation inserts a semicolon.
            self.eat(";");
            if self.is("@") {
                return Err(self
                    .peek()
                    .at
                    .error("E002", "a struct accepts only one annotation")
                    .help("choose either @drop(Method) or @repr(C)"));
            }
        }
        self.expect("type")?;
        let at = self.peek().at;
        let mut name = self.name()?;
        self.record_suffix(&mut name)?;
        self.expect("struct")?;
        self.expect("{")?;
        let mut fields = vec![];
        while !self.eat("}") {
            let mut names = vec![];
            loop {
                let pos = self.peek().at;
                names.push((self.name()?, pos));
                if !self.eat(",") {
                    break;
                }
            }
            if self.is("&") {
                return Err(self
                    .peek()
                    .at
                    .error("E205", "a struct cannot retain a borrowed field")
                    .note(at, "this struct could outlive the borrowed value")
                    .help("store an owned value and borrow the field when needed"));
            }
            // An unqualified type without a field name embeds that record.
            let embedded = names.len() == 1
                && (self.is(";") || self.is("}") || matches!(self.peek().kind, Kind::Tag(_)));
            let kind = if embedded {
                FieldKind::Nested(names[0].0.clone())
            } else if let Some(arg) = self.parameter() {
                match arg {
                    Type::Named(name) if name == "string" => FieldKind::String,
                    Type::Named(name) => FieldKind::Integer(Integer::named(&name).unwrap()),
                    Type::Buffer(k) => FieldKind::Buffer(k),
                    _ => unreachable!(),
                }
            } else if self.is("[") {
                match self.array_type(0)? {
                    Type::Buffer(k) => FieldKind::Buffer(k),
                    Type::Owners(None, item) => match *item {
                        Type::Buffer(k) => FieldKind::Collection(crate::OwnedItem::Buffer(k)),
                        Type::Named(n) if n == "string" => {
                            FieldKind::Collection(crate::OwnedItem::Text)
                        }
                        Type::Owners(None, inner) if matches!(*inner, Type::Named(ref n) if n == "string") => {
                            FieldKind::Collection(crate::OwnedItem::StringSlice)
                        }
                        Type::Owners(None, inner)
                            if matches!(*inner, Type::Buffer(Element::Byte)) =>
                        {
                            FieldKind::Collection(crate::OwnedItem::ByteSlices)
                        }
                        Type::Named(n) => FieldKind::RecordSlice(n),
                        _ => {
                            return Err(at.error(
                                "E102",
                                "expected a slice of buffers, strings or owning records",
                            ))
                        }
                    },
                    _ => return Err(at.error("E102", "expected an owned buffer field")),
                }
            } else if self.eat("string") {
                FieldKind::String
            } else if matches!(self.peek().kind, Kind::Id(_))
                && self.tokens[self.idx + 1].kind == Kind::Sym(".")
            {
                let package = self.name()?;
                self.expect(".")?;
                let member = self.name()?;
                if member == "File" && self.os_package.as_deref() == Some(package.as_str()) {
                    FieldKind::File(package)
                } else {
                    FieldKind::Nested(format!("{package}.{member}"))
                }
            } else if self.integer().is_none() && matches!(self.peek().kind, Kind::Id(_)) {
                FieldKind::Nested(self.name()?)
            } else {
                FieldKind::Integer(self.integer_type()?)
            };
            let tag = if let Kind::Tag(tag) = &self.peek().kind {
                if matches!(kind, FieldKind::File(_)) {
                    return Err(self
                        .peek()
                        .at
                        .error("E102", "a file handle cannot have a JSON tag"));
                }
                let key = tag
                    .strip_prefix("json:\"")
                    .and_then(|t| t.strip_suffix('"'))
                    .filter(|k| {
                        // go1.0.1 src/pkg/encoding/json/encode.go, isValidTag.
                        !k.is_empty()
                            && k.chars().all(|c| {
                                "!#$%&()*+-./:<=>?@[]^_{|}~".contains(c)
                                    || unicode::letter_or_digit(c)
                            })
                    })
                    .ok_or_else(|| {
                        self.peek()
                            .at
                            .error("E002", "expected a JSON field tag such as `json:\"id\"`")
                    })?;
                if names.len() != 1 {
                    return Err(self
                        .peek()
                        .at
                        .error("E002", "a JSON tag requires one field"));
                }
                let key = key.to_owned();
                self.take();
                Some(key)
            } else {
                None
            };
            for (name, at) in names {
                let key = tag.clone().unwrap_or_else(|| name.clone());
                fields.push(Field {
                    name,
                    at,
                    kind: kind.clone(),
                    embedded,
                    key,
                });
            }

            if !self.is("}") {
                self.expect(";")?;
            }
        }
        Ok(Record {
            repr_c,
            cleanup,
            at,
            name,
            fields,
        })
    }
    fn constants(&mut self, out: &mut Vec<Const>) -> Result<()> {
        let grouped = self.eat("(");
        let start = out.len();
        while !grouped || !self.eat(")") {
            let at = self.peek().at;
            let name = if grouped && self.eat("_") {
                "_".to_owned()
            } else {
                self.name()?
            };
            let index = out.len() - start;
            let repeated = grouped && (self.is(";") || self.is(")"));
            let init = if repeated {
                if index == 0 {
                    return Err(at
                        .error("E002", "the first constant in a group needs an initializer")
                        .help("supply a value such as '= iota'"));
                }
                out.last().unwrap().init.clone()
            } else {
                self.expect("=")?;
                std::rc::Rc::new(self.expr(0)?)
            };
            out.push(Const {
                at,
                name,
                init,
                index,
                repeated,
            });
            if !grouped {
                break;
            }
            if !self.is(")") {
                self.expect(";")?;
            }
        }
        Ok(())
    }

    fn signed_type(&mut self) -> Result<()> {
        if !self.eat("int64") {
            self.expect("int")?;
        }
        Ok(())
    }
    fn array_type(&mut self, depth: usize) -> Result<Type> {
        self.expect("[")?;
        if self.eat("]") {
            if self.eat("byte") || self.eat("uint8") {
                return Ok(Type::Buffer(Element::Byte));
            }
            if self.bound_type() == Some("int") {
                self.take();
                return Ok(Type::Buffer(Element::Int));
            }
            if self.is("int") || self.is("int64") {
                self.signed_type()?;
                return Ok(Type::Buffer(Element::Int));
            }
            return self.owner_type(None);
        }
        // An array length cannot itself contain another array type. Keep
        // type parsing through make and function literals from restarting
        // the expression depth counter on a malformed nested length.
        if self.in_dimension {
            return Err(self
                .peek()
                .at
                .error("E102", "expected a scalar array length"));
        }
        self.in_dimension = true;
        let len = self.expr(depth + 1)?;
        self.in_dimension = false;
        self.expect("]")?;
        if self.integer().is_none() {
            return self.owner_type(Some(Box::new(len)));
        }
        Ok(Type::Array(Box::new(len), self.integer_type()?))
    }
    fn owner_type(&mut self, size: Option<Box<Expr>>) -> Result<Type> {
        // Parse one owner element without recursing into unbounded [] prefixes.
        let item = if let Some(t) = self.parameter() {
            t
        } else if self.eat("[") {
            self.expect("]")?;
            if self.eat("byte") || self.eat("uint8") {
                Type::Buffer(Element::Byte)
            } else if self.eat("string") {
                Type::Owners(None, Box::new(Type::Named("string".into())))
            } else if self.eat("[") {
                self.expect("]")?;
                if !self.eat("uint8") {
                    self.expect("byte")?;
                }
                Type::Owners(None, Box::new(Type::Buffer(Element::Byte)))
            } else {
                self.signed_type()?;
                Type::Buffer(Element::Int)
            }
        } else if self.eat("string") {
            Type::Named("string".to_owned())
        } else {
            let mut name = self.name()?;
            if self.eat(".") {
                name.push('.');
                name.push_str(&self.name()?);
            }
            self.specialize_name(&mut name)?;
            Type::Named(name)
        };
        Ok(Type::Owners(size, Box::new(item)))
    }
    fn integer(&self) -> Option<Integer> {
        match &self.peek().kind {
            Kind::Id(n) => Integer::named(n),
            _ => None,
        }
    }
    fn integer_type(&mut self) -> Result<Integer> {
        let kind = self
            .integer()
            .ok_or_else(|| self.peek().at.error("E002", "expected an integer type"))?;
        self.take();
        Ok(kind)
    }
    fn type_name(&mut self) -> Result<Type> {
        if let Some(t) = self.parameter() {
            return Ok(t);
        }
        if self.eat("struct") {
            self.expect("{")?;
            self.expect("}")?;
            return Ok(Type::Signal);
        }
        if self.is("chan") || self.is("<-") {
            let direction = if self.eat("<-") {
                self.expect("chan")?;
                Direction::Receive
            } else {
                self.expect("chan")?;
                if self.eat("<-") {
                    Direction::Send
                } else {
                    Direction::Both
                }
            };
            if self.is("chan") || self.is("<-") || self.is("&") {
                return Err(self
                    .peek()
                    .at
                    .error("E102", "channels and references cannot be channel elements"));
            }
            return Ok(Type::Channel(direction, Box::new(self.type_name()?)));
        }
        if self.eat("map") {
            self.expect("[")?;
            if self.is("map") || self.is("[") || self.is("chan") || self.is("<-") {
                return Err(self
                    .peek()
                    .at
                    .error("E102", "map keys must be strings or scalars"));
            }
            let key = self.type_name()?;
            self.expect("]")?;
            if self.is("map") || self.is("chan") || self.is("<-") {
                return Err(self.peek().at.error(
                    "E102",
                    "nested maps and channel values cannot be stored in maps",
                ));
            }
            let item = self.type_name()?;
            return Ok(Type::Map(Box::new(key), Box::new(item)));
        }
        if self.is("[") {
            return self.array_type(0);
        }
        if matches!(&self.peek().kind, Kind::Id(n) if Float::named(n).is_some()) {
            let Kind::Id(n)=self.take().kind else {unreachable!()};
            return Ok(Type::Named(n));
        }
        if let Some(kind) = self.integer() {
            self.take();
            return Ok(Type::Named(kind.name().into()));
        }
        if self.eat("string") {
            return Ok(Type::Named("string".into()));
        }
        if self.eat("error") {
            return Ok(Type::Named("error".into()));
        }
        if self.eat("bool") {
            return Ok(Type::Named("bool".into()));
        }
        let mut name = self.name()?;
        if self.eat(".") {
            name.push('.');
            name.push_str(&self.name()?);
        }
        self.specialize_name(&mut name)?;
        Ok(Type::Named(name))
    }
    fn mode(&mut self) -> Mode {
        if !self.eat("&") {
            Mode::Value
        } else if self.eat("mut") {
            Mode::Unique
        } else {
            Mode::Shared
        }
    }
    fn import(&mut self) -> Result<Import> {
        let at = self.peek().at;
        let alias = if self.is("_")
            && matches!(self.tokens.get(self.idx+1).map(|t|&t.kind),Some(Kind::Str(path)) if path=="embed" || path=="time/tzdata")
        {
            self.take();
            Some("_".into())
        } else if matches!(self.peek().kind, Kind::Id(_)) {
            Some(self.name()?)
        } else {
            None
        };
        let token = self.take();
        let Kind::Str(path)=token.kind else{return Err(token.at.error("E002","expected an import path"))};
        Ok(Import { path, alias, at })
    }
    fn abi(&mut self) -> Result<()> {
        let token = self.take();
        if !matches!(token.kind,Kind::Str(ref s) if s=="C") {
            return Err(token.at.error("E301", "expected the C calling convention"));
        }
        Ok(())
    }
    fn function(&mut self, linkage: Linkage) -> Result<Function> {
        self.expect("func")?;
        let receiver = if self.eat("(") {
            let at = self.peek().at;
            let name = self.name()?;
            let mode = self.mode();
            let ty = self.type_name()?;
            self.expect(")")?;
            Some(Param {
                name,
                at,
                mode,
                ty,
                variadic: false,
            })
        } else {
            None
        };
        let at = self.peek().at;
        let name = self.name()?;
        let generic = if self.eat("[") {
            let pos = self.peek().at;
            let name = self.name()?;
            if matches!(&self.instance, Some((param, _)) if param == &name) {
                return Err(pos
                    .error(
                        "E101",
                        "method parameter repeats the receiver type parameter",
                    )
                    .help("use a different type parameter name for the method"));
            }
            let mut terms = Vec::new();
            loop {
                let at = self.peek().at;
                let term =
                    if self.is("int") || self.is("int64") || self.is("uint32") || self.is("bool") {
                        let Kind::Id(word) = self.take().kind else { unreachable!() };
                        word
                    } else {
                        let mut term = self.name()?;
                        if self.eat(".") {
                            term.push('.');
                            term.push_str(&self.name()?);
                        }
                        term
                    };
                terms.push((term, at));
                if !self.eat("|") {
                    break;
                }
            }
            self.expect("]")?;
            Some(TypeParameter { name, terms })
        } else {
            None
        };
        let Signature {
            args,
            borrowed,
            ret,
            result_names,
        } = self.signature(
            linkage,
            generic.as_ref().map(|p| p.name.as_str()),
            false,
            receiver.is_none() && generic.is_none(),
        )?;
        let body = if linkage == Linkage::Import {
            Vec::new()
        } else {
            self.type_parameter = generic.as_ref().map(|p| p.name.clone());
            let body = self.block(0)?;
            self.type_parameter = None;
            body
        };
        Ok(Function {
            generic,
            borrowed,
            linkage,
            name,
            at,
            receiver,
            args,
            ret,
            result_names,
            body,
        })
    }
    // Distinguish (A, B) from (x, y T) without interpreting type names.
    // A qualified, map, channel or array type starts an unnamed result list.
    fn named_results(&self) -> bool {
        let mut i = self.idx;
        while let Some(Token {
            kind: Kind::Id(_), ..
        }) = self.tokens.get(i)
        {
            // The bracket in map[K]V starts the key type. It cannot
            // begin an array declaration for the preceding result names.
            if matches!(&self.tokens[i].kind, Kind::Id(name) if matches!(name.as_str(), "chan" | "map"))
            {
                return false;
            }
            match self.tokens.get(i + 1).map(|t| &t.kind) {
                Some(Kind::Sym(",")) => i += 2,
                Some(Kind::Id(_) | Kind::Sym("[" | "&" | "<-")) => return true,
                _ => break,
            }
        }
        false
    }

    fn callback_scalar(&mut self, parameter: Option<&str>) -> Result<String> {
        if let Some(name) = parameter {
            if self.eat(name) {
                return Ok(name.into());
            }
        }
        if self.eat("bool") {
            return Ok("bool".into());
        }
        Ok(self.integer_type()?.name().into())
    }

    fn callback_type(&mut self, parameter: Option<&str>) -> Result<Type> {
        self.expect("(")?;
        if self.eat("&") {
            if self.eat("[") {
                self.expect("]")?;
                if !self.eat("uint8") {
                    self.expect("byte")?;
                }
                self.expect(")")?;
                self.expect("[")?;
                self.expect("]")?;
                if !self.eat("uint8") {
                    self.expect("byte")?;
                }
                return Ok(Type::Callback(CallbackType::ByteMapper));
            }
            self.expect("string")?;
            self.expect(")")?;
            self.expect("string")?;
            return Ok(Type::Callback(CallbackType::TextMapper));
        }
        let mut inputs = Vec::new();
        if !self.is(")") {
            loop {
                let at = self.peek().at;
                if inputs.len() == Callback::MAX_INPUTS {
                    return Err(at.error(
                        "E002",
                        format!(
                            "a callback accepts at most {} scalar parameters",
                            Callback::MAX_INPUTS
                        ),
                    ));
                }
                inputs.push((self.callback_scalar(parameter)?, at));
                if !self.eat(",") {
                    break;
                }
            }
        }
        self.expect(")")?;
        let result = if self.is(")") || self.is(",") {
            None
        } else {
            Some(self.callback_scalar(parameter)?)
        };
        Ok(Type::Callback(CallbackType::Scalar { inputs, result }))
    }

    fn signature(
        &mut self,
        linkage: Linkage,
        parameter: Option<&str>,
        interface: bool,
        allow_variadic: bool,
    ) -> Result<Signature> {
        self.expect("(")?;
        let mut args = vec![];
        if !self.eat(")") {
            loop {
                let mut names = vec![(self.peek().at, self.name()?)];
                while self.eat(",") {
                    names.push((self.peek().at, self.name()?));
                }
                // Go go1.0.1 src/pkg/go/parser/parser.go tryVarType.
                // Keep the ellipsis distinct from an ordinary slice parameter.
                let pos = self.peek().at;
                let variadic = self.eat("...");
                let mode = if variadic { Mode::Value } else { self.mode() };
                let ty = if variadic {
                    if linkage != Linkage::Internal {
                        return Err(
                            pos.error("E301", "a C signature cannot use Gown variadic parameters")
                        );
                    }
                    if !allow_variadic || names.len() != 1 {
                        return Err(pos.error(
                            "E102",
                            "a variadic parameter needs one name in a non-generic free function",
                        ));
                    }
                    let tail = if self.eat("string") {
                        Type::Owners(None, Box::new(Type::Named("string".into())))
                    } else {
                        let nested = self.eat("[");
                        if nested {
                            self.expect("]")?;
                        }
                        let buffer = if self.eat("byte") || self.eat("uint8") {
                            Type::Buffer(Element::Byte)
                        } else if self.eat("int") || self.eat("int64") {
                            Type::Buffer(Element::Int)
                        } else {
                            let expected = if nested {
                                "expected an integer or byte slice after '...'"
                            } else {
                                "expected int, int64, byte, uint8, string or a numeric slice after '...'"
                            };
                            return Err(self.peek().at.error("E102", expected));
                        };
                        if nested {
                            Type::Owners(None, Box::new(buffer))
                        } else {
                            buffer
                        }
                    };
                    if !self.is(")") {
                        return Err(self
                            .peek()
                            .at
                            .error("E102", "a variadic parameter must be last"));
                    }
                    tail
                } else if self.eat("func") {
                    self.callback_type(parameter)?
                } else {
                    self.type_name()?
                };
                for (at, name) in names {
                    args.push(Param {
                        variadic,
                        name,
                        at,
                        mode,
                        ty: ty.clone(),
                    })
                }
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let borrowed = self.eat("&");
        if borrowed && self.is("mut") {
            return Err(self.peek().at.error(
                "E205",
                "only shared buffer and string results can be borrowed",
            ));
        }
        let mut result_names = Vec::new();
        let ret = if !borrowed
            && (self.is("{")
                || self.is(";") && self.peek().end == 0
                || (interface || linkage == Linkage::Import) && (self.is(";") || self.is("}")))
        {
            vec![]
        } else if !borrowed && self.eat("(") {
            let mut types = Vec::new();
            if self.named_results() {
                if linkage == Linkage::Import {
                    return Err(self
                        .peek()
                        .at
                        .error("E301", "C prototypes require an unnamed result"));
                }
                loop {
                    let start = result_names.len();
                    loop {
                        result_names.push((self.peek().at, self.name()?));
                        if !self.eat(",") {
                            break;
                        }
                    }
                    if self.is("&") {
                        return Err(self
                            .peek()
                            .at
                            .error("E205", "named results require value types")
                            .help("use a single unnamed borrowed buffer or string result"));
                    }
                    let ty = self.type_name()?;
                    for _ in start..result_names.len() {
                        types.push(ty.clone());
                    }
                    if self.eat(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            } else {
                types.push(self.type_name()?);
                self.expect(",")?;
                loop {
                    types.push(self.type_name()?);
                    if self.eat(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            types
        } else {
            vec![self.type_name()?]
        };
        Ok(Signature {
            args,
            borrowed,
            ret,
            result_names,
        })
    }
    // A literal has a private symbol and an independent function scope. It
    // cannot retain a reference to the stack frame that registers it.
    fn literal(&mut self, at: Span, launch_depth: Option<usize>) -> Result<Value> {
        if self.literal_depth.is_some() && launch_depth.is_none() {
            return Err(at.error(
                "E002",
                "a nested literal requires go, WaitGroup.Go, Once.Do or Map.Range",
            ));
        }
        let depth = launch_depth.unwrap_or(0);
        let enclosing = self.literal_depth.replace(depth);
        // A literal starts a new function even when invoked immediately.
        let enclosing_unsafe = std::mem::take(&mut self.in_unsafe);
        let header = std::mem::take(&mut self.in_header);
        let Signature {
            args,
            borrowed,
            ret,
            result_names,
        } = self.signature(Linkage::Internal, None, false, false)?;
        // Register parents first. A callback can itself launch a worker that
        // needs to be specialized before its private declaration is visited.
        let index = self.literals.len();
        let name = format!("literal.{index}");
        self.literals.push(Function {
            name: name.clone(),
            at,
            args,
            borrowed,
            ret,
            result_names,
            body: Vec::new(),
            generic: None,
            linkage: Linkage::Internal,
            receiver: None,
        });
        let body = self.block(depth)?;
        self.literals[index].body = body;
        self.in_header = header;
        self.literal_depth = enclosing;
        self.in_unsafe = enclosing_unsafe;
        Ok(Value::Function(name))
    }
    fn block(&mut self, depth: usize) -> Result<Vec<Stmt>> {
        if depth > 40 {
            return Err(self.peek().at.error("E002", "block nesting limit reached"));
        }
        self.expect("{")?;
        let mut body = vec![];
        while !self.eat("}") {
            body.push(self.statement(depth)?);
            if !self.is("}") {
                self.expect(";")?
            }
        }
        Ok(body)
    }
    fn starts_range(&self) -> bool {
        self.is("range") || [1, 3].into_iter().any(|n| {
            matches!(self.tokens.get(self.idx + n).map(|t| &t.kind), Some(Kind::Sym(":=")))
                && matches!(self.tokens.get(self.idx + n + 1).map(|t| &t.kind), Some(Kind::Id(id)) if id == "range")
        })
    }

    fn range_loop(&mut self, depth: usize) -> Result<Statement> {
        let mut names = Vec::new();
        if !self.is("range") {
            loop {
                let at = self.peek().at;
                let name = if self.eat("_") {
                    "_".into()
                } else {
                    self.name()?
                };
                names.push((at, name));
                if names.len() == 2 || !self.eat(",") {
                    break;
                }
            }
            self.expect(":=")?;
        }
        self.expect("range")?;
        let source = self.expr(0)?;
        self.in_header = false;
        Ok(Statement::Range(names, source, self.block(depth + 1)?))
    }

    fn switch(&mut self, depth: usize) -> Result<Statement> {
        if depth >= 40 {
            return Err(self.peek().at.error("E002", "block nesting limit reached"));
        }
        self.in_header = true;
        let (init, tag) = if self.is("{") {
            (None, None)
        } else {
            let first = self.simple()?;
            if self.eat(";") {
                let tag = if self.is("{") {
                    None
                } else {
                    Some(self.expr(0)?)
                };
                (Some(Box::new(first)), tag)
            } else {
                let Statement::Eval(tag) = first.kind else {
                    return Err(first.at.error("E002","expected a switch expression or ';' after initializer"));
                };
                (None, Some(tag))
            }
        };
        self.in_header = false;
        self.expect("{")?;
        let mut cases = Vec::new();
        let mut default = None;
        while !self.eat("}") {
            let at = self.peek().at;
            let mut matches = Vec::new();
            if self.eat("case") {
                loop {
                    if self.is(":") || self.is(",") {
                        return Err(self.peek().at.error("E002", "expected a case expression"));
                    }
                    matches.push(self.expr(0)?);
                    if !self.eat(",") {
                        break;
                    }
                }
            } else if self.eat("default") {
                if let Some(previous) = default.replace(at) {
                    return Err(at
                        .error("E002", "duplicate default clause")
                        .note(previous, "first default clause here")
                        .help("keep a single default clause in this switch"));
                }
            } else {
                return Err(at.error("E002", "expected 'case', 'default' or '}' in switch"));
            }
            self.expect(":")?;
            let mut body = Vec::new();
            while !self.is("case") && !self.is("default") && !self.is("}") {
                body.push(self.statement(depth + 1)?);
                if !self.is("}") {
                    self.expect(";")?;
                }
            }
            cases.push(Case { at, matches, body });
        }
        Ok(Statement::Switch(init, tag, cases))
    }

    fn select(&mut self, depth: usize) -> Result<Statement> {
        if depth >= 40 {
            return Err(self.peek().at.error("E002", "block nesting limit reached"));
        }
        self.expect("{")?;
        let mut clauses = vec![];
        let mut default = None;
        while !self.eat("}") {
            let at = self.peek().at;
            let comm = if self.eat("case") {
                let stmt = self.simple()?;
                let receive = |e: &Expr| matches!(e.kind, Value::Receive(_));
                let valid = match &stmt.kind {
                    Statement::Send(..) => true,
                    Statement::Let(_, e) | Statement::Assign(_, e) | Statement::Eval(e) => {
                        receive(e)
                    }
                    Statement::Unpack(names, e) => names.len() == 2 && receive(e),
                    Statement::Multi(paths, values) => {
                        paths.len() == 2 && values.len() == 1 && receive(&values[0])
                    }
                    _ => false,
                };
                if !valid {
                    return Err(stmt
                        .at
                        .error("E002", "expected one channel send or receive in select"));
                }
                Some(stmt)
            } else if self.eat("default") {
                if let Some(previous) = default.replace(at) {
                    return Err(at
                        .error("E002", "duplicate default clause")
                        .note(previous, "first default clause here")
                        .help("keep a single default clause in this select"));
                }
                None
            } else {
                return Err(at.error("E002", "expected 'case', 'default' or '}' in select"));
            };
            self.expect(":")?;
            let mut body = Vec::new();
            while !self.is("case") && !self.is("default") && !self.is("}") {
                body.push(self.statement(depth + 1)?);
                if !self.is("}") {
                    self.expect(";")?;
                }
            }
            clauses.push(SelectCase { at, comm, body });
        }
        Ok(Statement::Select(clauses))
    }

    fn starts_sync_literal(&self) -> bool {
        let tokens = &self.tokens[self.idx..];
        tokens.len() >= 5
            && matches!(tokens[0].kind, Kind::Id(_))
            && tokens[1].kind == Kind::Sym(".")
            && matches!(&tokens[2].kind, Kind::Id(n) if n == "Go" || n == "Do" || n == "Range")
            && tokens[3].kind == Kind::Sym("(")
            && matches!(&tokens[4].kind, Kind::Id(n) if n == "func")
    }

    fn statement(&mut self, depth: usize) -> Result<Stmt> {
        let at = self.peek().at;
        let kind = if self.eat("unsafe") {
            let outer = std::mem::replace(&mut self.in_unsafe, true);
            let body = self.block(depth + 1);
            self.in_unsafe = outer;
            Statement::Unsafe(body?)
        } else if self.eat("if") {
            self.in_header = true;
            let first = self.simple()?;
            let (init, cond) = if self.eat(";") {
                (Some(Box::new(first)), self.expr(0)?)
            } else {
                let Statement::Eval(e) = first.kind else {
                    return Err(at.error("E002", "expected an if condition or ';' after initializer"));
                };
                (None, e)
            };
            self.in_header = false;
            let yes = self.block(depth + 1)?;
            let no = if self.eat("else") {
                if self.is("if") {
                    vec![self.statement(depth + 1)?]
                } else {
                    self.block(depth + 1)?
                }
            } else {
                vec![]
            };
            Statement::If(init, cond, yes, no)
        } else if self.eat("select") {
            self.select(depth)?
        } else if self.eat("switch") {
            self.switch(depth)?
        } else if self.eat("fallthrough") {
            return Err(at
                .error("E002", "fallthrough is not supported")
                .help("combine case expressions with commas or call a shared helper"));
        } else if self.eat("for") {
            self.in_header = true;
            if self.starts_range() {
                return Ok(Stmt {
                    at,
                    kind: self.range_loop(depth)?,
                });
            }
            let first = if self.is("{") || self.is(";") {
                None
            } else {
                Some(self.simple()?)
            };
            let (init, cond, step) = if self.eat(";") {
                let cond = if self.is(";") {
                    None
                } else {
                    Some(self.expr(0)?)
                };
                self.expect(";")?;
                let step = if self.is("{") {
                    None
                } else {
                    Some(Box::new(self.simple()?))
                };
                (first.map(Box::new), cond, step)
            } else {
                let cond = match first {
                    None => None,
                    Some(Stmt {
                        kind: Statement::Eval(e),
                        ..
                    }) => Some(e),
                    _ => return Err(at.error("E002", "expected loop condition or three clauses")),
                };
                (None, cond, None)
            };
            self.in_header = false;
            Statement::For(init, cond, step, self.block(depth + 1)?)
        } else if self.eat("var") {
            let n = self.name()?;
            let ty = self.type_name()?;
            let init = if self.eat("=") {
                Some(self.expr(0)?)
            } else {
                None
            };
            Statement::Var(n, ty, init)
        } else if self.starts_sync_literal() {
            // Keep the lexical block limit across synchronization callbacks.
            // Receiver type checking belongs to the call checker.
            let receiver = self.name()?;
            self.expect(".")?;
            let method = self.name()?;
            self.expect("(")?;
            let site = self.take().at;
            let worker = self.literal(site, Some(depth + 1))?;
            let mut args = vec![Expr {
                at: site,
                kind: worker,
            }];
            if self.eat(",") {
                if self.is(")") {
                    return Err(self
                        .peek()
                        .at
                        .error("E002", "expected an argument after ','"));
                }
                args.extend(self.list(")", 0)?);
            } else {
                self.expect(")")?;
            }
            Statement::Eval(Expr {
                at,
                kind: Value::Call(Some(Receiver::Name(receiver)), method, args),
            })
        } else if self.eat("go") {
            let call = if self.is("func") {
                let site = self.take().at;
                let Value::Function(name) = self.literal(site, Some(depth + 1))? else { unreachable!() };
                self.expect("(")?;
                Expr {
                    at: site,
                    kind: Value::Call(None, name, self.list(")", 0)?),
                }
            } else {
                self.expr(0)?
            };
            if !matches!(call.kind, Value::Call(..)) {
                return Err(call
                    .at
                    .error("E002", "go requires a function or method call"));
            }
            Statement::Go(call)
        } else if self.eat("defer") {
            // A worker has its own top-level defers even when its syntax
            // contributes to the enclosing parser's block depth limit.
            Statement::Defer(self.expr(0)?, depth != self.literal_depth.unwrap_or(0))
        } else if self.eat("break") {
            Statement::Break
        } else if self.eat("continue") {
            Statement::Continue
        } else if self.eat("return") {
            let mut results = vec![];
            if !self.is(";") && !self.is("}") {
                results.push(self.expr(0)?);
                while self.eat(",") {
                    results.push(self.expr(0)?);
                }
            }
            Statement::Return(results)
        } else {
            return self.simple();
        };
        Ok(Stmt { at, kind })
    }
    // A blank can stand for a missing binding only before a multi-result :=.
    // Keep it out of the expression grammar, even in a parenthesized read.
    fn simple_target(&mut self) -> Result<Expr> {
        if self.is("_") {
            let at = self.take().at;
            return Ok(Expr {
                at,
                kind: Value::Read(Path {
                    name: "_".into(),
                    part: Part::Whole,
                }),
            });
        }
        self.expr(0)
    }
    fn simple(&mut self) -> Result<Stmt> {
        let left = self.simple_target()?;
        if matches!(&left.kind, Value::Read(p) if p.name == "_") && !self.is(",") {
            return Err(left
                .at
                .error("E002", "use '_' in a multiple-result declaration"));
        }
        let at = left.at;
        let update = match self.peek().kind {
            Kind::Sym("++") => Some(Op::Add),
            Kind::Sym("--") => Some(Op::Sub),
            Kind::Sym(token) => compound(token),
            _ => None,
        };
        let kind = if self.is("<-") {
            let arrow = self.take().at;
            Statement::Send(left, arrow, self.expr(0)?)
        } else if self.is(",") {
            let Value::Read(first)=left.kind else{return Err(at.error("E002","expected assignment target"))};
            let mut dst = vec![first];
            while self.eat(",") {
                let Value::Read(p)=self.simple_target()?.kind else{return Err(at.error("E002","expected assignment target"))};
                dst.push(p)
            }
            if self.eat(":=") {
                if dst.iter().any(|p| !matches!(p.part, Part::Whole)) {
                    return Err(at.error("E002", "a short declaration needs new names"));
                }
                let names = dst.into_iter().map(|p| p.name).collect();
                return Ok(Stmt {
                    at,
                    kind: Statement::Unpack(names, self.expr(0)?),
                });
            }
            if dst.iter().any(|p| p.name == "_") {
                return Err(at.error("E002", "use '_' in a multiple-result declaration with ':='"));
            }
            self.expect("=")?;
            let mut values = vec![self.expr(0)?];
            while self.eat(",") {
                values.push(self.expr(0)?)
            }
            Statement::Multi(dst, values)
        } else if let Some(op) = update {
            let Value::Read(path) = left.kind else {
                return Err(at.error("E002", "expected assignment target"));
            };
            // go1.0.1 go.y uses OASOP with a literal 1 for ++ and --.
            let token = self.take();
            let rhs = if matches!(token.kind, Kind::Sym("++" | "--")) {
                Expr {
                    at: token.at,
                    kind: Value::Int(1),
                }
            } else {
                self.expr(0)?
            };
            Statement::Update(path, op, rhs)
        } else if self.is(":=") || self.is("=") {
            let Value::Read(path)=left.kind else{return Err(at.error("E002","expected assignment target"))};
            if self.eat(":=") {
                if !matches!(path.part, Part::Whole) {
                    return Err(at.error("E002", "expected one new name"));
                }
                Statement::Let(path.name, self.expr(0)?)
            } else {
                self.expect("=")?;
                Statement::Assign(path, self.expr(0)?)
            }
        } else {
            Statement::Eval(left)
        };
        Ok(Stmt { at, kind })
    }
    fn indexed(&mut self, name: String, depth: usize, mode: Mode) -> Result<Value> {
        let low = if self.is(":") {
            None
        } else {
            Some(Box::new(self.expr(depth + 1)?))
        };
        if self.eat(":") {
            let high = if self.is("]") {
                None
            } else {
                Some(Box::new(self.expr(depth + 1)?))
            };
            self.expect("]")?;
            Ok(Value::View(name, low, high, mode))
        } else {
            self.expect("]")?;
            let path = Path {
                name,
                part: Part::Index(low.unwrap()),
            };
            Ok(if mode == Mode::Unique {
                Value::Address(path, true)
            } else {
                Value::Read(path)
            })
        }
    }

    fn path(&mut self, name: String, depth: usize) -> Result<Path> {
        let part = if self.eat(".") {
            Part::Field(self.name()?)
        } else if self.eat("[") {
            let i = self.expr(depth + 1)?;
            self.expect("]")?;
            Part::Index(Box::new(i))
        } else {
            Part::Whole
        };
        Ok(Path { name, part })
    }
    fn list(&mut self, end: &str, depth: usize) -> Result<Vec<Expr>> {
        let mut args = vec![];
        if !self.eat(end) {
            loop {
                let arg = self.expr(depth + 1)?;
                if end == ")" && self.is("...") {
                    let at = self.take().at;
                    args.push(Expr {
                        at,
                        kind: Value::Spread(Box::new(arg)),
                    });
                    if !self.eat(")") {
                        return Err(at.error("E102", "a spread argument must be last"));
                    }
                    break;
                }
                args.push(arg);
                if self.eat(end) {
                    break;
                }
                if !self.eat(",") {
                    return Err(self
                        .peek()
                        .at
                        .error("E002", format!("expected '{end}' or ',' after expression")));
                }
                if end == "}" && self.eat("}") {
                    break;
                }
            }
        }
        Ok(args)
    }
    fn type_argument<'a>(&self, token: &'a Token) -> Option<&'a str> {
        let Kind::Id(name) = &token.kind else { return None };
        match name.as_str() {
            "int" | "int64" => Some("int"),
            "uint32" | "bool" => Some(name),
            _ if self.literal_depth.is_none() && self.type_parameter.as_ref() == Some(name) => {
                Some(name)
            }
            _ => None,
        }
    }

    fn starts_typed_target(&self) -> bool {
        if !self.is("[")
            || !matches!(
                self.tokens.get(self.idx + 2).map(|t| &t.kind),
                Some(Kind::Sym("]"))
            )
        {
            return false;
        }
        // Scalar keywords cannot be variable names. Preserve a bare a[T]
        // as an index until a callback parameter gives it a function context.
        match self.type_argument(&self.tokens[self.idx + 1]) {
            Some("int" | "uint32" | "bool") => true,
            Some(_) => matches!(
                self.tokens.get(self.idx + 3).map(|t| &t.kind),
                Some(Kind::Sym("("))
            ),
            None => false,
        }
    }

    fn typed_target(
        &mut self,
        recv: Option<Receiver>,
        name: String,
        depth: usize,
    ) -> Result<Value> {
        self.expect("[")?;
        // Concrete error types are qualified by a source import. Keep the
        // qualifier for semantic lookup and require an immediate call.
        if matches!(recv, Some(Receiver::Name(_)))
            && name == "AsType"
            && (self.is("error")
                || matches!(
                    self.tokens.get(self.idx + 1).map(|t| &t.kind),
                    Some(Kind::Sym("."))
                ))
        {
            let target = if self.eat("error") {
                "error".to_owned()
            } else {
                let package = self.name()?;
                self.expect(".")?;
                format!("{package}.{}", self.name()?)
            };
            self.expect("]")?;
            self.expect("(")?;
            return Ok(Value::Call(
                recv,
                format!("{name}.{target}"),
                self.list(")", depth)?,
            ));
        }
        let token = self.take();
        // A direct call may need the string type to select an empty result
        // (cmp.Or[string]()). First-class callbacks still require scalars.
        let kind = self
            .type_argument(&token)
            .or_else(|| {
                (matches!(&token.kind, Kind::Id(s) if s == "string")
                    && matches!(
                        self.tokens.get(self.idx + 1).map(|t| &t.kind),
                        Some(Kind::Sym("("))
                    ))
                .then_some("string")
            })
            .ok_or_else(|| {
                token.at.error(
                    "E002",
                    "expected a scalar type or the current function's type parameter",
                )
            })?;
        self.expect("]")?;
        if !self.eat("(") {
            let path = match recv {
                Some(Receiver::Name(alias)) => Path {
                    name: alias,
                    part: Part::Field(name),
                },
                None => Path {
                    name,
                    part: Part::Whole,
                },
                Some(Receiver::Member(..) | Receiver::Result(_)) => {
                    return Err(token.at.error("E002", "expected a function name"))
                }
            };
            return Ok(Value::Instance(Box::new(path), kind.into(), token.at));
        }
        Ok(Value::Call(
            recv,
            format!("{name}.{kind}"),
            self.list(")", depth)?,
        ))
    }

    fn expr(&mut self, depth: usize) -> Result<Expr> {
        self.logical(Logic::Or, depth)
    }

    // Comparisons bind more tightly than &&, which binds more tightly
    // than ||. Keep a chain flat so it can share one short-circuit exit.
    fn logical(&mut self, op: Logic, depth: usize) -> Result<Expr> {
        let (symbol, next): (_, fn(&mut Self, usize) -> Result<Expr>) = match op {
            Logic::Or => ("||", |p, d| p.logical(Logic::And, d)),
            Logic::And => ("&&", |p, d| p.binary(0, d)),
        };
        let first = next(self, depth)?;
        if !self.is(symbol) {
            return Ok(first);
        }
        let at = first.at;
        let mut terms = vec![first];
        while self.eat(symbol) {
            if terms.len() > 128 {
                return Err(at.error("E002", "expression chain limit reached"));
            }
            terms.push(next(self, depth + 1)?);
        }
        Ok(Expr {
            at,
            kind: Value::Logical(op, terms),
        })
    }

    fn path_value(&mut self, name: String, at: Span, depth: usize) -> Result<Value> {
        let path = self.path(name, depth)?;
        let (recv, name) = match path.part {
            Part::Field(member) if self.eat(".") => {
                let recv = Receiver::Member(Box::new((path.name, member)));
                let method = self.name()?;
                self.expect("(")?;
                return Ok(Value::Call(Some(recv), method, self.list(")", depth)?));
            }
            Part::Field(field) if self.is("(") || self.is("[") => {
                (Some(Receiver::Name(path.name)), field)
            }
            Part::Whole if self.is("(") => (None, path.name),
            _ if self.is("(") => return Err(at.error("E002", "invalid call target")),
            _ => return Ok(Value::Read(path)),
        };
        if self.eat("(") {
            Ok(Value::Call(recv, name, self.list(")", depth)?))
        } else {
            self.typed_target(recv, name, depth)
        }
    }

    // Keep the frames that survive a recursive call small. In particular,
    // parsing a nested package call needs none of the allocation, conversion
    // or unary-expression temporaries.
    fn identifier(&mut self, at: Span, depth: usize) -> Result<Value> {
        let mut name = self.name()?;
        if !self.in_header
            && self.is(".")
            && (self.literal_argument(self.idx + 2)
                || matches!(
                    self.tokens.get(self.idx + 2).map(|t| &t.kind),
                    Some(Kind::Sym("{"))
                ))
        {
            self.expect(".")?;
            name.push('.');
            name.push_str(&self.name()?);
        }
        if !self.in_header && self.literal_argument(self.idx) {
            self.specialize_name(&mut name)?;
        }
        if !self.in_header && self.eat("{") {
            let mut fields = vec![];
            while !self.eat("}") {
                let pos = self.peek().at;
                let key = self.name()?;
                self.expect(":")?;
                fields.push((key, pos, self.expr(depth + 1)?));
                if self.eat("}") {
                    break;
                }
                self.expect(",")?;
            }
            Ok(Value::Record(name, fields))
        } else if self.starts_typed_target() {
            self.typed_target(None, name, depth)
        } else if self.eat("[") {
            self.indexed(name, depth, Mode::Shared)
        } else {
            self.path_value(name, at, depth)
        }
    }

    fn allocation(&mut self, at: Span, depth: usize) -> Result<Value> {
        Ok(if self.is("[") {
            let t = self.array_type(depth)?;
            self.expect("{")?;
            let values = self.list("}", depth)?;
            match t {
                spec @ Type::Owners(..) => Value::Owners(spec, values),
                Type::Array(n, kind) => Value::Array(n, kind, values),
                Type::Buffer(e) => Value::Buffer(e, values),
                _ => unreachable!(),
            }
        } else {
            self.expect("make")?;
            self.expect("(")?;
            match self.type_name()? {
                channel @ Type::Channel(..) => {
                    let capacity = if self.eat(",") {
                        Some(Box::new(self.expr(depth + 1)?))
                    } else {
                        None
                    };
                    self.expect(")")?;
                    Value::MakeChannel(channel, capacity)
                }
                ty @ Type::Map(..) => {
                    self.expect(")")?;
                    Value::MakeMap(ty)
                }
                spec @ Type::Owners(None, _) => {
                    self.expect(",")?;
                    Value::NewOwners(spec, self.list(")", depth)?)
                }
                Type::Buffer(kind) => {
                    self.expect(",")?;
                    Value::Make(kind, self.list(")", depth)?)
                }
                _ => return Err(at.error("E102", "make requires a buffer, map or channel type")),
            }
        })
    }

    // Keep the storage name and a literal byte displacement together.
    // The address is usable only for an access or a checked foreign call.
    fn raw_access(&mut self, at: Span, deref: bool) -> Result<Value> {
        self.expect(".")?;
        if !deref {
            let query = if self.eat("Sizeof") {
                Some(LayoutQuery::Size)
            } else if self.eat("Alignof") {
                Some(LayoutQuery::Alignment)
            } else if self.eat("Offsetof") {
                Some(LayoutQuery::Offset)
            } else {
                None
            };
            if let Some(query) = query {
                // Only a declaration is inspected. No expression is evaluated.
                self.expect("(")?;
                let name = self.name()?;
                let part = if self.eat(".") {
                    Part::Field(self.name()?)
                } else {
                    Part::Whole
                };
                self.expect(")")?;
                return Ok(Value::Layout(query, Path { name, part }));
            }
        }
        if !self.in_unsafe {
            return Err(at
                .error(
                    "E304",
                    "raw pointer access requires an unsafe block in this function",
                )
                .help("use an ordinary borrow or enclose this operation in unsafe { ... }"));
        }
        let add = self.eat("Add");
        if add {
            self.expect("(")?;
            self.expect("unsafe")?;
            self.expect(".")?;
        }
        self.expect("Pointer")?;
        self.expect("(")?;
        if self.is("nil") || self.is("0") {
            return Err(self
                .peek()
                .at
                .error("E304", "a null pointer has no storage")
                .help("use the address of a live integer or a nonempty array"));
        }
        self.expect("&")?;
        let write = self.eat("mut");
        let name = self.name()?;
        self.expect(")")?;
        let offset = if add {
            self.expect(",")?;
            let site = self.peek().at;
            let Kind::Int(bytes) = self.take().kind else {
                return Err(site.error("E304", "unsafe.Add requires a nonnegative literal byte offset")
                    .help("use ordinary indexed access for a computed position"));
            };
            self.expect(")")?;
            bytes
        } else {
            0
        };
        let path = Path {
            name,
            part: Part::Raw { write, offset },
        };
        Ok(if deref {
            Value::Read(path)
        } else {
            Value::Address(path, write)
        })
    }

    fn prefix(&mut self, depth: usize) -> Result<Value> {
        let at = self.peek().at;
        Ok(if self.eat("(") {
            let x = self.expr(depth + 1)?;
            self.expect(")")?;
            x.kind
        } else if self.eat("&") {
            let write = self.eat("mut");
            let name = self.name()?;
            if write && self.eat("[") {
                self.indexed(name, depth, Mode::Unique)?
            } else {
                Value::Address(self.path(name, depth)?, write)
            }
        } else if self.eat("*") {
            if self.eat("unsafe") {
                return self.raw_access(at, true);
            }
            Value::Read(Path {
                name: self.name()?,
                part: Part::Deref,
            })
        } else if self.eat("-") {
            if matches!(self.peek().kind, Kind::Int(n) if n==1u64<<63) {
                self.take();
                return Ok(Value::Int(i64::MIN));
            }
            if let Kind::Real(s) = &self.peek().kind {
                let text = format!("-{s}");
                self.take();
                return Ok(Value::Real(text));
            }
            Value::Negative(Box::new(self.binary(4, depth + 1)?))
        } else if self.eat("^") {
            Value::Complement(Box::new(self.binary(4, depth + 1)?))
        } else if self.eat("!") {
            Value::Not(Box::new(self.binary(4, depth + 1)?))
        } else if self.eat("<-") {
            Value::Receive(Box::new(self.binary(4, depth + 1)?))
        } else {
            let kind = self.integer_type()?;
            self.expect("(")?;
            let value = self.expr(depth + 1)?;
            self.expect(")")?;
            Value::Convert(kind, Box::new(value))
        })
    }

    fn operand(&mut self, at: Span, depth: usize) -> Result<Value> {
        match &self.peek().kind {
            Kind::Real(_) => {
                let Kind::Real(s)=self.take().kind else {unreachable!()};
                Ok(Value::Real(s))
            }
            Kind::Int(n) => {
                let value = *n;
                self.take();
                Ok(if let Ok(n) = i64::try_from(value) {
                    Value::Int(n)
                } else {
                    Value::Large(value)
                })
            }
            Kind::Str(_) => {
                let Kind::Str(t)=self.take().kind else{unreachable!()};
                Ok(Value::Text(t))
            }
            Kind::Sym("[") => self.allocation(at, depth),
            Kind::Sym("(" | "&" | "*" | "-" | "!" | "^" | "<-") => self.prefix(depth),
            Kind::Id(name) => match name.as_str() {
                n if Float::named(n).is_some() => {
                    let k = Float::named(n).unwrap();
                    self.take();
                    self.expect("(")?;
                    let value = self.expr(depth + 1)?;
                    self.expect(")")?;
                    Ok(Value::FloatCast(k, Box::new(value)))
                }
                n if Integer::named(n).is_some() => self.prefix(depth),
                "unsafe" => {
                    self.take();
                    self.raw_access(at, false)
                }
                "make" => self.allocation(at, depth),
                "struct" => {
                    self.type_name()?;
                    self.expect("{")?;
                    self.expect("}")?;
                    Ok(Value::Signal)
                }
                "func" => {
                    self.take();
                    self.literal(at, None)
                }
                "nil" | "true" | "false" => {
                    let value = match name.as_str() {
                        "nil" => Value::Nil,
                        flag => Value::Bool(flag == "true"),
                    };
                    self.take();
                    Ok(value)
                }
                _ => self.identifier(at, depth),
            },
            _ => Err(at.error("E002", "expected expression")),
        }
    }

    fn binary(&mut self, min: u8, depth: usize) -> Result<Expr> {
        let at = self.peek().at;
        if depth > 60 {
            return Err(at.error("E002", "expression nesting limit reached"));
        }
        let kind = self.operand(at, depth)?;
        self.infix(Expr { at, kind }, min, depth)
    }

    fn infix(&mut self, mut left: Expr, min: u8, depth: usize) -> Result<Expr> {
        let at = left.at;
        if matches!(left.kind, Value::Call(..)) && self.eat(".") {
            let at = self.peek().at;
            let name = self.name()?;
            self.expect("(")?;
            left = Expr {
                at,
                kind: Value::Call(
                    Some(Receiver::Result(Box::new(left))),
                    name,
                    self.list(")", depth)?,
                ),
            };
        }
        let mut chain = 0;
        loop {
            let (op, prec) = match self.peek().kind {
                Kind::Sym("==") => (Op::Eq, 1),
                Kind::Sym("!=") => (Op::Ne, 1),
                Kind::Sym("<") => (Op::Lt, 1),
                Kind::Sym("<=") => (Op::Le, 1),
                Kind::Sym(">") => (Op::Gt, 1),
                Kind::Sym(">=") => (Op::Ge, 1),
                Kind::Sym(token) => match arithmetic(token) {
                    Some(op) => op,
                    None => break,
                },
                _ => break,
            };
            if prec < min {
                break;
            }
            chain += 1;
            if chain > 128 {
                return Err(at.error("E002", "expression chain limit reached"));
            }
            self.take();
            let rhs = self.binary(prec + 1, depth + 1)?;
            left = Expr {
                at,
                kind: Value::Binary(op, Box::new(left), Box::new(rhs)),
            };
        }
        Ok(left)
    }
}
