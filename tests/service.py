"""Compare recorder and loopback, then exercise bounded HTTP failures."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLANG = os.environ.get("GOWN_CLANG", "clang")
EXT = ".exe" if os.name == "nt" else ""
LLVM = ROOT / "compiler/gownc/src/llvm"
STRESS = ROOT / "tests/data/net/service.gown"
EXPECTED = ("complete\ntruncated\n400\n400\n400\n431\n404\n500\nbad path\ncanceled\n"
            "42\ndraining\n200\n200\n0\n")
CASES = [
    (ROOT / "examples/service.gown", "200\ntext/plain\n42\n0\n"),
    (STRESS, EXPECTED),
]


def call(work, *cmd):
    return subprocess.check_output(cmd, cwd=work, timeout=35, encoding="utf-8",
                                   env=dict(os.environ, GOWN_WORKERS="1"))


def counted(cli, work):
    ir = call(work, cli, "emit-llvm", STRESS, "--tasks", "pool", "--allocator", "external")
    source = work / "service.ll"
    source.write_text(ir.replace("@main()", "@gown_test()"))
    network = work / "net.c"
    c = (LLVM / "net.c").read_text()
    assert c.count("*s = (Stream)") == c.count("return close_fd(") == 1
    network.write_text(c.replace("*s = (Stream)",
                                 "extern void http_probe_open(void); http_probe_open(); *s = (Stream)")
                       .replace("return close_fd(",
                                "extern void http_probe_close(void); http_probe_close(); return close_fd("))
    scheduler = work / "runtime.c"
    c = (LLVM / "scheduler/runtime.c").read_text()
    assert c.count("Task *task = calloc") == c.count("if (task->done) destroy(task);") == 1
    scheduler.write_text(c.replace("Task *task = calloc",
                                   "extern void http_probe_spawn(void); http_probe_spawn(); Task *task = calloc")
                         .replace("if (task->done) destroy(task);",
                                  "if (task->done) { extern void http_probe_finish(void); "
                                  "destroy(task); http_probe_finish(); }"))
    flags = ["-Xlinker", "legacy_stdio_definitions.lib", "-Xlinker", "ws2_32.lib"] if EXT else ["-pthread"]
    exe = work / ("counted" + EXT)
    for opt in ("-O0", "-O2"):
        call(work, CLANG, opt, "-Wno-override-module", source, scheduler, network,
             ROOT / "tests/http_probe.c", "-o", exe, *flags)
        got = call(work, exe)
        assert got == EXPECTED + "tasks=20 handles=42 closed=42 live=0\n", got


BAD = [
    ("s := http.NewServer(m); http.NewServer(m)", "E204"),
    ("s := http.NewServer(m); s.Serve(l); l.Close()", "E204"),
    ("v := &m; http.NewServer(m); http.NewServer(*v)", "E205"),
    ("http.Get(addr, 4)", "E102"),
    ("http.GetContext(addr, addr, addr)", "E102"),
]


def diagnostics(cli, work):
    source = work / "invalid-http.gown"
    output = work / ("unexpected" + EXT)
    for line, code in BAD:
        source.write_text('package main\nimport (\n"net"\n"net/http"\n)\n'
                          'func main(){var m http.ServeMux; var l net.Listener; addr:="x"\n'+line+'}\n')
        errors = []
        for action in ("check", "emit-llvm", "build", "run"):
            flags = ["-o", output] if action == "build" else []
            result = subprocess.run([cli, action, source, *flags], cwd=work, timeout=30,
                                    capture_output=True, encoding="utf-8",
                                    env=dict(os.environ, GOWN_CLANG=str(work / "missing")))
            assert result.returncode == 1 and not result.stdout and not output.exists(), result
            assert code in result.stderr and f"{source}:7:" in result.stderr, result
            errors.append(result.stderr)
        assert len(set(errors)) == 1


def run(cli, work):
    area = work / "http tests"
    area.mkdir()
    site = area / "site"
    site.mkdir()
    (site / "title.html").write_bytes(b"test")
    (site / "exact").write_bytes(b"x" * 65536)
    (site / "large").write_bytes(b"x" * 65537)
    (site / "malformed").write_bytes(b"\xc0\xaf")
    diagnostics(cli, area)
    for index, (source, expected) in enumerate(CASES):
        for tasks in ("pool", "native"):
            exe = area / f"{source.stem}-{index}-{tasks}{EXT}"
            call(area, cli, "build", source, "--tasks", tasks, "-o", exe)
            for _ in range(3):
                result = call(area, exe)
                assert result == expected, (source, tasks, result)
    counted(cli, area)
    print("HTTP: 12 loopback trials, 5 rejections, 20 tasks, 42 closes and 0 live allocations at O0/O2")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="http-") as folder:
        run(Path(sys.argv[1]).resolve(), Path(folder))
