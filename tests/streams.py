"""Check stream bytes, access modes, error precedence and file ownership."""
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile

from memory import instrument
from installed import assert_test_pass

ROOT = Path(__file__).resolve().parents[1]
CLANG = os.environ.get("GOWN_CLANG", "clang")
EXT = ".exe" if os.name == "nt" else ""
INPUTS = (bytes(range(256)) * 257, "UTF-8 λ🙂\nline\r\n".encode(), b"")
FAULTS = {
    "normal": "4\n4\n",
    "short": "short write\n2\nshort write\n2\nshort write\n",
    "close": "file close failed\n4\nfile close failed\n4\n",
    "both": "file write failed\n2\nfile write failed\nfile close failed\n2\nfile write failed\n",
}


def call(work, *cmd, **settings):
    return subprocess.run(cmd, cwd=work, timeout=60, env=dict(os.environ, **settings),
                          stdout=subprocess.PIPE, encoding="utf-8", check=True).stdout


def files(cli, work):
    out = work / "output"
    out.mkdir()
    source = ROOT / "examples/copy-file.gown"
    exe = work / ("copy" + EXT)
    call(work, cli, "build", source, "-o", exe)
    assert call(work, exe) == "0\nfile not found\n"
    assert not list(out.iterdir())
    second = out / "second file.bin"
    for data in INPUTS:
        (work / "input file.bin").write_bytes(data)
        for command in [[cli, "run", source], [exe]]:
            assert call(work, *command) == f"{len(data)}\n{len(data)}\n"
            assert (out / "copy file.bin").read_bytes() == second.read_bytes() == data
            if os.name != "nt":
                assert second.stat().st_mode & 0o077 == 0
    sample = work / "permissions.gown"
    sample.write_text('''package main
import "os"
func main() {
    data := []byte{42}
    println(os.WriteFile("output/second file.bin", data, 512))
    println(os.WriteFile("absent/file", data, 384))
    f, err := os.Create("absent/file")
    println(err)
    _, writeErr := f.Write(data)
    println(writeErr)
}
''')
    assert call(work, cli, "run", sample) == (
        "invalid file permissions\nfile not found\nfile not found\nfile write failed\n")
    assert second.read_bytes() == b""


def open_errors(cli, work):
    case = ROOT / "tests/data/streams/open-errors.gown"
    ir = call(work, cli, "emit-llvm", case)
    assert ir.count("@fopen(") == 2
    module = work / "open-errors.ll"
    module.write_text(ir.replace("@fopen(", "@probe_open("), encoding="utf-8")
    flags = ["-Xlinker", "legacy_stdio_definitions.lib"] if EXT else []
    expected = "denied\ndenied\nexists\nexists\nmissing\nmissing\nfile read failed\n"
    for opt in ("-O0", "-O2"):
        exe = work / ("open-errors" + opt + EXT)
        call(work, CLANG, opt, "-Wno-override-module", module, case.with_suffix(".c"), "-o", exe, *flags)
        got = call(work, exe)
        assert got == expected, (opt, got)


def failures(cli, work):
    module = work / "writes.ll"
    exe = work / ("writes" + EXT)
    ir = call(work, cli, "emit-llvm", ROOT / "tests/data/streams/writes.gown")
    for symbol in ("fwrite", "fclose", "ferror"):
        ir = ir.replace(f"@{symbol}(", f"@probe_{symbol}(")
    module.write_text(ir.replace("@main()", "@gown_test()"), encoding="utf-8")
    flags = ["-Xlinker", "legacy_stdio_definitions.lib"] if EXT else []
    for opt in ("-O0", "-O2"):
        call(work, CLANG, opt, "-Wno-override-module", module, ROOT / "tests/write_probe.c", "-o", exe, *flags)
        for fault, want in FAULTS.items():
            result = call(work, exe, GOWN_TEST_FAULT=fault)
            assert result == want, (fault, opt, result)
            expected = b"A\0" if fault in ("short", "both") else b"A\0\xff\n"
            for file in ("first", "second", "third"):
                assert (work / file).read_bytes() == expected


