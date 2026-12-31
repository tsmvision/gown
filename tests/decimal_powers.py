"""Check the shortest decimal representation of every finite power of two."""
from decimal import Decimal
from fractions import Fraction
from pathlib import Path
import math
import os
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = """package main
import "strconv"

func emit(x float64, bits int) {
    s := strconv.FormatFloat(x, 103, -1, bits)
    y, err := strconv.ParseFloat(s, bits)
    if err != nil || x != y { println("round trip failed") }
    println(s)
}

func sweep(bits, up, down int) {
    x := 1.0
    for i := 0; i <= up; i++ {
        emit(x, bits)
        x = x * 2.0
    }
    x = 1.0
    for i := 1; i <= down; i++ {
        x = x / 2.0
        emit(x, bits)
    }
}

func main() {
    sweep(32, 127, 149)
    sweep(64, 1023, 1074)
}
"""


def shortest(bits, exp):
    # Build the two rounding boundaries from adjacent IEEE encodings.
    # Use exact fractions, independently of the compiler's scaling table.
    fp, word = ("!f", "!I") if bits == 32 else ("!d", "!Q")
    value = math.ldexp(1.0, exp)
    raw, = struct.unpack(word, struct.pack(fp, value))

    def exact(offset):
        adjacent, = struct.unpack(fp, struct.pack(word, raw + offset))
        return Fraction(adjacent)

    center = exact(0)
    low = (center + exact(-1)) / 2
    high = (center + exact(1)) / 2
    step = Fraction(10) ** Decimal.from_float(value).adjusted()
    for _ in range(17):
        first = center // step
        candidates = []
        for significand in (first, first + 1):
            num = significand * step
            if low < num < high or (raw % 2 == 0 and num in (low, high)):
                candidates.append((abs(num - center), significand % 2, num))
        if candidates:
            return min(candidates)[2]
        step /= 10
    raise AssertionError((bits, exp))


def main():
    cli = Path(sys.argv[1]).resolve()
    cases = [(bits, e, shortest(bits, e))
             for bits, high, low in ((32, 127, -149), (64, 1023, -1074))
             for e in (*range(high + 1), *range(-1, low - 1, -1))]
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="decimal-") as tmp:
        src, ir, exe = [Path(tmp) / s for s in ("sweep.gown", "sweep.ll", "sweep")]
        src.write_text(SOURCE)
        ir.write_bytes(subprocess.check_output([cli, "emit-llvm", src], timeout=30))
        for opt in ("-O0", "-O2"):
            subprocess.run([os.getenv("GOWN_CLANG", "clang"), opt, "-Wno-override-module",
                            ir, "-o", exe], check=True, timeout=30)
            rows = subprocess.check_output([exe], timeout=20, text=True).splitlines()
            if len(rows) != len(cases):
                raise SystemExit(f"{opt}: expected {len(cases)} results, received {len(rows)}")
            for (bits, exp, want), row in zip(cases, rows):
                if Fraction(row) != want:
                    raise SystemExit(f"{opt} float{bits} 2^{exp}: expected {want}, got {row}")
    print(f"decimal O0/O2: {len(cases)} exact power-of-two round trips")


if __name__ == "__main__":
    main()
