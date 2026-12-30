"""Check first-match and insertion positions against a linear search."""
from itertools import combinations_with_replacement
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
MIN, MAX = -(2**63), 2**63 - 1
VALUES = (MIN, -2, 0, 7, MAX)
KEYS = (MIN, MIN + 1, -3, -2, -1, 0, 1, 6, 7, 8, MAX - 1, MAX)
ROWS = [r for n in range(5) for r in combinations_with_replacement(VALUES, n)]
ROWS.extend([tuple(i // 3 - 40 for i in range(257)), (0,) * 256])


def literal(numbers):
    return "[]int{" + ", ".join("-9223372036854775807 - 1" if n == MIN else str(n)
                                for n in numbers) + "}"


def program():
    rows = [f"    if n == {i} {{ return {literal(row)} }}" for i, row in enumerate(ROWS)]
    return """package main
import s "slices"

func row(n int) []int {
""" + "\n".join(rows) + """
    return []int{}
}

func main() {
    keys := KEYS
    for i := 0; i < ROWS; i++ {
        values := row(i)
        view := values[:]
        for j := 0; j < len(keys); j++ {
            at, found := s.BinarySearch(view, keys[j])
            println(at)
            if found { println(1) } else { println(0) }
        }
    }
}
""".replace("KEYS", literal(KEYS)).replace("ROWS", str(len(ROWS)))


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="search-") as tmp:
        src, ir, exe = [Path(tmp) / name for name in ("search.gown", "search.ll", "search")]
        src.write_text(program(), encoding="utf-8")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", src], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           timeout=45, check=True)
            values = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
            assert len(values) == 2 * len(ROWS) * len(KEYS)
            for i, row in enumerate(ROWS):
                for j, key in enumerate(KEYS):
                    start = 2 * (i * len(KEYS) + j)
                    expected = [sum(x < key for x in row), int(key in row)]
                    actual = values[start:start + 2]
                    assert actual == expected, (level, row, key, actual, expected)
    print(f"binary search O0/O2: {len(ROWS) * len(KEYS)} insertion indices and presence flags passed")


if __name__ == "__main__":
    main()
