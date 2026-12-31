//! Check the HTTP transport in its own scope. Recorder-only applications
//! keep the existing dispatcher without linking a socket or launching tasks.
use super::*;

pub(super) fn transport(result: &[Function], options: Options) -> Result<Vec<Function>> {
    if !result.iter().flat_map(|f| &f.code).any(|inst|matches!(&inst.op,
        Action::Call(_,name,_) if matches!(name.as_str(),"http.Get"|"http.GetContext"|"http.Server.Serve"|"http.Server.Shutdown")
    )) {return Ok(Vec::new());}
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
    // Keep public and private calls distinct. A user declaration must
    // never shadow a private checked operation or worker entry point.
    let mut names: HashMap<_, _> = fs
        .iter()
        .map(|f| (f.name.clone(), format!("http.transport.{}", f.name)))
        .collect();
    for (from, to) in [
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
    ] {
        names.insert(from.into(), to.into());
    }
    for f in &mut fs {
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
    Ok(fs)
}
