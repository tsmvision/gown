"""Compare unaligned Gown word reads with independent unsigned conversions."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from memory import instrument

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
ORDERS = ("LittleEndian", "BigEndian")
EDGES = (0, 1, 127, 128, 254, 255)
HEADER = """package main
import wire "encoding/binary"
extern "C" { func external_bound(n int) int }
"""


def execute(directory, source, expected, trap=False):
    path, ir, exe = [directory / name for name in ("word.gown", "word.ll", "word")]
    path.write_text(HEADER + source)
    subprocess.run([CLI, "check", path], check=True, timeout=20)
    code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                   text=True, timeout=20)
    ir.write_text(instrument(code))
    counts = f"acquired=1 released={int(not trap)} resized=0"
    for opt in ("-O0", "-O2"):
        subprocess.run([CLANG, opt, "-Wno-override-module", ir, ROOT / "tests/memory.c", "-o", exe],
                       check=True, timeout=30)
        run = subprocess.run([exe], text=True, capture_output=True, timeout=10)
        rows = run.stdout.splitlines()
        if run.returncode != (77 if trap else 0) or rows[-1:] != [counts]:
            raise SystemExit(f"{opt} expected trap={trap}, {counts}, got "
                             f"{run.returncode}, {rows[-1:]}, {run.stderr}")
        if len(rows) != len(expected) + 1:
            raise SystemExit(f"{opt} got {len(rows)-1} results, expected {len(expected)}")
        for i, want in enumerate(expected):
            if rows[i] != str(want):
                raise SystemExit(f"{opt} result {i}: expected {want}, got {rows[i]}")


def values(directory):
    # The surrounding bytes stay nonzero. Every word is read from a nested view
    # with room for extra bytes beyond its declared length.
    source = """
func edge(n int) int {
""" + "".join(f"    if n == {i} {{ return {v} }}\n" for i, v in enumerate(EDGES)) + """
    return 0
}

func report(p &[]byte, offset, size int) {
    outer := p[1:len(p)-1]
    view := outer[offset:offset+size]
    if len(view) < 4 { println(-1); return }
    println(int(wire.LittleEndian.Uint32(view)))
    println(int(wire.BigEndian.Uint32(view)))
}

func main() {
    data := []byte{77, 88, 99, 11, 22, 33, 44, 55, 66, 77, 88, 99}
    for i := 0; i < 4; i++ {
        report(data, i, external_bound(i))
    }
    for i := 0; i < WORDS; i++ {
        start := 1 + i%4
        data[start] = edge(i / RADIX / RADIX / RADIX)
        data[start+1] = edge(i / RADIX / RADIX % RADIX)
        data[start+2] = edge(i / RADIX % RADIX)
        data[start+3] = edge(i % RADIX)
        report(data, start-1, 4 + i%3)
    }
    for i := 0; i < 256; i++ {
        for j := 0; j < 4; j++ {
            data[2] = 18
            data[3] = 52
            data[4] = 86
            data[5] = 120
            data[2+j] = i
            report(data, 1, 4)
        }
    }
}
"""
    words = [bytes(row) for row in product(EDGES, repeat=4)]
    source = source.replace("WORDS", str(len(words))).replace("RADIX", str(len(EDGES)))
    for value, slot in product(range(256), range(4)):
        buf = bytearray.fromhex("12345678")
        buf[slot] = value
        words.append(bytes(buf))
    expected = [-1] * 4
    expected.extend(int.from_bytes(word, order) for word in words for order in ("little", "big"))
    execute(directory, source, expected)
    return len(words)


def short_inputs(directory):
    path = directory / "short.gown"
    for order, size in product(ORDERS, range(4)):
        call = f"wire.{order}.Uint32(view)"
        source = f"""func main() {{
    packet := make([]byte, 8, 13)
    outer := packet[1:7]
    view := outer[1:1+external_bound({size})]
    println(len(view))
    {call}
}}
"""
        # Printing the length distinguishes a valid short slice from a slice
        # construction failure. Discarding the word must still run the guard.
        execute(directory, source, [size], trap=True)
        static = HEADER + source.replace(f"external_bound({size})", str(size))
        line = static[:static.index(call)].count("\n") + 1
        column = static.splitlines()[line - 1].index("view") + 1
        path.write_text(static)
        reports = []
        for action in ("check", "emit-llvm"):
            run = subprocess.run([CLI, action, path], capture_output=True, text=True, timeout=10)
            if (run.returncode != 1 or run.stdout or
                    not run.stderr.startswith(f"{path}:{line}:{column}: E104:") or
                    f"requires 4 bytes, input has at most {size}" not in run.stderr):
                raise SystemExit(f"{action} {order} size {size}: {run}")
            reports.append(run.stderr)
        if reports[0] != reports[1]:
            raise SystemExit(f"{order} size {size}: compiler diagnostics differ")
        path.write_text(static.replace(f"outer[1:1+{size}]", "outer[1:5]"))
        subprocess.run([CLI, "check", path], check=True, timeout=10)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="gown words ") as tmp:
        root = Path(tmp)
        count = values(root)
        short_inputs(root)
        print(f"byte order O0/O2: {count} windows, {2*count} words, one release, "
              "4 guarded skips, 8 traps and 8 matching E104 diagnostics with controls")
