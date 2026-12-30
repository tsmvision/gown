"""Compare Gown's byte operations against independent binary strings."""
from itertools import combinations_with_replacement, product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
# Include overlap, interior zeroes, high bytes and a longer near miss.
DATA = [bytes(seq) for n in range(4) for seq in product((0, 128, 255), repeat=n)]
DATA.extend([b"aaaaab", b"aaab", bytes(range(256)), b"\xfe\xff"])
# Valid extremes, overlong encodings, surrogates, bad continuation bytes,
# a truncated sequence, resynchronization and binary overlap.
DATA.extend(bytes.fromhex(row) for row in (
    "c2 80", "df bf", "e0 a0 80", "ed 9f bf", "ee 80 80", "ef bf bf",
    "f0 90 80 80", "f4 8f bf bf", "c1 bf", "e0 9f bf", "ed a0 80",
    "f0 8f bf bf", "f4 90 80 80", "f5 80 80 80", "f0 90 80", "f0 90 80 41",
    "e0 a0 c2 80", "f0 c2 80 00", "61 61", "ce bb e7 8c ab f0 9f 98 80",
))


def program():
    literals = []
    for i, data in enumerate(DATA):
        values = ", ".join(map(str, data))
        literals.append(f"    if i == {i} {{ return []byte{{{values}}} }}")
    return """package main
import b "bytes"

func sample(i int) []byte {
""" + "\n".join(literals) + """
    return []byte{}
}

func bit(value bool) int {
    if value { return 1 }
    return 0
}

func report(a, b2 &[]byte) {
    println(b.Compare(a, b2))
    println(bit(b.Equal(a, b2)))
    println(bit(b.HasPrefix(a, b2)))
    println(bit(b.HasSuffix(a, b2)))
    println(b.Index(a, b2))
    println(b.LastIndex(a, b2))
    println(bit(b.Contains(a, b2)))
    println(b.Count(a, b2))
}

func main() {
    for i := 0; i < COUNT; i++ {
        a := sample(i)
        for j := 0; j < COUNT; j++ {
            needle := sample(j)
            report(a[:], needle)
        }
    }
    for i := 0; i < COUNT; i++ {
        data := sample(i)
        for c := 0; c < 256; c++ {
            println(b.IndexByte(data, c))
            println(b.LastIndexByte(data[:], c))
        }
    }
    var empty []byte
    prefix := []byte{0, 0, 128, 128}
    for i := 0; i < 256; i++ {
        prefix[0] = i
        for j := 0; j < 256; j++ {
            prefix[1] = j
            println(b.Count(prefix, empty))
        }
    }
}
""".replace("COUNT", str(len(DATA)))


def expected(a, b):
    # surrogateescape gives every undecodable byte its own code point.
    count = a.count(b) if b else len(a.decode("utf-8", errors="surrogateescape")) + 1
    return [(a > b) - (a < b), int(a == b), int(a.startswith(b)), int(a.endswith(b)),
            a.find(b), a.rfind(b), int(b in a), count]


def snapshot_checks(src, ir, exe):
    header = ["package main", 'import b "bytes"']

    def edits(i, value, lo, hi, last):
        return ["x := make([]byte,3,4)", f"x[{i}] = {value}", f"y := b.Clone(x[{lo}:{hi}])",
                f"x[{i}] = 255 - {value}", f"y = append(y, {last}, x[{i}])",
                f"x = append(x, {value})"]

    functions = [*header, "func test(i,value,lo,hi,last int) {",
                 *edits("i", "value", "lo", "hi", "last"),
                 "for j := 0; j < len(x); j++ { println(x[j]) }",
                 "for k := 0; k < len(y); k++ { println(y[k]) }", "}", "func main() {"]
    answers = []
    cases = 0
    values = (0, 128, 255)
    for i, value, (lo, hi), last in product(range(3), values,
                                            combinations_with_replacement(range(4), 2), values):
        owner = bytearray(3)
        owner[i] = value
        clone = owner[lo:hi]
        owner[i] = 255 - value
        clone.extend((last, owner[i]))
        owner.append(value)
        call = f"test({i},{value},{lo},{hi},{last})"
        functions.append(call)
        cases += 1
        lines = [*header, "func main() {", *edits(i, value, lo, hi, last), "var total int", "var diff int"]
        for name, data in (("x", owner), ("y", clone)):
            for index, want in enumerate(data):
                answers.append((call, name, index, want))
                lines.extend([f"diff = {name}[{index}] - {want}", "total = total + diff*diff"])
        # Byte differences are small. The sum of squares vanishes exactly
        # when every read is known and agrees with the independent model.
        line = len(lines) + 1
        lines.extend(["println(1 / total)", "}"])
        src.write_text("\n".join(lines))
        errors = []
        for action in ("check", "emit-llvm"):
            p = subprocess.run([CLI, action, src], text=True, capture_output=True, timeout=10)
            if p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{src}:{line}:13: E107:"):
                raise SystemExit(f"{call} {action} expected E107 at {line}:13\n{p.stderr}")
            errors.append(p.stderr)
        assert errors[0] == errors[1], (call, errors)
        lines[-2] = "println(1 / (total + 1))"
        src.write_text("\n".join(lines))
        subprocess.run([CLI, "check", src], check=True, timeout=10)

    src.write_text("\n".join([*functions, "}"]))
    ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", src], timeout=30))
    for level in ("-O0", "-O2"):
        subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe], timeout=30, check=True)
        results = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
        assert len(results) == len(answers), (level, len(results), len(answers))
        for got, case in zip(results, answers):
            assert got == case[-1], (level, case, got)
    print(f"byte snapshots O0/O2: {cases} known divisors and controls, {len(answers)} results")


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bytes-") as tmp:
        src, ir, exe = [Path(tmp) / name for name in ("cases.gown", "cases.ll", "cases")]
        snapshot_checks(src, ir, exe)
        src.write_text(program(), encoding="utf-8")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", src], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           timeout=45, check=True)
            values = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
            width = len(expected(b"", b""))
            start = width * len(DATA) ** 2
            for data, c in product(DATA, range(256)):
                needle = bytes([c])
                got = values[start:start+2]
                assert got == [data.find(needle), data.rfind(needle)], (level, data, c, got)
                start += 2
            assert len(values) == start + 256**2
            for i, (first, second) in enumerate(product(range(256), repeat=2)):
                prefix = bytes((first, second, 128, 128))
                count = len(prefix.decode("utf-8", errors="surrogateescape")) + 1
                assert values[start + i] == count, (level, prefix, values[start + i], count)
            for i, (a, b) in enumerate(product(DATA, repeat=2)):
                actual = values[width*i:width*(i+1)]
                assert actual == expected(a, b), (level, a, b, actual, expected(a, b))
    print(f"byte sequences O0/O2: {len(DATA)**2} pairs, eight operations each, {len(DATA)*256} byte search pairs, 65536 UTF-8 prefixes")


if __name__ == "__main__":
    main()
