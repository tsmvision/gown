"""Exercise the native CLI on Windows, Linux and macOS with the same sources."""

import os
from pathlib import Path
import platform
import signal
import subprocess
import tempfile

from smoke import FAIL, PASS

ROOT = Path(__file__).resolve().parents[1]
EXT = ".exe" if os.name == "nt" else ""
CLI = ROOT / "target" / "debug" / f"gown{EXT}"
PROGRAMS = ("hello", "counter", "borrowing", "buffers", "append-word", "string-clone",
            "json", "read-file", "channels", "worker", "channel-transfer", "select", "cancel", "defer", "wait-group", "closure")
ERRORS = ("moved", "view", "escape", "bounds", "binary-append-loan", "append-length-limit",
          "channel-closed", "channel-direction", "writer-escape", "channel-moved", "channel-loan",
          "select-default", "select-moved", "select-closed", "cancel-move", "cancel-close",
          "defer-owner", "defer-loan", "defer-nested", "group-writer", "group-copy", "capture-owner", "capture-borrow")


def invoke(*args, cwd=ROOT, reject=False, **settings):
    result = subprocess.run(args, cwd=cwd, env=dict(os.environ, **settings), text=True,
                            encoding="utf-8", capture_output=True, timeout=90)
    if result.returncode != int(reject):
        raise SystemExit(f"{args}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result


def expect(label, got, expected):
    if got != expected:
        raise SystemExit(f"{label}: expected {expected!r}, got {got!r}")


def check_programs(work):
    for name in PROGRAMS:
        source = f"examples/{name}.gown"
        expect(source, invoke(CLI, "check", source).stdout, "")
        ir = invoke(CLI, "emit-llvm", source).stdout
        if "define i32 @main()" not in ir:
            raise SystemExit(f"{source}: missing LLVM entry point")
        expect(name, invoke(CLI, "run", source).stdout, PASS[source])
        output = work / f"native {name}{EXT}"
        built = invoke(CLI, "build", source, "-o", output)
        expect("explicit output", Path(built.stdout.strip()), output)
        expect(output, invoke(output).stdout, PASS[source])
    entry = "examples/local/main.gown"
    args = ["--package", "demo/counter=examples/local/counter.gown",
            "--package", "demo/math=examples/local/math.gown"]
    expect(entry, invoke(CLI, "run", entry, *args).stdout, "42\n")

    # Exercise default naming in an isolated working directory, including
    # dotted stems and paths with spaces. A second build must preserve it.
    source = work / "hello world.v1.gown"
    hello = (ROOT / "examples/hello.gown").read_text(encoding="utf-8")
    source.write_bytes(hello.replace("\n", "\r\n").encode("utf-8"))
    output = Path("build") / f"hello world.v1{EXT}"
    built = invoke(CLI, "build", source, cwd=work)
    expect("default output", Path(built.stdout.strip()), output)
    exe = work / output
    first = exe.read_bytes()
    invoke(CLI, "build", ROOT / "examples/counter.gown", "-o", output, cwd=work, reject=True)
    if exe.read_bytes() != first:
        raise SystemExit("a rejected build overwrote an existing executable")
    expect(output, invoke(exe, cwd=work).stdout, PASS["examples/hello.gown"])


def check_workers(work):
    for name in ("select-workers", "select-owners", "deadlines"):
        source = f"tests/pass/{name}.gown"
        exe = work / f"{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        for trial in range(4):
            expect(f"{name} {trial}", invoke(exe, cwd=work).stdout, PASS[source])
    generic = "tests/pass/group-generic.gown"
    expect(generic, invoke(CLI, "run", generic).stdout, PASS[generic])
    loops = "tests/pass/defer-loop.gown"
    expect(loops, invoke(CLI, "run", loops).stdout, PASS[loops])
    payloads = "tests/pass/channel-payloads.gown"
    expect(payloads, invoke(CLI, "run", payloads).stdout, PASS[payloads])
    source = "tests/pass/channel-workers.gown"
    exe = work / f"producers{EXT}"
    invoke(CLI, "build", source, "-o", exe)
    for trial in range(8):
        expect(f"concurrent producers {trial}", invoke(exe, cwd=work).stdout, PASS[source])

    # The first receive observes closure by a different task. The compiler
    # cannot know that this receive always returns the synthetic zero.
    traps = {0xC000001D, 0x80000003} if EXT else {-signal.SIGILL, -signal.SIGTRAP}
    for name, action in (("send", "ch <- 1"), ("close", "close(ch)"),
                         ("select", "select { case ch <- 1: default: }")):
        source = work / f"closed-{name}.gown"
        source.write_text("package main\nfunc stop(out chan<- int) { close(out) }\n"
                          "func main() { ch := make(chan int, 1); go stop(ch); <-ch; "
                          + action + " }\n", encoding="utf-8")
        exe = work / f"closed-{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        failed = subprocess.run([exe], cwd=work, capture_output=True, timeout=10)
        code = failed.returncode & 0xFFFFFFFF if EXT else failed.returncode
        if code not in traps:
            raise SystemExit(f"{name} after concurrent close: expected a trap, got {code}")

    for name, action in (("send", "ch <- 1"), ("receive", "<-ch"),
                         ("select", "select { case <-ch: case ch <- 1: }"),
                         ("empty", "select {}")):
        source = work / f"nil-{name}.gown"
        source.write_text("package main\nfunc main() { var ch chan int; " + action + " }\n",
                          encoding="utf-8")
        exe = work / f"nil-{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        try:
            result = subprocess.run([exe], cwd=work, capture_output=True, timeout=0.5)
        except subprocess.TimeoutExpired:
            continue
        raise SystemExit(f"nil channel {name} returned early: {result}")


def check_errors(work):
    for name in ERRORS:
        path = f"tests/fail/{name}.gown"
        line, code = FAIL[name]
        output = work / f"invalid-{name}{EXT}"
        first = None
        for action in ("check", "emit-llvm", "build", "run"):
            args = ["-o", output] if action == "build" else []
            result = invoke(CLI, action, path, *args, reject=True,
                            GOWN_CLANG=str(work / f"missing-clang{EXT}"))
            if (result.stdout or output.exists() or not result.stderr.startswith(f"{path}:{line}:")
                    or f": {code}:" not in result.stderr or "^" not in result.stderr):
                raise SystemExit(f"{action} {name}: expected {code} at line {line}, got {result}")
            if first is None:
                first = result.stderr
            expect(f"{action} {name}", result.stderr, first)


def main():
    target = ROOT / "target"
    tmp = target / "tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    os.environ.update(TMPDIR=str(tmp), TMP=str(tmp), TEMP=str(tmp),
                      CARGO_HOME=str(target / "cargo-home"), CARGO_TARGET_DIR=str(target),
                      CLANG_MODULE_CACHE_PATH=str(target / "clang-cache"))
    print(f"Desktop: {platform.system()} {platform.machine()}", flush=True)
    for tool in ("rustc", "cargo", os.getenv("GOWN_CLANG", "clang")):
        subprocess.run([tool, "--version"], cwd=ROOT, check=True, timeout=30)
    for action in ("build", "test"):
        subprocess.run(["cargo", action, "--workspace", "--locked", "--offline"],
                       cwd=ROOT, check=True, timeout=900)
    with tempfile.TemporaryDirectory(prefix="gown desktop ", dir=tmp) as folder:
        work = Path(folder)
        check_programs(work)
        check_workers(work)
        check_errors(work)
    print(f"Desktop passed: {len(PROGRAMS)} run/build pairs, local imports, default output, "
          f"overwrite protection, {len(ERRORS)} rejections across all four commands, "
          "8 producer trials, 8 select trials, 4 timer trials, 3 concurrent close traps, 4 blocked operations")


if __name__ == "__main__":
    main()
