"""Execute the supported subset of the independent API design suite."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
PASS = {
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
    accepted = PASS.keys() | {"NoAlloc", "LoadUser"}
    seen = set()
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="contracts-") as tmp:
        source, program, exe = (Path(tmp) / name for name in ("sample.gown", "case.ll", "case"))
        for case in cases:
            name = case["id"]
            if name not in accepted and name not in FAIL:
                continue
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
            elif name == "LoadUser":
                run_load_user(case, source, program, exe)
            elif name in PASS:
                # The original package has already passed unchanged. Supply only
                # an entry point and package name for the executable version.
                body, expected = PASS[name]
                source.write_text(case["source"].replace("package sample", "package main", 1)
                                  + "\nfunc main() { " + body + " }\n")
                program.write_bytes(subprocess.check_output([CLI, "emit-llvm", source], timeout=15))
                for opt in ("-O0", "-O2"):
                    subprocess.run([CLANG, opt, "-Wno-override-module", program, "-o", exe],
                                   check=True, timeout=30)
                    assert subprocess.check_output([exe], text=True, timeout=10) == expected, name
    assert seen == accepted | FAIL.keys()
    print(f"API subset: {len(accepted)} executed O0/O2, {len(FAIL)} rejected at expected anchors, "
          f"{len(cases) - len(seen)} pending")


if __name__ == "__main__":
    run()
