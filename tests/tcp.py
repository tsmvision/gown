"""Ephemeral loopback only. No service or network access is required."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLANG = os.environ.get("GOWN_CLANG", "clang")
EXT = ".exe" if os.name == "nt" else ""
LLVM = ROOT / "compiler/gownc/src/llvm"
LARGE = ROOT / "tests/data/net/large.gown"
LARGE_OUT = "131089\n131089\n"
CLOSE = ROOT / "tests/data/net/close.gown"
CASES = [
    (ROOT / "examples/tcp.gown", "4\n0\n42\n255\n10\n4\nclosed\n"),
    (ROOT / "tests/data/net/deadlines.gown",
     "accept deadline\naccept canceled\ndial canceled\nwrite deadline\nwrite canceled\n"
     "read deadline\nread canceled\neof\nbad network\nbad port\n"),
    (LARGE, LARGE_OUT),
    (CLOSE, "ok\n"),
]


def call(work, *cmd):
    return subprocess.check_output(cmd, cwd=work, timeout=35, encoding="utf-8",
                                   env=dict(os.environ, GOWN_WORKERS="1"))


def counted(cli, work):
    adapter = work / "net.c"
    c = (LLVM / "net.c").read_text()
    # Force small writes as well as short reads, with no timing dependence.
    assert "left > 65536 ? 65536" in c
    c = c.replace("left > 65536 ? 65536", "left > 73 ? 73")
    hook = "*s = (Stream){(uint64_t)fd + 1, 0, 0};"
    assert c.count(hook) == 1 and c.count("gown_net_close(") == 1
    c = c.replace(hook, hook + " extern void probe_open(uint64_t); probe_open(s->encoded);")
    adapter.write_text(c.replace("gown_net_close(", "real_net_close("))
    flags = ["-Xlinker", "legacy_stdio_definitions.lib", "-Xlinker", "ws2_32.lib"] if EXT else ["-pthread"]
    exe = work / ("counted" + EXT)
    for fixture, output, expected in [(LARGE, LARGE_OUT, 3), (CLOSE, "ok\n", 49)]:
        ir = call(work, cli, "emit-llvm", fixture, "--tasks", "pool")
        assert "call i32 @gown_task_try_pause()" in ir
        if fixture == LARGE:
            assert "call void @gown_task_submit(ptr @task.entry.send, ptr %p, i32 0)" in ir
        source = work / f"{fixture.stem}.ll"
        source.write_text(ir.replace("@main()", "@gown_test()"))
        for opt in ("-O0", "-O2"):
            call(work, CLANG, opt, "-Wno-override-module", source, LLVM / "scheduler/runtime.c",
                 adapter, ROOT / "tests/net_probe.c", "-o", exe, *flags)
            got = call(work, exe)
            assert got == output + f"opens={expected} closes={expected}\n", got


BAD = [
    ("go consume(c); c.Close()", "E204"),
    ("c.Close(); c.Close()", "E204"),
    ("ref:=&mut c; c.Close(); ref.Write(p)", "E201"),
    ("c.Close(); c.Read(&mut p)", "E204"),
    ("defer c.Close(); go consume(c)", "E206"),
    ("if len(p) > 0 { defer c.Close() }", "E206"),
    ("ref:=&mut c; go consume(c); ref.Write(p)", "E201"),
    ("view:=&p; c.Read(&mut p); println(len(view))", "E201"),
    ("pview:=&mut p; c.Write(p); pview[0]=1", "E201"),
    ("r:=&c; r.Write(p)", "E203"),
    ("go func(){c.Read(&mut p)}(); println(len(p))", "E204"),
    ("var l net.Listener; l.Close(); l.Accept()", "E204"),
]


def diagnostics(cli, work):
    source = work / "invalid-net.gown"
    output = work / ("unexpected" + EXT)
    for line, code in BAD:
        source.write_text('package main\nimport "net"\nfunc consume(c net.Conn){}\n'
                          'func main(){var c net.Conn; p:=[]byte{42}\n'+line+'}\n')
        errors = []
        for action in ("check", "emit-llvm", "build", "run"):
            flags = ["-o", output] if action == "build" else []
            result = subprocess.run([cli, action, source, *flags], cwd=work, timeout=30,
                                    capture_output=True, encoding="utf-8",
                                    env=dict(os.environ, GOWN_CLANG=str(work / "missing")))
            assert result.returncode == 1 and not result.stdout and not output.exists(), result
            assert code in result.stderr and f"{source}:5:" in result.stderr, result
            if code == "E204":
                assert "ownership of" in result.stderr
                if "l.Close" in line:
                    assert "TCP listener" in result.stderr
                elif "consume" in line or "c.Close()" in line:
                    assert "TCP connection" in result.stderr
            errors.append(result.stderr)
        assert len(set(errors)) == 1


def run(cli, work):
    area = work / "tcp tests"
    area.mkdir()
    diagnostics(cli, area)
    for source, expected in CASES:
        for tasks in ("pool", "native"):
            exe = area / (source.stem + "-" + tasks + EXT)
            call(area, cli, "build", source, "--tasks", tasks, "-o", exe)
            for _ in range(3):
                result = call(area, exe)
                assert result == expected, (source, tasks, result)
    counted(cli, area)
    print("TCP: 24 loopback trials, deadlines, cancellation, EOF, 12 rejections, 3 and 49 closes at O0/O2")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="tcp-") as folder:
        run(Path(sys.argv[1]).resolve(), Path(folder))
