"""Format without changing executable behavior and run ordinary Gown tests."""
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from installed import assert_test_pass

ROOT = Path(__file__).resolve().parents[1]


def call(cli, *args, reject=False, cwd=ROOT):
    command = [cli, *args]
    p = subprocess.run(command, cwd=cwd, capture_output=True, encoding="utf-8", timeout=60)
    if p.returncode != int(reject):
        raise AssertionError((command, p.returncode, p.stdout[:300], p.stderr))
    return p


def formatting(cli, work, native=True):
    project = work / "fmt project"
    shutil.copytree(ROOT / "examples/shop", project)
    main = project / "main.gown"
    raw = main.read_text().replace("func main() {", "func   main(){ // keep λ")
    raw = raw.replace("println(total()", 'println("a // b")\n println( total()')
    main.write_bytes(raw.replace("\n", "\r\n").encode())
    original = main.read_bytes()
    expected = call(cli, "emit-llvm", project).stdout
    if native:
        output = call(cli, "run", project).stdout
    assert str(main) in call(cli, "fmt", project, "--check", reject=True).stdout
    assert main.read_bytes() == original
    call(cli, "fmt", project)
    once = main.read_bytes()
    assert b"\r" not in once and "// keep λ".encode() in once and b'"a // b"' in once
    assert call(cli, "fmt", project).stdout == ""
    call(cli, "fmt", project, "--check")
    assert main.read_bytes() == once and call(cli, "emit-llvm", project).stdout == expected
    if native:
        assert call(cli, "run", project).stdout == output == "10\n20\n21\n30\n31\na // b\n42\n"
    # Parse every file before the first replacement.
    main.write_bytes(original)
    bad = project / "z_test.gown"
    bad.write_bytes(b"package main\nfunc broken(){\n")
    error = call(cli, "fmt", project, reject=True)
    assert f"{bad}:3:" in error.stderr and main.read_bytes() == original
    assert bad.read_bytes() == b"package main\nfunc broken(){\n"
    bad.write_bytes(b"package main\nfunc broken(){println(\xff)}\n")
    assert "E001" in call(cli, "fmt", bad, reject=True).stderr
    assert b"\xff" in bad.read_bytes() and main.read_bytes() == original
    call(cli, "fmt", main)
    assert main.read_bytes() == once


def bad_signatures(cli, work):
    sample = work / "invalid_test.gown"
    for params, body, code in [
        ("t &testing.T", "", "E102"),
        ("t &mut testing.T", "t.Check()", "E102"),
        ("t &mut testing.T", "b:=[]byte{1}; c:=b; println(len(b))", "E204"),
        ("t &mut testing.T", "go func(){t.Fail()}()", "E207"),
    ]:
        sample.write_text(f'package sample\nimport "testing"\nfunc TestBad({params}){{{body}}}\n')
        err = call(cli, "test", sample, reject=True)
        assert not err.stdout and code in err.stderr and f"{sample}:3:" in err.stderr, err
    for flags in [("--timeout", "0ms"), ("--timeout", "2"), ("--run",), ("--run", "x", "--run", "y")]:
        call(cli, "test", sample, *flags, reject=2 if len(flags) == 1 else 1)


def testing_modes(cli, work):
    local = work / "modes"
    local.mkdir()
    script = local / "modes_test.gown"
    shutil.copyfile(ROOT / "tests/stdlib/testing-modes_test.gown", script)
    for flags, short, verbose in [
        ((), False, False),
        (("-short",), True, False),
        (("-v",), False, True),
        (("-v=true", "--short=true"), True, True),
        (("-short", "-v", "-short=false", "-v=false"), False, False),
    ]:
        out = call(cli, "test", *flags, cwd=local).stdout
        modes = [line for line in out.splitlines() if line.startswith("mode ")]
        assert modes == ["mode short" if short else "mode full",
                         "mode verbose" if verbose else "mode quiet"], out
        assert ("=== RUN   TestModes" in out) == verbose, out
    assert "invalid boolean" in call(cli, "test", "-short=x", script, reject=2).stderr
    # Bundling testing removes its old placeholder from local source IDs.
    deps = work / "modules"
    deps.mkdir()
    (deps / "helper.gown").write_text("package helper\nfunc Broken() int { return true }\n")
    script.write_text('package modes\nimport "testing"\nimport "helper"\n'
                      'func TestDep(t &mut testing.T) { t.Check(helper.Broken() == 1) }\n')
    err = call(cli, "test", "-package-root", deps, script, reject=True).stderr
    assert "helper.gown:2:28:" in err and "E103" in err, err


