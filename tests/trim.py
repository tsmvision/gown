"""Check Unicode trimming against scalar categories and inspect byte-exact output."""
from itertools import product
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


def check(directory, source, expected, counts):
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
            size = next(values, None)
            if size != len(want):
                raise SystemExit(f"{opt} input {i}: expected length {len(want)}, got {size}")
            got = bytes(next(values) for _ in range(size))
            if got != want:
                raise SystemExit(f"{opt} input {i}: expected {want!r}, got {got!r}")
        if next(values, None) is not None:
            raise SystemExit(f"{opt} unexpected extra output")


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
    print(f"TrimSpace O0/O2: {len(data)} strings, {len(space)} Unicode spaces, zero allocations")


if __name__ == "__main__":
    main()
