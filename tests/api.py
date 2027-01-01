"""Check every original API contract and execute all accepted cases."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
HANDLES = {
    # The default Scanner window reads both short files plus one EOF probe.
    # FirstLine still returns just the first token and closes its file once.
    "FirstLine": ("""
func first(path &string) {
    line, err := FirstLine(path)
    if err != nil { println(err); return }
    println(line)
}
func main() {
    first("lines")
    first("empty")
    first("crlf")
    first("tail")
    first("invalid")
    first("missing")
}
""", "close lines 14\nfirst\nclose empty 1\n\nclose crlf 6\nAb\nclose tail 5\ntail\n"
     "close invalid 2\ninvalid UTF-8 or NUL in line\nfile not found\n"),
    "DropBranch": ("""
func reverse() {
    a, ea := os.Open("lines")
    b, eb := os.Open("empty")
    if ea != nil { return }
    if eb != nil { return }
    defer b.Close()
    defer a.Close()
}
func main() {
    println(DropBranch("lines", true))
    println(DropBranch("tail", false))
    println(DropBranch("missing", true))
    println(DropBranch("missing", false))
    println(DropBranch("fail-close", true))
    println(DropBranch("fail-close", false))
    reverse()
}
""", "close lines 0\n<nil>\nclose tail 0\n<nil>\nfile not found\nfile not found\n"
     "close fail-close 0\nfile close failed\nclose fail-close 0\n<nil>\nclose lines 0\nclose empty 0\n"),
}
PASS = {
    "UserName": ("ctx := context.Background(); db := sql.OpenTest(testDriver); "
                 "found, ok := UserName(ctx, db, 7); if ok == nil { println(found) }; "
                 "missing, err := UserName(ctx, db, 8); "
                 "if err == sql.ErrNoRows { println(err); println(len(missing)) }",
                 "Jo\nsql: no rows\n0\n"),
    "Register": ('mux := http.NewServeMux(); Register(&mut mux); '
                 'code, kind, body := httptest.Serve(mux, "GET", "/users/42"); '
                 'println(code); println(kind); println(body); '
                 'next, ct, text := httptest.Serve(mux, "GET", "/users/135"); '
                 'println(next); println(ct); println(text); '
                 'miss, h, msg := httptest.Serve(mux, "POST", "/users/42"); println(miss)',
                 "200\ntext/plain\n42\n200\ntext/plain\n135\n404\n"),
    "ReadPartial": ("var r Sample; n, err := ReadPartial(&mut r); println(n); "
                    "if err == io.EOF { println(err) }; println(r.Calls)", "3\nEOF\n1\n"),
    "ReadOnlyStillOwned": ("n, size, err := Parse([]byte{52, 50}); "
                           "if err == nil { println(n); println(size) }", "42\n2\n"),
    "MapValue": ("println(MapValue())", "3\n"),
    "Snapshot": ("v := Snapshot(); println(len(v)); println(v[0]); println(v[1])", "2\n111\n107\n"),
    "ViewLastUse": ("println(ViewLastUse())", "2\n"),
    "TwoFields": ("println(Distinct())", "2\n"),
    "DeclaringStruct": ("println(Check())", "1\n"),
    "SortedIDs": ("ids := SortedIDs(); println(len(ids)); println(ids[0]); "
                  "println(ids[1]); println(ids[2])", "3\n2\n5\n7\n"),
}
FAIL = {
    "WriterEscape": "E207",
    "NextScan": "E201", "DeferredMove": "E206",
    "ImmutableOutput": "E102",
    "ViewAfterReset": "E201", "LocalEscape": "E205",
    "MoveReuse": "E204", "ConditionalMove": "E204", "AppendWhileBorrowed": "E201",
    "TwoMutable": "E201", "HeapInCore": "E302",
}


def run_core(case, source, program, exe):
    # Keep the original function and core profile. Only the host harness uses C.
    assert case["profile"] == "core"
    source.write_text(case["source"] +
                      '\nexport "C" func add_one(n uint32) uint32 { return AddOne(n) }\n')
    ir = subprocess.check_output([CLI, "emit-llvm", source, "--lib", "--profile", "core"],
                                 text=True, timeout=15)
    assert "define i32 @add_one(i32 " in ir and "[2 x i32]" in ir
    for declaration in ir.splitlines():
        if declaration.startswith("declare "):
            assert "@llvm." in declaration, declaration
    program.write_text(ir)
    harness = source.with_suffix(".c")
    harness.write_text("""#include <stdint.h>