def testing_helpers(cli, work):
    sample = ROOT / "tests/stdlib/testtb-modes_test.gown"
    quiet = call(cli, "test", "-run", "TestQuiet", sample)
    assert_test_pass(quiet.stdout, "command-line-arguments")
    show = call(cli, "test", "-v", "-run", "TestQuiet", sample)
    assert_test_pass(show.stdout, "command-line-arguments", cases=[("TestQuiet", "event start\nTestQuiet\n")])
    for flag in ("-v=true", "-v=false"):
        failed = call(cli, "test", flag, "-run", "TestFailure", sample, reject=True)
        assert not failed.stderr and f"{sample}:16:2: assertion failed" in failed.stdout, failed
        events = [s for s in failed.stdout.splitlines() if s.startswith("event ") or s == "TestFailure"]
        assert events == ["event start", "TestFailure", "event before", "event failure", "event after"], failed
    # Local mode normally forwards program output, but a quiet successful
    # test should still suppress its log.
    local = work / "helpers"
    local.mkdir()
    shutil.copyfile(sample, local / "helper_test.gown")
    assert_test_pass(call(cli, "test", "-run", "TestQuiet", cwd=local).stdout, "helpers", local=True)


def testing_attributes(cli):
    sample = ROOT / "tests/stdlib/testattr-modes_test.gown"
    quiet = call(cli, "test", "-run", "TestAttributes", sample)
    assert_test_pass(quiet.stdout, "command-line-arguments")
    verbose = call(cli, "test", "-run", "TestAttributes", "-v", sample)
    lines = "".join(f"=== ATTR  TestAttributes {k} {v}\n" for k, v in [
        ("platform", "mac OS"), ("π", "ok"), ("name", "tab\there"), ("", "")])
    assert_test_pass(verbose.stdout, "command-line-arguments", cases=[("TestAttributes", lines)])
    for switch in ("-v=true", "-v=false"):
        bad = call(cli, "test", "-run", "TestMalformed", switch, sample, reject=True)
        assert f"{sample}:21:2: assertion failed" in bad.stdout and not bad.stderr, bad
        assert bad.stdout.count("disallowed whitespace in attribute key ") == 5, bad
        assert bad.stdout.count("disallowed newline in attribute value ") == 2, bad
        assert r'"k\u3000ey"' in bad.stdout and r'"val\nue"' in bad.stdout, bad
        assert ("=== ATTR  TestMalformed π ok" in bad.stdout) == (switch == "-v=true"), bad


def helper_positions(cli, work):
    sample = ROOT / "tests/stdlib/testhelper-modes_test.gown"
    out = call(cli, "test", "-v", sample, reject=True)
    expected = [(38, 2), (24, 2), (16, 3), (51, 2), (55, 2), (60, 2), (65, 2)]
    positions = re.findall(re.escape(str(sample)) + r":(\d+):(\d+): assertion failed", out.stdout)
    assert [(int(line), int(col)) for line, col in positions] == expected, out
    assert not out.stderr and out.stdout.count("--- FAIL: ") == 7, out

    # The reported position belongs to the calling file even if the helper
    # lives in a separate package with an imported testing interface.
    dep = work / "tools.gown"
    dep.write_text('package tools\nimport "testing"\n'
                   'func Mark(h &mut testing.TB){ h.Helper(); h.Error("signal") }\n')
    source = work / "imported_test.gown"
    source.write_text('package client\nimport "testing"\nimport "tools"\n'
                      'func TestImported(t &mut testing.T){\n    tools.Mark(t)\n}\n')
    out = call(cli, "test", "-package", f"tools={dep}", source, reject=True)
    assert not out.stderr and f"{source}:5:5: assertion failed" in out.stdout, out


def test_exit(cli):
    sample = ROOT / "tests/stdlib/testexit-modes_test.gown"
    out = call(cli, "test", "-v", sample, reject=True)
    assert not out.stderr and "unreachable" not in out.stdout, out
    assert re.findall(r"^--- (\w+): (\w+) ", out.stdout, re.M) == [
        ("SKIP", "TestSkip"), ("SKIP", "TestNow"), ("FAIL", "TestFatal"),
        ("FAIL", "TestFailNow"), ("FAIL", "TestBoth"), ("PASS", "TestLater")
    ], out
    assert out.stdout.count("inner\nouter\ntest\n") == 2, out
    for line in (37, 43, 48):
        assert f"{sample}:{line}:2: assertion failed" in out.stdout, out
    for msg in ("optional", "signal", "buffered", "first", "second", "last"):
        assert out.stdout.count(f"\n{msg}\n") == 1, out
    for name in ("TestSkip", "TestNow", "TestLater"):
        quiet = call(cli, "test", "-run", name, sample)
        assert not quiet.stderr, quiet
        assert_test_pass(quiet.stdout, "command-line-arguments")


def test_format(cli):
    sample = ROOT / "tests/stdlib/testformat-modes_test.gown"
    out = call(cli, "test", "-v", sample, reject=True)
    assert not out.stderr and "unreachable" not in out.stdout, out
    assert re.findall(r"^--- (\w+): (\w+) ", out.stdout, re.M) == [
        ("PASS", "TestLog"), ("SKIP", "TestSkip"), ("FAIL", "TestError"), ("FAIL", "TestFatal")
    ], out
    assert "sample=ok 100%\nsample=pad 0008\n" in out.stdout, out
    assert "sample=absent 0x7f\n" in out.stdout, out
    assert "sample=fatal 00001001\ncleanup\n" in out.stdout, out
    assert f"{sample}:33:2: assertion failed" in out.stdout, out
    quiet = call(cli, "test", "-run", "TestError", sample, reject=True)
    assert quiet.stdout.startswith("sample=before +4\nsample=error -9\nsample=after 3\n"), quiet
    assert f"{sample}:27:2: assertion failed" in quiet.stdout, quiet
    assert_test_pass(call(cli, "test", "-run", "TestLog", sample).stdout, "command-line-arguments")


