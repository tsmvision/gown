//! The launcher and the platform entry point agree on one typed packet per
//! worker signature. Only the entry point depends on the host thread ABI.
use super::*;
use std::collections::HashSet;

pub(super) fn targets(fs: &[Function]) -> HashSet<&str> {
    fs.iter()
        .flat_map(|f| &f.code)
        .filter_map(|i| match &i.op {
            Action::Launch(name, _) | Action::AfterFunc(_, _, name, _) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn callbacks(fs: &[Function]) -> HashSet<&str> {
    fs.iter()
        .flat_map(|f| &f.code)
        .filter_map(|i| match &i.op {
            Action::AfterFunc(_, _, name, _) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn launch(name: &str, args: &[(Operand, Ty)]) -> String {
    let params = args
        .iter()
        .map(|(x, t)| format!("{} {}", ty(*t), value(x)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("call void @task.launch.{name}({params})")
}

// Follow synchronous calls only. Launching another task does not make the
// caller block. Include deferred calls and potential file cleanup.
fn blocking_targets(fs: &[Function]) -> HashSet<&str> {
    let mut blocked = HashSet::new();
    for f in fs {
        let file = f
            .ret
            .iter()
            .copied()
            .chain(f.locals.iter().map(|l| l.ty))
            .any(|ty| match ty {
                Ty::File
                | Ty::Interface(_)
                | Ty::Scanner
                | Ty::Logger
                | Ty::BufferedReader
                | Ty::BufferedWriter
                | Ty::TabWriter
                | Ty::TarReader
                | Ty::TarWriter
                | Ty::ZipWriter
                | Ty::ZipEntry
                | Ty::LzwReader
                | Ty::Bzip2Reader
                | Ty::FlateReader(_)
                | Ty::LzwWriter
                | Ty::FlateWriter(_)
                | Ty::GobEncoder
                | Ty::GobDecoder
                | Ty::CsvReader
                | Ty::CsvWriter
                | Ty::HexDumper
                | Ty::CodecWriter(_)
                | Ty::CodecReader(_)
                | Ty::StreamReader
                | Ty::NopReader(_)
                | Ty::MultiReader
                | Ty::MultiWriter
                | Ty::SectionReader
                | Ty::OffsetWriter
                | Ty::BytesReader
                | Ty::StringReader => true,
                Ty::OwnedRecord(_, layout) => layout.files != 0,
                _ => false,
            });
        if f.linkage == Linkage::Import
            || file
            || f.code.iter().any(|i| {
                matches!(
                    i.op,
                    Action::Invoke(..)
                        | Action::Print(..)
                        | Action::PrintString(..)
                        | Action::PrintError(..)
                        | Action::Text(..)
                )
            })
        {
            blocked.insert(f.name.as_str());
        }
    }
    loop {
        let old = blocked.len();
        for f in fs {
            if f.code.iter().any(|i| match &i.op {
                Action::Call(_, name, _) | Action::PushDefer(_, name, _) => {
                    name.starts_with("os.") || blocked.contains(name.as_str())
                }
                _ => false,
            }) {
                blocked.insert(f.name.as_str());
            }
        }
        if old == blocked.len() {
            return blocked;
        }
    }
}

pub(super) fn communication(template: &str, pool: bool, yield_fn: &str) -> String {
    let native = format!("call i32 @{yield_fn}()");
    template
        .replace("HOST_YIELD", yield_fn)
        .replace("; PREPARE_WAIT", if pool {
            "%task = call ptr @gown_task_prepare(ptr %cases, i64 %n)\n  %task.slot = getelementptr %waiter, ptr %w, i32 0, i32 4\n  store ptr %task, ptr %task.slot, align 8"
        } else { "" })
        .replace("; WAIT_FOR_PEER", if pool {"call void @gown_task_suspend()"} else {&native})
        .replace("; READY_PEER", if pool {
            "%task.slot = getelementptr %waiter, ptr %w, i32 0, i32 4\n  %task = load ptr, ptr %task.slot, align 8\n  call void @gown_task_ready(ptr %task)"
        } else {""})
        .replace("; NOTIFY_WAITERS", if pool {"call void @gown_task_notify(ptr %p)"} else {""})
}

pub(super) fn runtime(
    out: &mut String,
    fs: &[Function],
    workers: &HashSet<&str>,
    abi: &BoolAbi<'_>,
    pool: bool,
    owned_zones: bool,
    callbacks: &HashSet<&str>,
) {
    let blocking = if pool {
        blocking_targets(fs)
    } else {
        HashSet::new()
    };
    out.push_str(if pool {
        "declare void @gown_task_submit(ptr, ptr, i32)\ndeclare ptr @gown_task_prepare(ptr, i64)\ndeclare void @gown_task_suspend()\ndeclare void @gown_task_ready(ptr)\ndeclare void @gown_task_notify(ptr)\ndeclare i32 @gown_task_pause()\n"
    } else if cfg!(windows) {
        include_str!("threads-windows.ll")
    } else {
        include_str!("threads-posix.ll")
    });
    for f in fs.iter().filter(|f| workers.contains(f.name.as_str())) {
        let name = &f.name;
        let fields: Vec<_> = f.locals[..f.params].iter().map(|l| ty(l.ty)).collect();
        let params = fields
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{t} %a{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let packet = format!("%task.args.{name}");
        writeln!(out, "{packet} = type {{ {} }}", fields.join(", ")).unwrap();
        if callbacks.contains(name.as_str()) {
            afterfunc::adapter(out, f, &fields, &params);
        }
        writeln!(
            out,
            "define internal void @task.launch.{name}({params}) {{\nentry:"
        )
        .unwrap();
        // LLVM computes padding for the target. The caller never touches a
        // packet after publication, even when the worker finishes first.
        writeln!(
            out,
            "  %size = ptrtoint ptr getelementptr ({packet}, ptr null, i32 1) to i64"
        )
        .unwrap();
        writeln!(
            out,
            "  %buffer = call %buf @buf.make(i64 %size, i64 %size, i64 1)"
        )
        .unwrap();
        writeln!(out, "  %p = extractvalue %buf %buffer, 0").unwrap();
        let field =
            |i: usize| format!("  %field{i} = getelementptr {packet}, ptr %p, i32 0, i32 {i}");
        for (i, t) in fields.iter().enumerate() {
            writeln!(out, "{}\n  store {t} %a{i}, ptr %field{i}", field(i)).unwrap();
        }
        // Publish a share before the child can start, even if it finishes
        // before the submit call returns.
        if owned_zones {
            out.push_str("  call void @tz.retain()\n");
        }
        if pool {
            let mode = i32::from(blocking.contains(name.as_str()));
            writeln!(
                out,
                "  call void @gown_task_submit(ptr @task.entry.{name}, ptr %p, i32 {mode})"
            )
            .unwrap();
        } else {
            writeln!(
                out,
                "  call void @task.start(ptr @task.entry.{name}, ptr %p)"
            )
            .unwrap();
        }
        out.push_str("  ret void\n}\n");

        let (thread_ty, zero) = if pool {
            ("void", "")
        } else if cfg!(windows) {
            ("i32", "0")
        } else {
            ("ptr", "null")
        };
        writeln!(
            out,
            "define internal {thread_ty} @task.entry.{name}(ptr %p) {{\nentry:"
        )
        .unwrap();
        let mut args = Vec::new();
        for (i, t) in fields.iter().enumerate() {
            writeln!(out, "{}\n  %a{i} = load {t}, ptr %field{i}", field(i)).unwrap();
            if f.locals[i].ty == Ty::Bool && abi.takes_i1(name) {
                writeln!(out, "  %flag{i} = icmp ne i64 %a{i}, 0").unwrap();
                args.push(format!("{} %flag{i}", abi.param));
            } else {
                args.push(format!("{t} %a{i}"));
            }
        }
        writeln!(out, "  %packet = insertvalue %buf zeroinitializer, ptr %p, 0\n  call void @buf.drop(%buf %packet)").unwrap();
        let result = if abi.returns_i1(name) {
            abi.result.to_owned()
        } else {
            result_type(&f.ret)
        };
        let bind = if f.ret.is_empty() { "" } else { "%result = " };
        writeln!(
            out,
            "  {bind}call {result} @gown.{name}({})",
            args.join(", ")
        )
        .unwrap();
        for (i, &kind) in f.ret.iter().enumerate().filter(|(_, t)| t.needs_release()) {
            let item = if f.ret.len() == 1 {
                "%result".to_owned()
            } else {
                writeln!(out, "  %item{i} = extractvalue {result} %result, {i}").unwrap();
                format!("%item{i}")
            };
            writeln!(out, "  {}", drop_value(kind, &item, i)).unwrap();
        }
        if owned_zones {
            out.push_str("  call void @tz.release()\n");
        }
        writeln!(out, "  ret {thread_ty} {zero}\n}}").unwrap();
    }
}