def roundtrip(cli, work):
    source = ROOT / "tests/data/streams/roundtrip.gown"
    ir = instrument(call(work, cli, "emit-llvm", source, "--allocator", "external"))
    module = work / "roundtrip.ll"
    ir = ir.replace("@fopen(", "@roundtrip_open(").replace("@fclose(", "@roundtrip_close(")
    module.write_text(ir, encoding="utf-8")
    flags = ["-Xlinker", "legacy_stdio_definitions.lib"] if EXT else []
    payload = b"A\x00\xff\n" + bytes(range(256)) * 17
    target = work / "output/stream output.bin"
    for opt in ("-O0", "-O2"):
        exe = work / ("roundtrip" + opt + EXT)
        call(work, CLANG, opt, "-Wno-override-module", module, source.with_suffix(".c"),
             ROOT / "tests/memory.c", "-o", exe, *flags)
        for data, count, expected in ((payload, 0, "permission\n"),
                                      (payload[:2], 1, "truncated\n2\n"),
                                      (b"\0abc", 1, "expired\n"),
                                      (payload, 2, f"{len(payload)}\n"),
                                      (payload[:4], 2, "4\n")):
            (work / "output/stream input.bin").write_bytes(data)
            sentinel = b"unchanged" * 1000
            target.write_bytes(sentinel)
            got = call(work, exe, GOWN_EXPECT_OPEN=str(count))
            status, counts = got.rstrip("\n").rsplit("\n", 1)
            assert status + "\n" == expected, (opt, got)
            totals = re.fullmatch(r"acquired=(\d+) released=(\d+) resized=\d+", counts)
            assert totals and int(totals[1]) > 0 and totals[1] == totals[2], (opt, got)
            assert target.read_bytes() == (data if count == 2 else sentinel), (opt, got)


def rejection(cli, work):
    source = work / "invalid-write.gown"
    output = work / ("unexpected" + EXT)
    for line, code in CASES:
        source.write_text('package main\nimport ("io"; "os")\nfunc main(){\n'
                          ' f, err:=os.Create("never")\n data:=[]byte{42}\n '+line+'\n}\n')
        errors = []
        for action in ("check", "emit-llvm", "build", "run"):
            flags = ["-o", output] if action == "build" else []
            result = subprocess.run([cli, action, source, *flags], cwd=work, timeout=30,
                                    capture_output=True, encoding="utf-8",
                                    env=dict(os.environ, GOWN_CLANG=str(work / "missing")))
            assert result.returncode == 1 and not result.stdout and not output.exists(), result
            assert code in result.stderr and f"{source}:6:" in result.stderr, result
            errors.append(result.stderr)
        assert len(set(errors)) == 1 and not (work / "never").exists()


CASES = [
    ("f.Close(); f.Write(data)", "E204"),
    ("g := f; f.Write(data)", "E204"),
    ("defer f.Close(); f.Close()", "E206"),
    ("w := &mut f; f.Close(); w.Write(data)", "E201"),
    ("io.Copy(&mut f, &mut f)", "E201"),
    ("f.Write(9)", "E102"),
    ("m := data; os.WriteFile(\"out\",data,384)", "E204"),
]


def run(cli, work):
    area = work / "stream tests"
    area.mkdir()
    files(cli, area)
    open_errors(cli, area)
    roundtrip(cli, area)
    failures(cli, area)
    rejection(cli, area)
    paths = ROOT / "tests/data/streams/path_test.gown"
    assert_test_pass(call(area, cli, "test", "-v", paths), "command-line-arguments",
                     cases=[("TestPaths", "")])
    print("Streams: 3 byte-exact copies, path tests, 7 rejections, open and write errors, 3 closes per trial at O0/O2")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="streams-") as folder:
        run(Path(sys.argv[1]).resolve(), Path(folder))
