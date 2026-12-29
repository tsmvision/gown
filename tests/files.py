"""Read only project-local files and simulate errors after successful opens."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")

PROGRAM = """package main
import (
    "os"
    "errors"
)

func probe(path &string) {
    data, err := os.ReadFile(path)
    if errors.Is(err, os.ErrNotExist) {
        println("missing")
    } else if err != nil {
        println("failed")
    } else {
        println("ok")
    }
    println(len(data))
    if len(data) > 1 {
        println(data[0])
        println(data[len(data)-1])
    }
}
func main() {
    probe("empty")
    probe("binary-λ")
    probe("missing")
}
"""
REAL = "ok\n0\nok\n4097\n0\n255\nmissing\n0\n"
FAULTS = "ok\n0\nfailed\n0\nmissing\n0\n"


def run():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="file-") as tmp:
        work = Path(tmp)
        source = work / "app.gown"
        source.write_text(PROGRAM, encoding="utf-8")
        (work / "empty").write_bytes(b"")
        (work / "binary-λ").write_bytes(b"\x00" + b"a" * 4095 + b"\xff")
        module = work / "app.ll"
        exe = work / "app"
        for inject in (False, True):
            allocator = "external" if inject else "system"
            ir = subprocess.check_output([CLI, "emit-llvm", source, "--allocator", allocator],
                                         text=True, timeout=15)
            extra = []
            if inject:
                for symbol in ("fopen", "fclose", "ferror", "fgetc"):
                    ir = ir.replace(f"@{symbol}(", f"@probe_{symbol}(")
                ir = ir.replace("@main()", "@gown_test()")
                extra.append(ROOT / "tests/file_probe.c")
            module.write_text(ir)
            for opt in ("-O0", "-O2"):
                subprocess.run([CLANG, opt, "-Wno-override-module", module, *extra, "-o", exe],
                               cwd=work, check=True, timeout=30)
                for mode in (["read", "close"] if inject else ["normal"]):
                    env = dict(os.environ, GOWN_TEST_FAULT=mode)
                    output = subprocess.check_output([exe], cwd=work, env=env, text=True, timeout=15)
                    if output != (FAULTS if inject else REAL):
                        raise SystemExit(f"{mode} {opt}: {output!r}")
        print("ReadFile O0/O2: empty, binary, missing, partial read and close failure passed")


if __name__ == "__main__":
    run()
