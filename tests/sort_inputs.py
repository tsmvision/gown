"""Compare the public integer sorts with qsort and bound their work."""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
HERE = ROOT / "tests"


def count_writes(source):
    # Count element stores in pre-optimization IR, excluding input setup and
    # scalar temporaries. The ordinary binary runs without the extra calls.
    lines, pointers, seen = [], set(), set()
    function = None
    for line in source.splitlines():
        if line.startswith("define "):
            match = re.search(r"@gown\.slices\.(\w+)\(", line)
            function = match[1] if match else None
            pointers.clear()
        if function:
            address = re.match(r"\s*(%\w+) = call ptr @buf\.at\(", line)
            if address:
                pointers.add(address[1])
            write = re.match(r"\s*store i64 .*?, ptr (%\w+),", line)
            if write and write[1] in pointers:
                lines.append("  call void @sort_write()")
                seen.add(function)
        lines.append(line)
    if not {"SortFunc", "siftDown", "SortStableFunc"} <= seen:
        raise SystemExit(f"missing sort write probes, instrumented {sorted(seen)}")
    return "\n".join([*lines, "declare void @sort_write()", ""])


def main():
    args = [HERE / "sort_inputs.gown", "--lib", "--profile", "alloc", "--allocator", "external"]
    subprocess.run([CLI, "check", *args], timeout=20, check=True)
    source = subprocess.check_output([CLI, "emit-llvm", *args], timeout=20, text=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="sort-") as tmp:
        ir, exe = Path(tmp) / "order.ll", Path(tmp) / "order"
        for measured in (False, True):
            ir.write_text(count_writes(source) if measured else source)
            for level in ("-O0", "-O2"):
                subprocess.run([CLANG, level, "-std=c11", "-Wno-override-module", "-Wall",
                                "-Wextra", "-Werror", f"-DMEASURE={int(measured)}",
                                HERE / "sort_inputs.c", ir, "-o", exe], check=True, timeout=30)
                output = subprocess.check_output([exe], timeout=20, text=True)
                print(f"sort {level}: {output.strip()}")


if __name__ == "__main__":
    main()
