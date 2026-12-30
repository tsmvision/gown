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

// Deliberately collide with the private slices helper. This local function
// orders values in reverse and uses magnitudes other than one.
func ascending(a, b int) int {
    if a > b { return -17 }
    if a < b { return 29 }
    return 0
}

func sign(x int) int {
    if x < 0 { return -1 }
    if x > 0 { return 1 }
    return 0
}

func search(values &[]int, test func(int) bool) {
    println(s.IndexFunc(values, test))
    if s.ContainsFunc(values, test) { println(1) } else { println(0) }
}

func row(n int) []int {
""" + "\n".join(rows) + """
    return []int{}
}

func main() {
    keys := KEYS
    for i := 0; i < ROWS; i++ {
        values := row(i)
        for j := 0; j < ROWS; j++ {
            other := row(j)
            println(s.CompareFunc(values[:], other, ascending))
            if s.EqualFunc(values, other[:], func(x, y int) bool {
                return sign(x) == sign(y)
            }) { println(1) } else { println(0) }
            println(s.Compare(values, other))
            if s.Equal(values, other) { println(1) } else { println(0) }
        }
        search(values, func(n int) bool { return n > 0 })
        search(values[:], func(n int) bool { return n % 2 != 0 })
        if s.IsSortedFunc(values, ascending) { println(1) } else { println(0) }
        s.SortFunc(&mut values, ascending)
        view := values[:]
        if s.IsSortedFunc(view, ascending) { println(1) } else { println(0) }
        for k := 0; k < len(view); k++ { println(view[k]) }
        for j := 0; j < len(keys); j++ {
            at, found := s.BinarySearchFunc(view, keys[j], ascending)
            println(at)
            if found { println(1) } else { println(0) }
        }
        if len(view) > 0 {
            println(s.Min(view))
            println(s.Max(values))
            println(s.MinFunc(values, func(x, y int) int { return sign(x) - sign(y) }))
            println(s.MaxFunc(view, func(x, y int) int { return sign(x) - sign(y) }))
        }
        s.SortStableFunc(&mut values, func(x, y int) int { return sign(x) - sign(y) })
        for k := 0; k < len(values); k++ { println(values[k]) }
        s.Sort(&mut values)
        sortedView := values[:]
        if s.IsSorted(values) { println(1) } else { println(0) }
        for k := 0; k < len(values); k++ { println(values[k]) }
        for j := 0; j < len(keys); j++ {
            at, found := s.BinarySearch(sortedView, keys[j])
            println(at)
            if found { println(1) } else { println(0) }
            pos, hit := s.BinarySearchFunc(values, keys[j], func(x, y int) int {
                return sign(x) - sign(y)
            })
            println(pos)
            if hit { println(1) } else { println(0) }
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
            cursor = 0
            for row in ROWS:
                descending = sorted(row, reverse=True)
                expected = []
                for other in ROWS:
                    order = next((-17 if x > y else 29 for x, y in zip(row, other) if x != y),
                                 (len(row) > len(other)) - (len(row) < len(other)))
                    same_signs = len(row) == len(other) and all(
                        (x > 0) - (x < 0) == (y > 0) - (y < 0) for x, y in zip(row, other))
                    expected.extend([order, int(same_signs), (row > other) - (row < other),
                                     int(row == other)])
                for test in (lambda n: n > 0, lambda n: n % 2 != 0):
                    first = next((i for i, n in enumerate(row) if test(n)), -1)
                    expected.extend([first, int(any(map(test, row)))])
                expected.extend([int(list(row) == descending), 1, *descending])
                for key in KEYS:
                    expected.extend([sum(x > key for x in row), int(key in row)])
                def sign(value):
                    return (value > 0) - (value < 0)

                if descending:
                    expected.extend([min(descending), max(descending),
                                     min(descending, key=sign), max(descending, key=sign)])
                expected.extend(sorted(descending, key=sign))
                expected.extend([1, *row])
                ranks = [(x > 0) - (x < 0) for x in row]
                for key in KEYS:
                    rank = (key > 0) - (key < 0)
                    expected.extend([sum(x < key for x in row), int(key in row),
                                     sum(x < rank for x in ranks), int(rank in ranks)])
                actual = values[cursor:cursor + len(expected)]
                for i, (got, want) in enumerate(zip(actual, expected)):
                    assert got == want, (level, row, i, got, want)
                assert len(actual) == len(expected), (level, row, len(actual), len(expected))
                cursor += len(expected)
            assert cursor == len(values)
    print(f"binary search O0/O2: {len(ROWS)} sort round trips, {len(ROWS)} stable orderings, "
          f"{4 * sum(bool(row) for row in ROWS)} extrema, "
          f"{3 * len(ROWS) * len(KEYS)} searches by value, reverse order and sign, "
          f"{2 * len(ROWS)} predicate pairs, {len(ROWS)**2} pairwise comparisons")


if __name__ == "__main__":
    main()
