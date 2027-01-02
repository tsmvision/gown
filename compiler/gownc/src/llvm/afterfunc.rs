//! A function timer can launch its task more than once. Keep one snapshot
//! of the captures, then issue independent shared handles for each launch.
use super::*;

pub(super) fn call(t: Temp, trigger: &AfterTrigger, name: &str, args: &[(Operand, Ty)]) -> String {
    let mut call = match trigger {
        AfterTrigger::Timer(delay) => format!(
            "%t{t} = call ptr @after.new.{name}(i64 {}, ptr null, i1 false",
            value(delay)
        ),
        AfterTrigger::Cancellation(ctx) => format!(
            "%t{t} = call ptr @after.new.{name}(i64 0, ptr {}, i1 true",
            value(ctx)
        ),
    };
    for (arg, kind) in args {
        write!(call, ", {} {}", ty(*kind), value(arg)).unwrap();
    }
    call.push(')');
    call
}

pub(super) fn runtime(out: &mut String, pool: bool, zones: bool) {
    let (result, ret, submit, wait) = if pool {
        (
            "void",
            "void",
            "call void @gown_task_submit(ptr @after.wait, ptr %ref, i32 0)",
            "call i32 @gown_task_pause()",
        )
    } else {
        let submit = "call void @task.start(ptr @after.wait, ptr %ref)";
        if cfg!(windows) {
            out.push_str("declare void @Sleep(i32)\n");
            ("i32", "i32 0", submit, "call void @Sleep(i32 1)")
        } else {
            out.push_str("@after.tick = internal constant [2 x i64] [i64 0, i64 1000000]\ndeclare i32 @nanosleep(ptr, ptr)\n");
            (
                "ptr",
                "ptr null",
                submit,
                "call i32 @nanosleep(ptr @after.tick, ptr null)",
            )
        }
    };
    out.push_str(
        &include_str!("afterfunc.ll")
            .replace("WAITER_TYPE", result)
            .replace("WAITER_RETURN", ret)
            .replace("; SUBMIT_WAITER", submit)
            .replace("; WAIT_UNTIL_TICK", wait)
            .replace(
                "; RETAIN_ZONES",
                if zones { "call void @tz.retain()" } else { "" },
            )
            .replace(
                "; RELEASE_ZONES",
                if zones { "call void @tz.release()" } else { "" },
            ),
    );
}

pub(super) const CHANGE: &str = "  %callback = icmp sge i64 %cause, 5
  br i1 %callback, label %function, label %channel
function:
  %was = call i64 @after.change(ptr %p, ptr %meta, i64 %cause, i64 %delay, i1 %stop)
  ret i64 %was
channel:";

pub(super) fn adapter(out: &mut String, f: &Function, fields: &[String], params: &str) {
    let name = &f.name;
    let packet = format!("%task.args.{name}");
    let sep = if fields.is_empty() { "" } else { ", " };
    writeln!(
        out,
        "define internal ptr @after.new.{name}(i64 %delay, ptr %context, i1 %onCancel{sep}{params}) {{
  %size = ptrtoint ptr getelementptr ({packet}, ptr null, i32 1) to i64
  %p = call ptr @after.make(i64 %delay, i64 %size, ptr @after.fire.{name}, ptr @after.drop.{name})
  %meta = call ptr @time.meta(ptr %p)
  %data = getelementptr i64, ptr %meta, i64 4"
    )
    .unwrap();
    let field =
        |i: usize| format!("  %field{i} = getelementptr {packet}, ptr %data, i32 0, i32 {i}");
    for (i, t) in fields.iter().enumerate() {
        writeln!(out, "{}\n  store {t} %a{i}, ptr %field{i}", field(i)).unwrap();
    }
    out.push_str(
        "  call void @after.schedule(ptr %p, ptr %context, i1 %onCancel)\n  ret ptr %p\n}\n",
    );
    writeln!(
        out,
        "define internal void @after.fire.{name}(ptr %meta) {{
  %data = getelementptr i64, ptr %meta, i64 4"
    )
    .unwrap();
    let mut args = Vec::new();
    for (i, t) in fields.iter().enumerate() {
        writeln!(out, "{}\n  %v{i} = load {t}, ptr %field{i}", field(i)).unwrap();
        if f.locals[i].ty.shared_handle() {
            writeln!(out, "  %h{i} = call ptr @chan.retain(ptr %v{i})").unwrap();
            args.push(format!("ptr %h{i}"));
        } else {
            // Only a one-shot cancellation trigger may transfer owners.
            // Its waiter marks the packet consumed before starting the task.
            args.push(format!("{t} %v{i}"));
        }
    }
    writeln!(
        out,
        "  call void @task.launch.{name}({})\n  ret void\n}}",
        args.join(", ")
    )
    .unwrap();
    writeln!(
        out,
        "define internal void @after.drop.{name}(ptr %meta) {{
  %data = getelementptr i64, ptr %meta, i64 4"
    )
    .unwrap();
    for (i, arg) in f.locals[..f.params].iter().enumerate() {
        if arg.ty.shared_handle() {
            writeln!(
                out,
                "{}\n  %v{i} = load ptr, ptr %field{i}\n  call void @chan.release(ptr %v{i})",
                field(i)
            )
            .unwrap();
        }
    }
    let owned = f.locals[..f.params]
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.ty.needs_release() && !arg.ty.shared_handle())
        .collect::<Vec<_>>();
    if !owned.is_empty() {
        // A fired one-shot has handed every owner to its worker. If stop
        // won the race the registration must release them instead.
        out.push_str("  %state = getelementptr i64, ptr %meta, i64 2\n  %status = load i64, ptr %state, align 8\n  %fired = icmp eq i64 %status, 9\n  br i1 %fired, label %done, label %release\nrelease:\n");
        for (i, local) in owned {
            let name = format!("%v{i}");
            writeln!(
                out,
                "{}\n  {name} = load {}, ptr %field{i}\n  {}",
                field(i),
                ty(local.ty),
                drop_value(local.ty, &name, i)
            )
            .unwrap();
        }
        out.push_str("  br label %done\ndone:\n");
    }
    out.push_str("  ret void\n}\n");
}
