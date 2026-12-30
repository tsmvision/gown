"""Check Unicode trimming against scalar categories and inspect byte-exact output."""
from itertools import combinations_with_replacement, product
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unicodedata

from memory import instrument

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")


def separators():
    # Unicode separators plus TAB..CR and NEXT LINE. Python's default
    # strip also removes four extra C0 control characters.
    space = "".join(chr(n) for n in range(0x110000)
                    if unicodedata.category(chr(n)).startswith("Z") or 9 <= n <= 13 or n == 0x85)
    if len(space) != 25:
        raise SystemExit("review the Unicode White_Space set for this Python version")
    return space


def inputs(space):
    yield ""
    yield space
    yield space * 100
    yield "x" + space + "y"
    for left, right in product(space, repeat=2):
        yield left + right
        yield left + "λ " + right + "猫😀" + right
    for char in space:
        yield char + "x"
        yield "x" + char
    # Include adjacent non-space code points, format controls and C0 separators.
    neighbors = {chr(ord(c) + delta) for c in space for delta in (-1, 1)}
    neighbors.update("\x1c\x1d\x1e\x1f\u180e\u200b\u200c\u2060\ufeff")
    for char in sorted(neighbors.difference(space)):
        yield " " + char + " " + char + "\t"


def quote(text):
    escaped = text.translate(str.maketrans({"\\": "\\\\", '"': '\\"', "\n": "\\n",
                                             "\r": "\\r", "\t": "\\t"}))
    return '"' + escaped + '"'


def check(directory, source, expected, counts, capacity=None):
    src, ir, exe = (directory / filename for filename in ("trim.gown", "trim.ll", "trim"))
    src.write_text(source, encoding="utf-8")
    subprocess.run([CLI, "check", src], check=True, timeout=30)
    code = subprocess.check_output([CLI, "emit-llvm", src, "--allocator", "external"],
                                   timeout=30, text=True)
    ir.write_text(instrument(code))
    for opt in ("-O0", "-O2"):
        subprocess.run([CLANG, opt, "-Wno-override-module", ir, ROOT / "tests/memory.c", "-o", exe],
                       check=True, timeout=60)
        rows = subprocess.check_output([exe], text=True, timeout=20).splitlines()
        if rows[-1:] != [counts]:
            raise SystemExit(f"{opt} expected {counts}, got {rows[-1:]}")
        values = iter(map(int, rows[:-1]))
        for i, want in enumerate(expected):
            if capacity is not None:
                got = next(values, None)
                if got != capacity[i]:
                    raise SystemExit(f"{opt} input {i}: expected capacity {capacity[i]}, got {got}")
            size = next(values, None)
            if size != len(want):
                raise SystemExit(f"{opt} input {i}: expected length {len(want)}, got {size}")
            got = bytes(next(values) for _ in range(size))
            if got != want:
                raise SystemExit(f"{opt} input {i}: expected {want!r}, got {got!r}")
        if next(values, None) is not None:
            raise SystemExit(f"{opt} unexpected extra output")


def check_bytes(directory, data, space):
    encoded = [s.encode() for s in data]
    # One owner serves every input, including all possible two-byte values.
    # Its unused capacity makes the selected starting byte observable.
    capacity = max(map(len, encoded)) + 7
    calls = "\n".join(f"    literal(&mut scratch, {quote(s)})" for s in data)
    malformed = [bytes.fromhex(row) for row in (
        "20 e2 80", "e2 80 20", "c2 c2 85", "c0 a0", "e0 80 a0", "ed a0 80",
        "20 00 20", "80 c2 a0", "e2 80 80 80", "20 f0 80 80 80 20", "ff 20 ff",
        "e2 80 80 c2 80 20", "c2 a0 80 c2 a0", "e3 80 80 ff e3 80 80",
    )]
    for raw in malformed:
        calls += "\n" + "\n".join(f"    scratch[{i}] = {value}" for i, value in enumerate(raw))
        calls += f"\n    probe(scratch[:{len(raw)}])"
    source = """package main
import b "bytes"

func probe(data &[]byte) {
    result := b.TrimSpace(data)
    println(cap(result))
    println(len(result))
    for _, x := range result { println(x) }
}

func literal(dst &mut []byte, text &string) {
    n := copy(dst, text)
    probe(dst[:n])
}

func main() {
    scratch := make([]byte, CAPACITY)
CALLS
    for a := 0; a < 256; a++ {
        scratch[0] = a
        for c := 0; c < 256; c++ {
            scratch[1] = c
            probe(scratch[:2])
        }
    }
}
""".replace("CAPACITY", str(capacity)).replace("CALLS", calls)
    cases = encoded + malformed + [bytes(pair) for pair in product(range(256), repeat=2)]
    expected, caps = zip(*(trimmed(raw, space, capacity) for raw in cases))
    check(directory, source, expected, "acquired=1 released=1 resized=0", caps)
    return len(cases)


