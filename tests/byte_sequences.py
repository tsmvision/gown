"""Compare Gown's byte operations against independent binary strings."""
from itertools import product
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
}

func main() {
    for i := 0; i < COUNT; i++ {
        a := sample(i)
        for j := 0; j < COUNT; j++ {
            needle := sample(j)
            report(a[:], needle)
        }
    }
}
""".replace("COUNT", str(len(DATA)))


def expected(a, b):
    return [(a > b) - (a < b), int(a == b), int(a.startswith(b)), int(a.endswith(b)),
            a.find(b), a.rfind(b), int(b in a)]


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bytes-") as tmp:
        src, ir, exe = [Path(tmp) / name for name in ("cases.gown", "cases.ll", "cases")]
        src.write_text(program(), encoding="utf-8")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", src], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           timeout=45, check=True)
            values = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
            width = len(expected(b"", b""))
            assert len(values) == width * len(DATA) ** 2
            for i, (a, b) in enumerate(product(DATA, repeat=2)):
                actual = values[width*i:width*(i+1)]
                assert actual == expected(a, b), (level, a, b, actual, expected(a, b))
    print(f"byte sequences O0/O2: {len(DATA)**2} pairs, seven operations each")


if __name__ == "__main__":
    main()
