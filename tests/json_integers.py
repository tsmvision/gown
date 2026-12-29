"""Exercise signed and unsigned JSON decoding through generated native code and explicit expectations."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
GOOD = {
    b"0": 0, b"-0": 0, b"-1": -1, b"4294967296": 4294967296, b"42": 42, b" -101\t": -101, b"\r\n 7 \r": 7,
    b"9223372036854775807": 9223372036854775807,
    b"-9223372036854775808": -9223372036854775808,
}
WORDS = {
    b"0": 0, b"42": 42, b"\r\n 7 \r": 7, b"2147483647": 2147483647,
    b"2147483648": 2147483648, b" \t4294967295\r\n": 4294967295,
}
GOOD.update(WORDS)
BAD = [
    b"", b"\t\r\n", b"+1", b"-", b"1 2", b"1\n3", b"00", b"-00", b"042",
    b"4294967295x", b"1.", b"1.0", b"1e2", b"true", b"null", b'"42"', b"[]", b"{}", b"1\x00",
    b"\xff", b"0\v", b"- 1", b"9223372036854775808", b"-9223372036854775809",
    b"99999999999999999999999999",
]


def run():
    source = ["""package main
import "encoding/json"
func probe(data []byte) {
    n := 777
    err := json.Unmarshal(data, &mut n)
    if err == nil { println("ok") } else { println("error") }
    println(n)
    var word uint32 = 777
    result := json.Unmarshal(data, &mut word)
    if result == nil { println("ok") } else { println("error") }
    println(word)
    println(len(data))
}
func main() {"""]
    expected = []
    for data in [*GOOD, *BAD]:
        source.append("probe([]byte{" + ", ".join(map(str, data)) + "})")
        # On error the original integer must survive unchanged.
        for valid in (GOOD, WORDS):
            expected += ["ok" if data in valid else "error", str(valid.get(data, 777))]
        expected.append(str(len(data)))
    source.append("}")
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="json-") as tmp:
        path, ir, exe = (Path(tmp) / file for file in ("input.gown", "program.ll", "program"))
        path.write_text("\n".join(source) + "\n")
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=20))
        for opt in ("-O0", "-O2"):
            subprocess.run([CLANG, opt, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=30)
            output = subprocess.check_output([exe], timeout=15, text=True).splitlines()
            if output != expected:
                raise SystemExit(f"unexpected JSON results at {opt}: {output}")
    print(f"JSON integers O0/O2: {len(GOOD)} signed and {len(WORDS)} unsigned accepted, "
          f"{len(GOOD) + 2 * len(BAD) - len(WORDS)} rejected with output intact")


if __name__ == "__main__":
    run()
