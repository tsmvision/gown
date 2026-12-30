"""Compare Gown string searches against the corresponding UTF-8 byte operations."""
from itertools import product
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
TEXT = ["".join(row) for n in range(4) for row in product(("a", "λ", "猫"), repeat=n)]
TEXT.extend(["한글한", "한", "ababa", "aba", "aaaaa", "😀x😀", "😀", "x", "é", "e\u0301"])


def program():
    cases = [f'    if i == {i} {{ return {json.dumps(s, ensure_ascii=False)} }}'
             for i, s in enumerate(TEXT)]
    return """package main
import find "strings"

func sample(i int) string {
""" + "\n".join(cases) + """
    return ""
}

func bit(value bool) int {
    if value { return 1 }
    return 0
}

func main() {
    for i := 0; i < COUNT; i++ {
        text := sample(i)
        for j := 0; j < COUNT; j++ {
            part := sample(j)
            println(find.Index(text, part))
            println(find.LastIndex(text, part))
            println(bit(find.Contains(text, part)))
            println(bit(find.HasPrefix(text, part)))
            println(bit(find.HasSuffix(text, part)))
            println(find.Count(text, part))
            println(find.Compare(text, part))
        }
    }
    for i := 0; i < COUNT; i++ {
        original := sample(i)
        for c := 0; c < 256; c++ {
            println(find.IndexByte(original, c))
            println(find.LastIndexByte(original, c))
        }
        cloned := find.Clone(original)
        original = "changed"
        moved := cloned
        moved = find.Clone(moved)
        println(len(moved))
        for j := 0; j < len(moved); j++ { println(moved[j]) }
    }
}
""".replace("COUNT", str(len(TEXT)))


def operations(text, part):
    data, pat = text.encode(), part.encode()
    return [data.find(pat), data.rfind(pat), int(pat in data), int(data.startswith(pat)),
            int(data.endswith(pat)), text.count(part), (data > pat) - (data < pat)]


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="str-") as tmp:
        src, ir, exe = [Path(tmp) / s for s in ("search.gown", "search.ll", "search")]
        src.write_text(program(), encoding="utf-8")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", src], timeout=25))
        for opt in ("-O0", "-O2"):
            subprocess.run([CLANG, opt, "-Wno-override-module", ir, "-o", exe], check=True, timeout=45)
            output = list(map(int, subprocess.check_output([exe], timeout=15).splitlines()))
            expected = []
            for item in TEXT:
                data = item.encode()
                for c in range(256):
                    needle = bytes([c])
                    expected.extend([data.find(needle), data.rfind(needle)])
                expected.extend([len(data), *data])
            width = len(operations("", ""))
            assert output[len(TEXT)**2 * width:] == expected, opt
            for i, (text, part) in enumerate(product(TEXT, repeat=2)):
                want = operations(text, part)
                got = output[width*i:width*(i+1)]
                assert got == want, (opt, text, part, got, want)
    print(f"string search O0/O2: {len(TEXT)**2} UTF-8 pairs, {width} operations each, {len(TEXT)*256} byte search pairs, {len(TEXT)} independent clones")


if __name__ == "__main__":
    main()
