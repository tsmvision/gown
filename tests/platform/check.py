"""Probe Clang with handwritten LLVM IR, independently of Gown language support."""

import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CLANG = os.environ.get("GOWN_CLANG", "clang")


def main():
    clang_path = shutil.which(CLANG)
    if not clang_path:
        raise SystemExit(f"Clang not found: {CLANG}")
    clang = Path(clang_path).absolute()
    tmp = ROOT / "target/tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=tmp, prefix="platform-") as directory:
        work = Path(directory)
        env = dict(os.environ, TMPDIR=directory, TMP=directory, TEMP=directory)

        def run(*args):
            subprocess.run(args, cwd=work, check=True, timeout=45, env=env)

        run(clang, "--version")
        for level in ("-O0", "-O2"):
            exe = work / f"host{level}"
            run(clang, level, "-Wno-override-module", HERE / "host.c", HERE / "host.ll", "-o", exe)
            run(exe)
            print(f"host {level}: C -> IR -> C callback and struct update passed", flush=True)

        flags = [clang, "--target=thumbv7em-none-eabi", "-mcpu=cortex-m4", "-mthumb",
                 "-O2", "-Wno-override-module", HERE / "thumb.ll"]
        run(*flags, "-c", "-o", "thumb.o")
        run(*flags, "-S", "-o", "thumb.s")
        header = (work / "thumb.o").read_bytes()[:20]
        if header[:6] != b"\x7fELF\x01\x01" or header[16:20] != b"\x01\x00\x28\x00":
            raise SystemExit("expected a 32-bit little-endian ARM ELF relocatable object")
        asm = (work / "thumb.s").read_text(encoding="utf-8")
        write = re.search(r"^write_register:.*?(?=^\.Lfunc_end|^\s*\.size)", asm, re.M | re.S)
        if not write or not re.search(r"^\s*str(?:\.w)?\s", write.group(), re.M):
            raise SystemExit("missing Thumb store instruction in write_register")
        helper = "__aeabi_uldivmod" if "__aeabi_uldivmod" in asm else "not observed"
        print(f"Cortex-M4: ARM object and store passed, division helper: {helper}")
        print("Handwritten IR only. No firmware link or board execution.")


if __name__ == "__main__":
    main()
