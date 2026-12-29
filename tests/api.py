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
    "TwoFields": ("println(Distinct())", "2\n"),
    "DeclaringStruct": ("println(Check())", "1\n"),
    "SortedIDs": ("ids := SortedIDs(); println(len(ids)); println(ids[0]); "
                  "println(ids[1]); println(ids[2])", "3\n2\n5\n7\n"),
}
FAIL = {
    "MoveReuse": "E204", "ConditionalMove": "E204", "AppendWhileBorrowed": "E201",
    "TwoMutable": "E201", "HeapInCore": "E302",
}


def run():
    cases = json.loads((ROOT / "tests/contracts/go-api.json").read_text())["cases"]
    seen = set()
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="contracts-") as tmp:
        source, program, exe = (Path(tmp) / name for name in ("sample.gown", "case.ll", "case"))
        for case in cases:
            name = case["id"]
            if name not in PASS and name not in FAIL:
                continue
            seen.add(name)
            source.write_text(case["source"])
            for cmd in ("check", "emit-llvm"):
                result = subprocess.run([CLI, cmd, source, "--lib", "--profile", case["profile"]],
                                        capture_output=True, text=True, timeout=15)
                if name in PASS:
                    assert case["expect"] == "accept" and result.returncode == 0, result
                else:
                    diag = case["diagnostic"]
                    assert case["expect"] == "reject" and result.returncode == 1, result
                    assert not result.stdout and FAIL[name] in result.stderr, result
                    prefix = f"{source}:{diag['primary_line']}:"
                    assert result.stderr.startswith(prefix), result
                    col = int(result.stderr[len(prefix):].split(":")[0]) - 1
                    line = case["source"].splitlines()[diag["primary_line"] - 1]
                    start = line.index(diag["anchor"])
                    assert start <= col < start + len(diag["anchor"]), (name, line, result.stderr)
            if name in PASS:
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
    assert seen == PASS.keys() | FAIL.keys()
    print(f"API subset: {len(PASS)} executed O0/O2, {len(FAIL)} rejected at expected anchors, "
          f"{len(cases) - len(seen)} pending")


if __name__ == "__main__":
    run()
