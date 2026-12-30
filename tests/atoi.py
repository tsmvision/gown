"""Compare Gown signed decimal conversion with a full ASCII grammar and exact integers."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
LOW, HIGH = -(2**63), 2**63 - 1


def cases():
    yield from ("", "+", "-", "--3", "+-4", " 1", "1 ", "1\n", "\r7", "3\t",
                "1 2", "0x10", "01.0", "2e9", "1_000", "４２", "٢", "3λ",
                "9" * 256, "-" + "9" * 256, "9" * 256 + "x", "0" * 256 + "7")
    for sign in ("", "+", "-"):
        for zeros in ("", "00"):
            for n in (0, 1, 9, 10, 42, 2**32 - 1, 2**32, *range(HIGH - 10, HIGH + 12)):
                yield sign + zeros + str(n)


def expected(text):
    if re.fullmatch(r"[+-]?[0-9]+", text) is None:
        return 0, "invalid decimal syntax"
    n = int(text)
    if LOW <= n <= HIGH:
        return n, "<nil>"
    return max(LOW, min(n, HIGH)), "decimal integer out of range"


def main():
    inputs = list(cases())
    src = ['''package main
import number "strconv"
func parse(text &string) {
    n, err := number.Atoi(text)
    println(n)
    println(err)
    println(len(text))
}
func main() {''']
    for text in inputs:
        src.append("    parse(" + json.dumps(text, ensure_ascii=False) + ")")
    src.append("}")
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="atoi-") as tmp:
        source, ir, exe = [Path(tmp) / stem for stem in ("test.gown", "test.ll", "test")]
        source.write_text("\n".join(src) + "\n", encoding="utf-8")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", source], timeout=25))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           timeout=45, check=True)
            output = subprocess.check_output([exe], text=True, timeout=20).splitlines()
            assert len(output) == 3 * len(inputs)
            for i, text in enumerate(inputs):
                n, status = expected(text)
                want = [str(n), status, str(len(text.encode()))]
                got = output[3*i:3*i + 3]
                assert got == want, (level, text, got, want)
    print(f"integer parsing O0/O2: {len(inputs)} values, errors and input lengths passed")


if __name__ == "__main__":
    main()
