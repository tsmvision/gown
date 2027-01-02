// Copyright 2018 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Adapt isTest and isTestFunc from Go 1.27.5 src/cmd/go/internal/load/test.go.
// See llvm/scheduler/LICENSE and PATENTS.
use super::*;

/// Flags selected by the driver for a compiled test binary.
#[derive(Clone, Copy, Default)]
pub struct TestFlags {
    pub short: bool,
    pub verbose: bool,
}

impl TestFlags {
    // Only called for the actual bundled package. No user constant or
    // similarly named import alias can override the harness configuration.
    pub(crate) fn configure(self, module: &mut frontend::Module, name: &str) {
        for c in &mut module.constants {
            let value = match c.name.as_str() {
                "testBinary" => frontend::Value::Bool(true),
                "shortTests" => frontend::Value::Bool(self.short),
                "verboseTests" => frontend::Value::Bool(self.verbose),
                _ => continue,
            };
            std::rc::Rc::make_mut(&mut c.init).kind = value;
        }
        // Carry the selected identifier as a string literal, never as source.
        if let Some(f) = module
            .functions
            .iter_mut()
            .find(|f| f.receiver.is_none() && f.name == "runningTestName")
        {
            f.body = vec![frontend::Stmt {
                at: f.at,
                kind: frontend::Statement::Return(vec![frontend::Expr {
                    at: f.at,
                    kind: frontend::Value::Text(name.into()),
                }]),
            }];
        }
    }
}

#[derive(Clone, Debug)]
pub struct TestCase {
    pub name: String,
    pub at: Span,
}

fn is_test(name: &str) -> bool {
    let Some(tail)=name.strip_prefix("Test") else{return false;};
    !tail.starts_with(|c: char| c.is_lowercase())
}

fn alias(module: &frontend::Module) -> Option<&str> {
    module
        .imports
        .iter()
        .find(|i| i.path == "testing")
        .map(|i| i.alias.as_deref().unwrap_or("testing"))
}

/// Only consider functions declared in the selected test files.
pub fn test_cases(files: &[&str], selected: &[bool]) -> Result<Vec<TestCase>> {
    if files.len() != selected.len() {
        return Err(Span { line: 1, column: 1 }.error("E101", "missing test file selection"));
    }
    let module = frontend::parse_files(files, true)?;
    let name = alias(&module).map(|a| format!("{a}.T"));
    let mut end = 0;
    let bounds = files
        .iter()
        .map(|s| {
            end += source_lines(s);
            end
        })
        .collect::<Vec<_>>();
    let mut cases = Vec::new();
    for f in module.functions {
        if f.receiver.is_some()
            || !is_test(&f.name)
            || !selected[bounds.partition_point(|&n| n < f.at.line)]
        {
            continue;
        }
        if f.linkage != Linkage::Internal
            || !f.ret.is_empty()
            || f.generic.is_some()
            || !matches!(f.args.as_slice(),[p] if p.mode==Mode::Unique&&matches!(&p.ty,frontend::Type::Named(s) if Some(s)==name.as_ref()))
        {
            return Err(f
                .at
                .error("E102", format!("invalid test '{}'", f.name))
                .help(format!(
                    "import \"testing\" and declare func {}(t &mut testing.T)",
                    f.name
                )));
        }
        cases.push(TestCase {
            name: f.name,
            at: f.at,
        });
    }
    Ok(cases)
}

/// Use a normal Gown main so initializers, ownership and cleanup run
/// through the production compiler for every selected test.
pub fn emit_test(
    files: &[&str],
    test: &TestCase,
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<String> {
    emit_test_with_flags(files, test, options, packages, loader, TestFlags::default())
}

pub fn emit_test_with_flags(
    files: &[&str],
    test: &TestCase,
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
    flags: TestFlags,
) -> PackageResult<String> {
    let program = lower_tests(files, Some(test), options, packages, loader, flags)?;
    Ok(llvm::module(&program, options))
}

/// Even when a filter selects nothing, check the entire package before
/// reporting success. This path must never emit or execute a test binary.
pub fn check_tests(
    files: &[&str],
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
) -> PackageResult<()> {
    lower_tests(files, None, options, packages, loader, TestFlags::default()).map(|_| ())
}

fn lower_tests(
    files: &[&str],
    test: Option<&TestCase>,
    options: Options,
    packages: &[Package<'_>],
    loader: Option<&mut dyn PackageLoader>,
    flags: TestFlags,
) -> PackageResult<mir::Program> {
    validate_options(options)?;
    let mut module = frontend::parse_files(files, true)?;
    let main = if let Some(test) = test {
        let arg = alias(&module).ok_or_else(|| test.at.error("E101", "missing testing import"))?;
        if !module
            .functions
            .iter()
            .any(|f| f.name == test.name && f.at == test.at && is_test(&f.name))
        {
            return Err(test.at.error("E101", "unknown test").into());
        }
        // End the state's scope before the result trailer. Cleanup callbacks
        // may write output and must never become part of that trailer.
        format!(
            r#"package main
func main() {{
    var line int
    var column int
    var skipped bool
    if true {{
        var state {arg}.T
        {}(&mut state)
        l, c := state.Result()
        line = l
        column = c
        skipped = state.Skipped()
    }}
    println("\nGOWN-RESULT")
    println(line)
    println(column)
    if skipped {{ println(1) }} else {{ println(0) }}
}}"#,
            test.name
        )
    } else {
        "package main\nfunc main() {}".to_owned()
    };
    for f in &mut module.functions {
        if f.name == "main" && f.receiver.is_none() {
            if !f.args.is_empty()
                || !f.ret.is_empty()
                || f.linkage != Linkage::Internal
                || f.generic.is_some()
            {
                return Err(f
                    .at
                    .error("E101", "expected func main() with no result")
                    .into());
            }
            f.name = "test.original.main".into();
        }
    }
    module
        .functions
        .extend(frontend::parse(&main, false)?.functions);
    sema::lower(
        module,
        options,
        packages,
        loader,
        Some((flags, test.map_or("", |t| t.name.as_str()))),
    )
}