def trimmed(raw, space, capacity):
    text = raw.decode("utf-8", "surrogateescape")
    left = text.lstrip(space)
    removed = len(raw) - len(left.encode("utf-8", "surrogateescape"))
    return left.rstrip(space).encode("utf-8", "surrogateescape"), capacity - removed


def check_static(path, raw, lines):
    # All differences are small enough that the sum cannot wrap.
    line = len(lines) + 1
    lines.extend(["println(1 / total)", "}"])
    path.write_text("\n".join(lines))
    reports = []
    for action in ("check", "emit-llvm"):
        result = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=20)
        if (result.returncode != 1 or result.stdout or
                not result.stderr.startswith(f"{path}:{line}:13: E107: integer division by zero")):
            raise SystemExit(f"{action} failed to prove trimmed windows of {raw!r}\n{result.stderr}")
        reports.append(result.stderr)
    if reports[0] != reports[1]:
        raise SystemExit(f"trimming diagnostics differ for {raw!r}")
    lines[-2] = "println(1 / (total + 1))"
    path.write_text("\n".join(lines))
    subprocess.run([CLI, "check", path], check=True, timeout=20)


def sparse_windows(directory, space):
    patterns = [c.encode() + b"\0" + c.encode() for c in space]
    patterns.extend([b"\xe2\x80\x80\xff \x00", b"\x20\xc2\x00\x80\xc2\xa0",
                     b"\x1c \0\x1f", b"\xe0\x80\xa0\x09", b"\xf0\x9f\x98\x83 \0"])
    header = ["package main", 'import b "bytes"']
    source = [*header, "func show(x &[]byte, a,z int) {", "outer := x[1:len(x)-1]",
              "v := b.TrimSpace(outer[a:z])", "println(cap(v))", "println(len(v))",
              "for _, n := range v { println(n) }", "}", "func main() {"]
    caps, expected = [], []
    for case, raw in enumerate(patterns):
        key = f"data{case}"
        # The outer view excludes a space and a tab. Keep NUL implicit.
        buf = b" " + raw + b"\t"
        capacity = len(buf) + 4
        setup = [f"{key} := make([]byte,{len(buf)},{capacity})"]
        setup.extend(f"{key}[{i}] = {v}" for i, v in enumerate(buf) if v)
        source.extend(setup)
        fixed = [*header, "func main() {", *setup, f"outer := {key}[1:{len(buf)-1}]",
                 "var diff int", "var total int"]
        for i, (a, z) in enumerate(combinations_with_replacement(range(len(raw) + 1), 2)):
            source.append(f"show({key},{a},{z})")
            local = f"v{i}"
            fixed.append(f"{local} := b.TrimSpace(outer[{a}:{z}])")
            final, cap = trimmed(raw[a:z], space, capacity - 1 - a)
            caps.append(cap)
            expected.append(final)
            checks = [(f"cap({local})", cap), (f"len({local})", len(final))]
            checks.extend((f"{local}[{j}]", x) for j, x in enumerate(final))
            for expr, want in checks:
                fixed.extend([f"diff = {expr} - ({want})", "total = total + diff*diff"])
        check_static(directory / "window.gown", raw, fixed)
    source.append("}")
    n = len(patterns)
    check(directory, "\n".join(source), expected, f"acquired={n} released={n} resized=0", caps)
    outputs = 2 * len(expected) + sum(map(len, expected))
    print(f"Sparse trim O0/O2: {len(expected)} windows, {outputs} results, {n} diagnostics and controls")


def main():
    space = separators()
    data = list(inputs(space))
    calls = "\n".join(f"    probe({quote(item)})" for item in data)
    source = """package main
import t "strings"

func probe(text &string) {
    result := t.TrimSpace(text)
    println(len(result))
    for i := 0; i < len(result); i++ { println(result[i]) }
}

func main() {
""" + calls + "\n}\n"
    expected = [item.strip(space).encode() for item in data]
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="trim-") as tmp:
        check(Path(tmp), source, expected, "acquired=0 released=0 resized=0")
        byte_count = check_bytes(Path(tmp), data, space)
        sparse_windows(Path(tmp), space)
    print(f"TrimSpace O0/O2: {len(data)} strings, {len(space)} Unicode spaces, zero allocations, "
          f"{byte_count} byte buffers with one reusable owner")


if __name__ == "__main__":
    main()