extern uint32_t add_one(uint32_t);
int main(void) {
    return add_one(41) != 42 || add_one(UINT32_MAX) != 0 || add_one(0) != 1;
}
""")
    for opt in ("-O0", "-O2"):
        subprocess.run([CLANG, opt, "-Wno-override-module", harness, program, "-o", exe],
                       check=True, timeout=30)
        subprocess.run([exe], check=True, timeout=10)


def run_handles(case, source, program, exe):
    work = source.parent
    for name, data in {"lines": b"first\nsecond\n", "empty": b"", "crlf": b"Ab\r\nZ",
                       "tail": b"tail", "invalid": b"\xff", "fail-close": b""}.items():
        (work / name).write_bytes(data)
    harness, expected = HANDLES[case["id"]]
    source.write_text(case["source"].replace("package sample", "package main", 1) + harness)
    ir = subprocess.check_output([CLI, "emit-llvm", source], text=True, timeout=15)
    for symbol in ("fopen", "fclose", "fgetc"):
        ir = ir.replace(f"@{symbol}(", f"@probe_{symbol}(")
    program.write_text(ir)
    for opt in ("-O0", "-O2"):
        subprocess.run([CLANG, opt, "-Wno-override-module", program, ROOT / "tests/handle_probe.c",
                        "-o", exe], check=True, timeout=30)
        actual = subprocess.check_output([exe], cwd=work, text=True, timeout=10)
        assert actual == expected, (case["id"], opt, actual)


def run_load_user(case, source, program, exe):
    work = source.parent
    (work / "user.json").write_bytes(b'{"id":7,"name":"Jo"}')
    (work / "broken.json").write_bytes(b'{"name":"partial","id":')
    # The harness imports errors only to inspect the cause returned to callers.
    harness = """
func main() {
    user, err := LoadUser("user.json")
    if err != nil { println(err); return }
    println(user.ID)
    println(user.Name)
    bad, decode := LoadUser("broken.json")
    if decode != nil { println(decode) }
    println(len(bad.Name))
    missing, read := LoadUser("missing.json")
    if errors.Is(read, os.ErrNotExist) { println(read) }
    println(len(missing.Name))
}
"""
    source.write_text(case["source"].replace("package sample", 'package main\nimport "errors"', 1)
                      + harness)
    program.write_bytes(subprocess.check_output([CLI, "emit-llvm", source], timeout=15))
    expected = ("7\nJo\ndecode user: expected one signed JSON integer\n0\n"
                "read user: file not found\n0\n")
    for opt in ("-O0", "-O2"):
        subprocess.run([CLANG, opt, "-Wno-override-module", program, "-o", exe],
                       check=True, timeout=30)
        actual = subprocess.check_output([exe], cwd=work, text=True, timeout=10)
        assert actual == expected, (opt, actual)


def run():
    cases = json.loads((ROOT / "tests/contracts/go-api.json").read_text())["cases"]
    accepted = PASS.keys() | HANDLES.keys() | {"NoAlloc", "LoadUser"}
    seen = set()
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="contracts-") as tmp:
        source, program, exe = (Path(tmp) / name for name in ("sample.gown", "case.ll", "case"))
        for case in cases:
            name = case["id"]
            assert name not in seen and (name in accepted or name in FAIL), name
            seen.add(name)
            source.write_text(case["source"])
            for cmd in ("check", "emit-llvm"):
                result = subprocess.run([CLI, cmd, source, "--lib", "--profile", case["profile"]],
                                        capture_output=True, text=True, timeout=15)
                if name in accepted:
                    assert case["expect"] == "accept" and result.returncode == 0, result
                else:
                    diag = case["diagnostic"]
                    assert case["expect"] == "reject" and result.returncode == 1, result
                    assert not result.stdout and FAIL[name] in result.stderr, result
                    if name == "WriterEscape":
                        assert "response writer 'w'" in result.stderr and "remove 'go'" in result.stderr, result
                    if name == "ImmutableOutput":
                        assert "&mut n" in result.stderr, result
                    prefix = f"{source}:{diag['primary_line']}:"
                    assert result.stderr.startswith(prefix), result
                    col = int(result.stderr[len(prefix):].split(":")[0]) - 1
                    line = case["source"].splitlines()[diag["primary_line"] - 1]
                    start = line.index(diag["anchor"])
                    assert start <= col < start + len(diag["anchor"]), (name, line, result.stderr)
            if name == "NoAlloc":
                run_core(case, source, program, exe)
            elif name in HANDLES:
                run_handles(case, source, program, exe)
            elif name == "LoadUser":
                run_load_user(case, source, program, exe)
            elif name in PASS:
                # Keep the accepted function intact. Add an executable harness.
                body, expected = PASS[name]
                harness = ""
                package = "package main"
                if name == "Register":
                    package += '\nimport "net/http/httptest"'
                if name == "UserName":
                    harness = """
func testDriver(ctx &context.Context, query &string, id int64) (string, error) {
    if query != "SELECT name FROM users WHERE id = ?" { return "wrong query", nil }
    if id == 7 { return "Jo", nil }
    if id == 8 { return "", sql.ErrNoRows }
    return "wrong ID", nil
}
"""
                if name == "ReadPartial":
                    harness = """
type Sample struct { Calls int }
func (r &mut Sample) Read(p &mut []byte) (int, error) {
    r.Calls++
    p[0], p[1], p[2] = 97, 98, 99
    return 3, io.EOF
}
"""
                source.write_text(case["source"].replace("package sample", package, 1)
                                  + harness + "\nfunc main() { " + body + " }\n")
                program.write_bytes(subprocess.check_output([CLI, "emit-llvm", source], timeout=15))
                for opt in ("-O0", "-O2"):
                    subprocess.run([CLANG, opt, "-Wno-override-module", program, "-o", exe],
                                   check=True, timeout=30)
                    assert subprocess.check_output([exe], text=True, timeout=10) == expected, name
    assert seen == accepted | FAIL.keys() and accepted.isdisjoint(FAIL)
    print(f"API suite: {len(accepted)} executed O0/O2, {len(FAIL)} rejected at expected anchors, "
          f"{len(cases) - len(seen)} pending")


if __name__ == "__main__":
    run()
