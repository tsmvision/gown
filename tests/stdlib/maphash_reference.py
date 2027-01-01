"""Compare the two integer implementations using public, synthetic test keys."""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PIN = "f5502b774a978526436e7e00b1ddcdd37467d183"
GO_FILE = "src/internal/runtime/maps/runtime_hash64.go"
SOURCE = ROOT / "src/hash/maphash"


def run(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True)


def reference():
    original = run("git", "-C", "target/go", "show", f"{PIN}:{GO_FILE}")
    return original.replace("package maps", "package main", 1).replace(
        '"math/bits"', '"math/bits"; "fmt"; "encoding/binary"', 1
    ) + """
var hashkey = [4]uintptr{11, 23, 37, 47}

func add(p unsafe.Pointer, offset uintptr) unsafe.Pointer { return unsafe.Add(p, offset) }
func readUnaligned32(p unsafe.Pointer) uint32 {
    return binary.LittleEndian.Uint32(unsafe.Slice((*byte)(p), 4))
}
func readUnaligned64(p unsafe.Pointer) uint64 {
    return binary.LittleEndian.Uint64(unsafe.Slice((*byte)(p), 8))
}

func main() {
    for n := 0; n <= 2048; n++ {
        data := make([]byte, n)
        for i := range data { data[i] = byte(i*137+n) }
        state := uintptr(n+1)
        for i := 0; i < n; i += 128 {
            state = memHashFallback(unsafe.Pointer(&data[i]), state, uintptr(min(n-i, 128)))
        }
        fmt.Println(state)
    }
}
"""


def probe():
    # Build a separate test program. No seed fields are made public in Gown.
    package = (SOURCE / "maphash.gown").read_text()
    return (package.replace("package maphash", "package main", 1) +
            (SOURCE / "hash64.gown").read_text() + """
func seedWord() uint64 { return 1 }
func checkSeed(x uint64) { if x == 0 { println("zero") } }
func main() {
    for n := 0; n <= 2048; n++ {
        data := make([]byte, n)
        for i := 0; i < n; i++ { data[i] = byte((i*137+n)%256) }
        s := Seed{initial: uint64(n+1), k0: 11, k1: 23, k2: 37, k3: 47}
        println(Bytes(s, data))
    }
}
""")


def main():
    assert run("go", "env", "GOVERSION").strip() == "go1.27.5"
    base = ROOT / "target/stdlib-research"
    base.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=base) as tmp:
        folder = Path(tmp)
        go, gown = folder / "reference.go", folder / "probe.gown"
        go.write_text(reference())
        gown.write_text(probe())
        expected = run("go", "run", go).splitlines()
        assert len(expected) == 2049
        ll, exe = folder / "probe.ll", folder / "probe"
        ll.write_text(run(os.environ["GOWN"], "emit-llvm", gown))
        for opt in ["-O0", "-O2"]:
            run(os.environ.get("GOWN_CLANG", "clang"), "-Wno-override-module", opt, ll, "-o", exe)
            got = run(exe).splitlines()
            assert len(got) == len(expected)
            for length, (a, b) in enumerate(zip(got, expected)):
                assert a == b, (opt, length, a, b)
            print(f"maphash {opt}: {len(got)} fixed-key hashes match {GO_FILE}")


if __name__ == "__main__":
    main()
