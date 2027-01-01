"""Native JSON conversion, typed errors and transactional replacement."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLANG = os.environ.get("GOWN_CLANG", "clang")
EXT = ".exe" if os.name == "nt" else ""
CONVERTER = ROOT / "examples/convert"
SHAPES = ROOT / "tests/data/json/shapes.gown"
RECORD = {"meta": {"id": 42, "text": "λ\n<&>\u2028\u2029"}, "codes": [-(2**63), 2**63-1],
          "labels": ["", "\b\f\n\r\t\\\""], "bytes": [0, 255, 128]}
ORIGINAL = {"meta": {"id": 12, "text": "keep"}, "codes": [8], "labels": ["old"], "bytes": [42]}
TABLE = {"z": {"id": 1, "text": "a"}, "aa": {"id": 0, "text": "last"}}


def wire(value):
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    for ch in "<>&\u2028\u2029":
        text = text.replace(ch, f"\\u{ord(ch):04x}")
    return text.encode()


def call(work, *cmd):
    return subprocess.check_output(cmd, cwd=work, timeout=60, encoding="utf-8")


def convert(cli, work):
    src, output = work / "input.json", work / "output.json"
    payload = {"profile": {"name": "λ", "id": 42}, "values": [1, 2], "tags": ["x"]}
    src.write_bytes(json.dumps(payload).encode())
    exe = work / ("convert" + EXT)
    call(work, cli, "build", CONVERTER, "-o", exe)
    for cmd in ([exe], [cli, "run", CONVERTER]):
        assert call(work, *cmd) == f"{len(wire(payload))}\n"
        assert output.read_bytes() == wire(payload)
    for body, kind, message in [
        (b'{"profile":{"id":0}}', 1, "missing JSON field"),
        (b'{"profile":{"name":3}}', 2, "invalid JSON object"),
    ]:
        src.write_bytes(body)
        result = call(work, exe)
        assert result == f"decode config: {message}\n{kind}\n$.profile.name\n", result
        assert output.read_bytes() == wire(payload)


def tag_keys(cli, work):
    # go1.0.1 TestStructTagObjectKey plus required-field diagnostics and rollback.
    key = "!#$%&()*+-./:<=>?@[]^_{|}~"
    row = {key: "Union Rags", "色は匂へど": "いろはにほへと", "text/html%": "brut", "𐐀٠𝟎": 42}
    old = {key: "keep", "色は匂へど": "", "text/html%": "", "𐐀٠𝟎": 0}
    exe = work / ("tagkeys" + EXT)
    source = ROOT / "tests/data/json/tagkeys.gown"
    for flag in ([], ["--debug"]):
        program = exe if not flag else work / ("tagkeys-debug" + EXT)
        call(work, cli, "build", source, *flag, "-o", program)
        for payload, output, result in [
            (wire(row), "", row),
            (json.dumps(row).encode(), "", row),
            (b"{}", f"1\n$.{key}\nmissing JSON field\n", old),
            (wire({key: 3}), f"2\n$.{key}\ninvalid JSON object\n", old),
            (wire({key: "new"}), "1\n$.色は匂へど\nmissing JSON field\n", old),
        ]:
            (work / "tags-in").write_bytes(payload)
            assert call(work, program) == output
            assert (work / "tags-out").read_bytes() == wire(result)


def round_trip(work, exe, counted=False):
    (work / "source").write_bytes(wire(RECORD))
    (work / "table").write_bytes(wire(TABLE))
    (work / "array").write_bytes(b"[1,2,3]")
    result = call(work, exe)
    assert result.partition("acquired=")[0] == "ok\nok\nok\n", result
    assert (work / "record").read_bytes() == wire(RECORD)
    assert (work / "fixed").read_bytes() == b"[1,2,3]"
    assert (work / "result").read_bytes() == wire(dict(sorted(TABLE.items())))
    (work / "source").write_bytes(wire(RECORD)[:-1])
    (work / "table").write_bytes(wire(TABLE)[:-2])
    (work / "array").write_bytes(b"[1,2]")
    result = call(work, exe)
    assert result.partition("acquired=")[0] == "3\n$\n3\n3\n$.*\n3\n2\n$\n2\n", result
    assert (work / "record").read_bytes() == wire(ORIGINAL)
    assert (work / "fixed").read_bytes() == b"[0,42,0]"
    assert (work / "result").read_bytes() == wire({"old": {"id": 0, "text": "keep"}})
    if counted:
        assert "acquired=" in result
        for i in range(len(wire(RECORD))):
            (work / "source").write_bytes(wire(RECORD)[:i])
            result = call(work, exe)
            assert result.startswith(("1\n", "2\n", "3\n")) and "acquired=" in result
            assert (work / "record").read_bytes() == wire(ORIGINAL)


def repeated_errors(cli, work):
    # Adapt TestUnmarshalRepeatedErrorAllocs from go1.27.5
    # src/encoding/json/v2_decode_test.go. Count guest allocations only.
    from memory import instrument

    ir = call(work, cli, "emit-llvm", SHAPES, "--allocator", "external")
    module = work / "repeated-errors.ll"
    module.write_text(instrument(ir), encoding="utf-8")
    flags = ["-Xlinker", "legacy_stdio_definitions.lib"] if EXT else []
    (work / "array").write_bytes(b"[1,2,3]")
    for opt in ("-O0", "-O2"):
        exe = work / ("repeated-errors" + opt + EXT)
        call(work, CLANG, opt, "-DGOWN_TEST_VOLUME", "-Wno-override-module", module,
             ROOT / "tests/memory.c", "-o", exe, *flags)
        for prefix in (b'{"' + b'a' * (32 << 10) + b'":[',
                       b'{"meta":{"text":"new","id":23},"codes":[1,2,'):
            counts = []
            for n in (1, 5000):
                raw = prefix + b",".join([b"1e999"] * n) + b"]}"
                (work / "source").write_bytes(raw)
                (work / "table").write_bytes(wire(TABLE))
                result = call(work, exe)
                fields = result.strip().splitlines()
                assert fields[0] in ("1", "2", "3") and fields[1].startswith("$"), result
                assert fields[2:5] == [fields[0], "ok", "ok"], result
                assert (work / "record").read_bytes() == wire(ORIGINAL)
                assert (work / "source").read_bytes() == raw
                assert fields[-2].startswith("requested=") and int(fields[-2].split("=")[1]) < 1 << 20, result
                counts.append(fields[-1].partition(" resized=")[0])
            assert counts[0] == counts[1], (opt, counts)


def check_rollback(cli, work):
    # The allocator harness asserts equal acquisitions and releases at exit.
    ir = call(work, cli, "emit-llvm", SHAPES, "--allocator", "external")
    assert not any("@"+symbol+"(" in ir for symbol in ("free", "calloc", "realloc"))
    module = work / "shapes.ll"
    module.write_text(ir.replace("@main()", "@gown_test()").replace("@llvm.trap()", "@count_trap()"))
    exe = work / "counted"
    for opt in ("-O0", "-O2"):
        call(work, CLANG, opt, "-Wno-override-module", module, ROOT / "tests/memory.c", "-o", exe)
        round_trip(work, exe, True)


BAD = [
    ("var t Entry; r:=&t; json.UnmarshalRequired(data,r)", "E203"),
    ("var t Entry; json.Unmarshal(data,&t)", "E102"),
    ("var t Entry; view:=&t.Meta; json.UnmarshalRequired(data,&mut t); println(view.Text)", "E201"),
    ("json.Unmarshal(data,&mut data)", "E201"),
    ("var m map[int]string; json.Marshal(m)", "E102"),
    ("var m map[string]int; b:=m; json.Marshal(m)", "E204"),
    ("var err error; var target int; errors.As(err,&mut target)", "E102"),
    ("var issue json.DecodeError; errors.As(nil,&issue)", "E102"),
    ("out:=&mut data[:]; json.Unmarshal(data,out)", "E102"),
    ("json.issue(\"missing|foo|bar\")", "E101"),
    ("var x []int; p:=&mut x; *p=[]int{3}", "E102"),
]


def diagnostics(cli, work):
    source = work / "invalid-json.gown"
    output = work / ("unexpected" + EXT)
    for line, code in BAD:
        source.write_text('package main\nimport("encoding/json";"errors")\n'
                          'type Meta struct{Text string}\ntype Entry struct{Meta Meta}\n'
                          'func main(){var data []byte; '+line+'}\n')
        errors = []
        for action in ("check", "emit-llvm", "build", "run"):
            flags = ["-o", output] if action == "build" else []
            result = subprocess.run([cli, action, source, *flags], cwd=work, timeout=30,
                                    capture_output=True, encoding="utf-8",
                                    env=dict(os.environ, GOWN_CLANG=str(work / "missing")))
            assert result.returncode == 1 and not result.stdout and not output.exists(), result
            assert code in result.stderr and f"{source}:5:" in result.stderr, result
            errors.append(result.stderr)
        assert len(set(errors)) == 1


def run(cli, work):
    area = work / "json tests"
    area.mkdir()
    convert(cli, area)
    tag_keys(cli, area)
    diagnostics(cli, area)
    program = area / ("json" + EXT)
    call(area, cli, "build", SHAPES, "-o", program)
    round_trip(area, program)
    repeated_errors(cli, area)
    print("Structured JSON: two packages, typed causes, nested records, fixed arrays, sorted maps and 11 rejections")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="structured-") as folder:
        command = Path(sys.argv[1]).resolve()
        run(command, Path(folder))
        check_rollback(command, Path(folder))
        print(f"JSON rollback O0/O2: {len(wire(RECORD))} truncated prefixes retained the old owner")
