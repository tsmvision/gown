"""Compare static diagnostics and dynamic results on the same overlapping views."""
from itertools import combinations_with_replacement, product
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
FUNCTIONS = ("Index", "LastIndex", "Count", "Compare")
INPUTS = ("λxλ", "한한한", "a猫😀", "aaaa", b"\0\xff\0", b"aaaa",
          b"\xc2\x80\xff", b"\xe0\xa0\xc2\x80", b"\xf0\x90\x80A")


def cases(item):
    if isinstance(item, str):
        package = "strings"
        literal = json.dumps(item, ensure_ascii=False)
        data = item.encode()
        ends = [len(item[:i].encode()) for i in range(len(item) + 1)]
    else:
        package = "bytes"
        literal = "[]byte{" + ",".join(map(str, item)) + "}"
        data = item
        ends = range(len(data) + 1)
    intervals = list(combinations_with_replacement(ends, 2))
    rows = []
    for (a, b), (c, d) in product(intervals, repeat=2):
        s, p = data[a:b], data[c:d]
        # Surrogateescape counts each malformed byte separately.
        count = s.count(p) if p else 1 + len(s.decode("utf-8", errors="surrogateescape"))
        rows.append(((a, b, c, d), (s.find(p), s.rfind(p), count, (s > p) - (s < p))))
    return package, literal, rows


def static_checks(path, package, literal, rows):
    # Each difference is small. A zero sum of squares requires all four
    # operations on every pair to have a known, correct result.
    source = ["package main", f'import seq "{package}"', "func main() {",
              f"x := {literal}", "var diff int", "var total int"]
    first = len(source)
    for (a, b, c, d), values in rows:
        for name, want in zip(FUNCTIONS, values):
            source.append(f"diff = seq.{name}(x[{a}:{b}],x[{c}:{d}]) - ({want})")
            source.append("total = total + diff*diff")
    line = len(source) + 1
    source.extend(["println(1 / total)", "}"])
    path.write_text("\n".join(source), encoding="utf-8")
    errors = []
    for action in ("check", "emit-llvm"):
        run = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=30)
        expected = f"{path}:{line}:13: E107:"
        if run.returncode != 1 or run.stdout or not run.stderr.startswith(expected):
            raise SystemExit(f"{literal} {action} expected {expected}\n{run.stderr}")
        errors.append(run.stderr)
    assert errors[0] == errors[1], (literal, errors)
    # Perturb one term. The same program must now pass validation.
    source[first] += " + 1"
    path.write_text("\n".join(source), encoding="utf-8")
    subprocess.run([CLI, "check", path], check=True, timeout=30)


def main():
    header = ['package main', 'import (strings "strings"; bytes "bytes")']
    for package, typ in (("strings", "string"), ("bytes", "[]byte")):
        header.append(f"func probe{package}(x &{typ}, a,b,c,d int) {{")
        header.extend(f"println({package}.{name}(x[a:b],x[c:d]))" for name in FUNCTIONS)
        header.append("}")
    calls = ["func main() {"]
    expected = []
    batches = 0
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="sequences-") as tmp:
        path, ir, exe = [Path(tmp) / name for name in ("test.gown", "test.ll", "test")]
        for i, item in enumerate(INPUTS):
            package, literal, rows = cases(item)
            for j in range(0, len(rows), 25):
                static_checks(path, package, literal, rows[j:j + 25])
                batches += 1
            calls.append(f"v{i} := {literal}")
            for bounds, values in rows:
                calls.append(f"probe{package}(v{i},{','.join(map(str, bounds))})")
                expected.extend((item, bounds, name, v) for name, v in zip(FUNCTIONS, values))
        path.write_text("\n".join(header + calls + ["}"]), encoding="utf-8")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=45)
            values = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
            assert len(values) == len(expected), (level, len(values), len(expected))
            for actual, case in zip(values, expected):
                assert actual == case[-1], (level, case, actual)
    print(f"sequence results O0/O2: {len(expected)} static and dynamic results, "
          f"{batches} matching diagnostics and accepted controls")


if __name__ == "__main__":
    main()
