"""Exercise flat object decoding, rollback and ownership with native Gown executables."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from memory import instrument

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
PROGRAM = r'''package main

import (
    "os"
    "encoding/json"
)

type Entry struct {
    Count uint32 `json:"n"`
    Text string `json:"title"`
    Code int64 `json:"item-1"`
    Tail string
}

func parse() (Entry, error) {
    bytes, err := os.ReadFile("input")
    if err != nil { return Entry{}, err }
    row := Entry{Count: 88, Text: "old", Code: 99, Tail: "keep"}
    result := json.Unmarshal(bytes, &mut row)
    if len(bytes) > 0 { bytes[0] = 0 }
    return row, result
}

func main() {
    entry, err := parse()
    if err == nil { println("ok") } else { println("error") }
    println(entry.Count)
    println(entry.Code)
    println(entry.Text)
    println(entry.Tail)
}
'''
GOOD = {
    b'{}': (0, 0, "", ""),
    b'{"title":""}': (0, 0, "", ""),
    b' \t{"Tail": "ok", "title":"test", "item-1": -7 }\r\n': (0, -7, "test", "ok"),
    b'{"title":"first","title":"last","item-1":1,"item-1":2}': (0, 2, "last", ""),
    b'{"item-1":-9223372036854775808}': (0, -9223372036854775808, "", ""),
    b'{"item-1":9223372036854775807}': (0, 9223372036854775807, "", ""),
    '{"title":"한글 λ 🚀", "Tail":"é"}'.encode(): (0, 0, "한글 λ 🚀", "é"),
    br'{"tit\u006ce":"\u0041\u03bb\uD55C\uD83D\uDE80"}': (0, 0, "Aλ한🚀", ""),
    br'{"title":"\"\\\/\b\f\n\r\t"}': (0, 0, '"\\/\b\f\n\r\t', ""),
    br'{"title":"\u007f\u0080\u07ff\u0800\ud7ff\ue000\uffff\ud800\udc00\udbff\udfff"}':
        (0, 0, "\u007f\u0080\u07ff\u0800\ud7ff\ue000\uffff\U00010000\U0010ffff", ""),
    b'{"n":4294967295,"title":"ok","item-1":-2}': (4294967295, -2, "ok", ""),
    b'{"title":"hi","n":1,"n":2147483648}': (2147483648, 0, "hi", ""),
    b'{"n": 0}': (0, 0, "", ""),
}
BAD = [
    b'{"title":"new","n":4294967296}', b'{"n":1,"n":-1}', b'{"n":-0}',
    b'{"title":"new","n":01}', b'{"n":1e1}', b'{"n":1.0}', b'{"n":"1"}',
    b'{"title":"new","n":4294967295}extra', b'{"n":18446744073709551615}',
    b"", b"{", b"42", b"[]", b"null", b"{}{}", b"{}\x00", b"{,}", b'{"title"}',
    b'{"title" 1}', b'{"title":0}', b'{"item-1":"1"}', b'{"unknown":1}',
    b'{"title":"new","item-1":}', b'{"title":"new",}', b'{"title":"new"}garbage',
    b'{"title":"new","Tail":"gone","item-1":9223372036854775808}',
    b'{"item-1":-9223372036854775809}', b'{"item-1":01}', b'{"item-1":1.0}',
    b'{"title":"new" "Tail":"x"}', b'{"title":"abc', b'{"title":"\n"}',
    br'{"title":"\q"}', br'{"title":"\u12"}', br'{"title":"\u0x01"}',
    br'{"title":"\udc00"}', br'{"title":"\ud800"}', br'{"title":"\ud800\u0041"}',
    br'{"title":"\u0000"}', b'{"title":"\x00"}',
]
BAD.extend(b'{"title":"' + data + b'"}' for data in (
    b"\x80", b"\xc0\xaf", b"\xc3", b"\xe0\x80\x80", b"\xed\xa0\x80",
    b"\xf0\x80\x80\x80", b"\xf4\x90\x80\x80", b"\xf5\x80\x80\x80", b"\xff",
))


def run():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="objects-") as tmp:
        work = Path(tmp)
        source = work / "objects.gown"
        source.write_text(PROGRAM)
        ir = subprocess.check_output([CLI, "emit-llvm", source, "--allocator", "external"],
                                     text=True, timeout=20)
        module, exe = work / "app.ll", work / "app"
        module.write_text(instrument(ir))
        for opt in ("-O0", "-O2"):
            subprocess.run([CLANG, opt, "-Wno-override-module", module, ROOT / "tests/memory.c",
                            "-o", exe], check=True, timeout=30)
            for payload in [*GOOD, *BAD]:
                (work / "input").write_bytes(payload)
                output = subprocess.check_output([exe], cwd=work, timeout=10)
                # The allocator checks balance on every process exit.
                actual, marker, _ = output.rpartition(b"acquired=")
                count, code, title, tail = GOOD.get(payload, (88, 99, "old", "keep"))
                status = "ok" if payload in GOOD else "error"
                expected = f"{status}\n{count}\n{code}\n{title}\n{tail}\n".encode()
                if not marker or actual != expected:
                    raise SystemExit(f"{opt} {payload!r}: expected {expected!r}, got {output!r}")
    print(f"JSON objects O0/O2: {len(GOOD)} accepted, {len(BAD)} rolled back, allocations balanced")


if __name__ == "__main__":
    run()