def test_cleanup(cli):
    sample = ROOT / "tests/stdlib/testcleanup-modes_test.gown"
    out = call(cli, "test", "-v", sample, reject=True)
    assert not out.stderr and "unreachable" not in out.stdout, out
    assert "body\ndefer\nthird\nsecond\nfirst\n--- PASS: TestPass " in out.stdout, out
    assert f"defer\nsecond\nfirst\n    {sample}:26:2: assertion failed" in out.stdout, out
    assert "defer\nsecond\nfirst\n--- SKIP: TestSkip " in out.stdout, out
    assert out.stdout.count("second\nfirst\n") == 3, out
    assert "=== RUN   TestLater\nlater\n--- PASS: TestLater " in out.stdout, out
    assert_test_pass(call(cli, "test", "-run", "TestPass", sample).stdout, "command-line-arguments")


def test_context(cli):
    sample = ROOT / "tests/stdlib/testcontext-modes_test.gown"
    out = call(cli, "test", "-v", sample, reject=True)
    assert not out.stderr and out.stdout.count("active\ndefer\ncanceled\n") == 4, out
    assert re.findall(r"^--- (\w+): (\w+) ", out.stdout, re.M) == [
        ("PASS", "TestPass"), ("FAIL", "TestFail"), ("SKIP", "TestSkip"), ("PASS", "TestLater")
    ], out
    assert f"{sample}:27:2: assertion failed" in out.stdout, out
    assert_test_pass(call(cli, "test", "-run", "TestSkip", sample).stdout, "command-line-arguments")


def run(cli, work):
    test_context(cli)
    test_cleanup(cli)
    test_format(cli)
    test_exit(cli)
    helper_positions(cli, work)
    testing_attributes(cli)
    testing_modes(cli, work)
    testing_helpers(cli, work)
    formatting(cli, work)
    bad_signatures(cli, work)
    asn1 = ROOT / "src/encoding/asn1"
    assert_test_pass(call(cli, "test", "-v", asn1).stdout, "asn1", cases=[("TestTagAndLength", "")])
    sample = ROOT / "examples/checks"
    assert_test_pass(call(cli, "test", sample).stdout, "checks")
    assert_test_pass(call(cli, "test", cwd=sample).stdout, "checks", local=True)
    assert_test_pass(call(cli, "test", "-v=false", ".", cwd=sample).stdout, "checks")
    assert_test_pass(call(cli, "test", "-v", sample).stdout, "checks",
                     cases=[("TestWorker", ""), ("TestCollection", "")])
    worker = call(cli, "test", sample / "check_test.gown", "-v", "--run", "TestWorker", "--tasks", "native")
    assert_test_pass(worker.stdout, "command-line-arguments", cases=[("TestWorker", "")])
    assert_test_pass(call(cli, "test", sample, "-run", "Unknown").stdout, "checks", empty=True)
    assert call(cli, "test", ROOT / "examples/hello.gown").stdout == "?   \tcommand-line-arguments\t[no test files]\n"
    bad = ROOT / "tests/data/testing/failures_test.gown"
    first = call(cli, "test", bad, "-run", "TestFirst", reject=True)
    assert not first.stderr and re.fullmatch(
        r"also failed\n--- FAIL: TestFirst \(\d+\.\d{2}s\)\n" + re.escape(f"    {bad}:6:5: assertion failed\n")
        + r"FAIL\nFAIL\tcommand-line-arguments\t\d+\.\d{3}s\nFAIL\n", first.stdout), first
    batch = call(cli, "test", "-v", bad, "--timeout", "500ms", reject=True)
    assert not batch.stderr and "--- FAIL: TestBlocked" in batch.stdout and "timed out after 500ms" in batch.stdout
    assert "--- PASS: TestLater" in batch.stdout and "Testskip" not in batch.stdout
    # A package main is checked normally but the selected test is the entry.
    app = work / "app"
    app.mkdir()
    (app / "main.gown").write_text('package main\nfunc main(){println(999)}\nfunc answer() int{return 42}\n')
    (app / "app_test.gown").write_text('package main\nimport tlib "testing"\n'
        'func TestMainCode(t &mut tlib.T){t.Check(answer()==42)}\n')
    assert_test_pass(call(cli, "test", "-v", app).stdout, "app", cases=[("TestMainCode", "")])
    # An empty selection must never hide an ownership violation.
    (app / "bad_test.gown").write_text('package main\nfunc unused(){a:=[]byte{1}; b:=a; println(a[0])}\n')
    error = call(cli, "test", "-run=Missing", app, reject=True)
    assert not error.stdout and "E204" in error.stderr, error
    print("Tools: stable formatting, unchanged output, worker and collection tests, selection, failure location and timeout")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="tooling ") as folder:
        run(Path(sys.argv[1]).resolve(), Path(folder))
