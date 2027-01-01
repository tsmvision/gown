"""Format without changing executable behavior and run ordinary Gown tests."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def call(cli, *args, reject=False):
    command = [cli, *args]
    p = subprocess.run(command, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=60)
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


def run(cli, work):
    formatting(cli, work)
    bad_signatures(cli, work)
    asn1 = ROOT / "src/encoding/asn1"
    assert call(cli, "test", asn1).stdout == "PASS TestTagAndLength\n"
    sample = ROOT / "examples/checks"
    assert call(cli, "test", sample).stdout == "PASS TestWorker\nPASS TestCollection\n"
    worker = call(cli, "test", sample / "check_test.gown", "--run", "TestWorker", "--tasks", "native")
    assert worker.stdout == "PASS TestWorker\n"
    assert "no matching tests" in call(cli, "test", sample, "-run", "Unknown", reject=True).stderr
    bad = ROOT / "tests/data/testing/failures_test.gown"
    first = call(cli, "test", bad, "-run", "TestFirst", reject=True)
    assert "also failed" in first.stdout and f"FAIL TestFirst {bad}:6:5:" in first.stderr, first
    batch = call(cli, "test", bad, "--timeout", "500ms", reject=True)
    assert "FAIL TestBlocked" in batch.stderr and "timed out after 500ms" in batch.stderr
    assert "PASS TestLater" in batch.stdout and "Testskip" not in batch.stdout
    # A package main is checked normally but the selected test is the entry.
    app = work / "app"
    app.mkdir()
    (app / "main.gown").write_text('package main\nfunc main(){println(999)}\nfunc answer() int{return 42}\n')
    (app / "app_test.gown").write_text('package main\nimport tlib "testing"\n'
        'func TestMainCode(t &mut tlib.T){t.Check(answer()==42)}\n')
    assert call(cli, "test", app).stdout == "PASS TestMainCode\n"
    print("Tools: stable formatting, unchanged output, worker and collection tests, selection, failure location and timeout")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="tooling ") as folder:
        run(Path(sys.argv[1]).resolve(), Path(folder))
