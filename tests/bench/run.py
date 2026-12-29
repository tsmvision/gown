"""A matched, allocation-free arithmetic microbenchmark with a common native timer."""
import json
import os
from pathlib import Path
import platform
import random
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
RUSTC = os.getenv("RUSTC", "rustc")
N = 2_000_000
SEED = 42
NAMES = ("Gown", "C", "C++", "Rust")


def output(*cmd):
    return subprocess.check_output(cmd, text=True, timeout=60)


def run():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bench-") as tmp:
        work = Path(tmp)
        ir = work / "kernel.ll"
        ir.write_text(output(CLI, "emit-llvm", HERE / "kernel.gown", "--lib", "--profile", "core"))
        objects = [work / f"k{i}.o" for i in range(4)]
        for lang, src, obj in zip(("ir", "c", "c++"), [ir, HERE/"kernel.c", HERE/"kernel.c"], objects):
            output(CLANG, "-x", lang, "-O2", "-fwrapv", "-Wno-override-module", "-c", src, "-o", obj)
        rust_ir = work / "rust.ll"
        output(RUSTC, "--edition=2021", "-Copt-level=2", "-Cpanic=abort", "--crate-type=lib",
               f"--emit=obj={objects[3]},llvm-ir={rust_ir}", HERE/"kernel.rs")
        # Use the symbol emitted for the C-ABI function without overriding Rust mangling.
        symbols = re.findall(r"^define [^@]*@([A-Za-z_][A-Za-z0-9_]*rust_kernel[A-Za-z0-9_]*)[(]",
                             rust_ir.read_text(), re.M)
        if len(symbols) != 1:
            raise SystemExit("expected one Rust kernel symbol")
        exe = work / "measure"
        output(CLANG, "-O2", "-Drust_kernel="+symbols[0], HERE/"measure.c", *objects, "-o", exe)
        rng = random.Random(20261229)
        orders = ["".join(rng.sample("0123", 4)) for _ in range(18)]
        lines = output(exe, str(N), str(SEED), "".join(orders)).splitlines()
        x = SEED
        for i in range(N):
            x = (3*x+i) % (1 << 64)
        if x >= 1 << 63:
            x -= 1 << 64
        samples = {name: [] for name in NAMES}
        if len(lines) != 4*len(orders):
            raise SystemExit("missing samples")
        for i, line in enumerate(lines):
            k, answer, ns = map(int, line.split(","))
            if answer != x or ns <= 0:
                raise SystemExit(f"invalid sample {line}")
            if i >= 12:
                samples[NAMES[k]].append(ns)
        medians = {k: statistics.median(v) for k, v in samples.items()}
        quartiles = {k: statistics.quantiles(v) for k, v in samples.items()}
        result = dict(workload="x = 3*x + i, signed 64-bit wrapping", iterations=N, seed=SEED,
                      checksum=x, warmups=3, orders=orders, index_order=NAMES, nanoseconds=samples,
                      median_ns=medians, iqr_ns={k:q[2]-q[0] for k,q in quartiles.items()},
                      gown_difference_pct={k:round(100*(medians["Gown"]/v-1),2)
                                           for k,v in medians.items() if k!="Gown"},
                      os=platform.system()+" "+platform.release(), machine=platform.machine(),
                      clang=output(CLANG, "--version").splitlines()[0],
                      rust=output(RUSTC, "--version").strip(), gown=output(CLI, "--version").strip(),
                      options="O2, C/C++ -fwrapv, Rust wrapping arithmetic, no LTO")
        dest = ROOT / "target/benchmark.json"
        dest.write_text(json.dumps(result, indent=2)+"\n")
        print(f"verified {x}, median ns {medians}, difference % {result['gown_difference_pct']}")
        print("raw observations: target/benchmark.json")


if __name__ == "__main__":
    run()
