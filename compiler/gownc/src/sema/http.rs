//! Check the HTTP transport in its own scope. Recorder-only applications
//! keep the existing dispatcher without linking a socket or launching tasks.
use super::*;

// Preserve only static descriptors across dispatch. Peel calls through the
// resolved import so a similarly named user package cannot create a mount.
pub(super) fn file_mount(table: &Table, args: Vec<Expr>, at: Span) -> Result<Vec<Expr>> {
    let [mux, route, mut handler]: [Expr; 3] = args
        .try_into()
        .map_err(|_| at.error("E102", "ServeMux.Handle expects a route and a file handler"))?;
    let hint = "use http.StripPrefix(\"/files/\", http.FileServer(http.Dir(\"data\")))";
    let call = |expr: Expr, want: &str, n: usize| -> Result<Vec<Expr>> {
        let pos = expr.at;
        if let Value::Call(Some(Receiver::Name(alias)), name, args) = expr.kind {
            if name == want && table.package(&alias) == Some("http") && args.len() == n {
                return Ok(args);
            }
        }
        Err(pos
            .error("E102", format!("expected http.{want} with {n} argument(s)"))
            .help(hint))
    };
    let mut strip = Expr {
        at,
        kind: Value::Text(String::new()),
    };
    if matches!(&handler.kind, Value::Call(_, name, _) if name == "StripPrefix") {
        let mut parts = call(handler, "StripPrefix", 2)?.into_iter();
        strip = parts.next().unwrap();
        handler = parts.next().unwrap();
    }
    let dir = call(handler, "FileServer", 1)?.remove(0);
    let root = call(dir, "Dir", 1)?.remove(0);
    for arg in [&route, &strip, &root] {
        if !matches!(arg.kind, Value::Text(_)) {
            return Err(arg
                .at
                .error(
                    "E102",
                    "file routes, prefixes and roots must be string literals",
                )
                .help("the mux stores these names after registration returns"));
        }
    }
    if let Value::Text(s) = &route.kind {
        if !s.starts_with('/')
            || !s.ends_with('/')
            || s.chars()
                .any(|c| c.is_control() || matches!(c, '{' | '}' | '?' | '#' | '\\'))
        {
            return Err(route.at.error(
                "E102",
                "a file route must start and end with '/' and contain no query or parameter",
            ));
        }
    }
    Ok(vec![mux, route, strip, root])
}

fn file_handlers(result: &[Function], options: Options) -> Result<Vec<Function>> {
    if !result
        .iter()
        .flat_map(|f| &f.code)
        .any(|inst| matches!(&inst.op, Action::Call(_,name,_) if name == "http.ServeMux.Handle"))
    {
        return Ok(Vec::new());
    }
    let mut scope = Table {
        options: Options {
            library: true,
            ..options
        },
        ..Table::default()
    };
    scope.packages.insert("os".into(), "os".into());
    scope.file_signatures();
    scope.packages.insert("io".into(), "io".into());
    scope.io_signatures();
    let bytes = (Mode::Shared, Ty::Buffer(Element::Byte));
    scope.register("asText", &[bytes], &[Ty::String]);
    scope.register("detect", &[bytes], &[Ty::String]);
    let module = frontend::parse(
        concat!(
            include_str!("../../../../library/net/http/files.gown"),
            "\n",
            include_str!("../../../../library/mime/type.gown"),
            "\n",
            include_str!("../../../../library/internal/utf8.gown"),
        ),
        true,
    )?;
    let mut fs = lower_module(module, &mut scope)?;
    qualify(
        &mut fs,
        "files",
        &[
            ("asText", "internal.decodedText"),
            ("detect", "http.DetectContentType"),
        ],
    );
    Ok(fs)
}

pub(super) fn transport(result: &[Function], options: Options) -> Result<Vec<Function>> {
    let mut handlers = file_handlers(result, options)?;
    if !result.iter().flat_map(|f| &f.code).any(|inst|matches!(&inst.op,
        Action::Call(_,name,_) if matches!(name.as_str(),"http.Get"|"http.GetContext"|"http.Server.Serve"|"http.Server.Shutdown")
    )) {return Ok(handlers);}
    let mut scope = Table {
        options: Options {
            library: true,
            ..options
        },
        ..Table::default()
    };
    use Mode::{Shared, Value};
    use Ty::{Context, Error, Server};
    let s = (Shared, Server);
    let text = (Shared, Ty::String);
    scope.types.insert("Server".into(), Server);
    scope.register("reason", &[(Value, Ty::INT)], &[Ty::String]);
    scope.register("start", &[s], &[Context, Error]);
    scope.register("stop", &[s], &[Error]);
    scope.register("ended", &[s], &[Ty::INT]);
    scope.register("finish", &[s], &[]);
    scope.register("count", &[s, (Value, Ty::INT)], &[Ty::INT]);
    scope.register(
        "dispatch",
        &[s, text, text],
        &[Ty::INT, Ty::String, Ty::String, Ty::String],
    );
    scope.register(
        "asText",
        &[(Shared, Ty::Buffer(Element::Byte))],
        &[Ty::String],
    );
    let module = frontend::parse(
        concat!(
            include_str!("../../../../library/net/http/transport.gown"),
            "\n",
            include_str!("../../../../library/internal/utf8.gown")
        ),
        true,
    )?;
    let mut fs = lower_module(module, &mut scope)?;
    qualify(
        &mut fs,
        "transport",
        &[
            ("start", "http.start"),
            ("stop", "http.stop"),
            ("ended", "http.ended"),
            ("count", "http.count"),
            ("finish", "http.finish"),
            ("dispatch", "http.dispatch"),
            ("reason", "http.StatusText"),
            ("asText", "internal.decodedText"),
            ("serve", "http.Server.Serve"),
            ("shutdown", "http.Server.Shutdown"),
            ("get", "http.Get"),
            ("getContext", "http.GetContext"),
        ],
    );
    handlers.extend(fs);
    Ok(handlers)
}

fn qualify(fs: &mut [Function], module: &str, aliases: &[(&str, &str)]) {
    // Keep public and private calls distinct. A user declaration must
    // never shadow a private checked operation or worker entry point.
    let mut names: HashMap<_, _> = fs
        .iter()
        .map(|f| (f.name.clone(), format!("http.{module}.{}", f.name)))
        .collect();
    for &(from, to) in aliases {
        names.insert(from.into(), to.into());
    }
    for f in fs {
        f.name.clone_from(&names[&f.name]);
        for inst in &mut f.code {
            match &mut inst.op {
                Action::Call(_, name, _)
                | Action::Launch(name, _)
                | Action::PushDefer(_, name, _) => {
                    if let Some(target) = names.get(name) {
                        name.clone_from(target);
                    }
                }
                _ => {}
            }
        }
    }
}
