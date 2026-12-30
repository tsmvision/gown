"""Check direct and forwarded predicates over all integer parameter widths."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
SIGNATURES = [args for n in range(9) for args in product(("int", "uint32"), repeat=n)]


def signature(args, result="bool"):
    return f"func({', '.join(args)}) {result}"


def check_mismatch(path, expected, actual, reason):
    lines = ["package main", f"func accept(f {expected}) {{}}",
             f"func forward(f {actual}) {{", "    accept(f)", "}", "func main() {}"]
    path.write_text("\n".join(lines) + "\n")
    diagnostics = []
    for action in ("check", "emit-llvm"):
        result = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=10)
        error = result.stderr
        if (result.returncode != 1 or result.stdout or
                not error.startswith(f"{path}:4:12: E102:") or expected not in error or
                actual not in error or f"note: {path}:3:" not in error or f"help: {reason}" not in error):
            raise SystemExit(f"{action} expected {expected}, got {actual}\n{error}")
        diagnostics.append(error)
    if diagnostics[0] != diagnostics[1]:
        raise SystemExit(f"diagnostics differ for {expected} and {actual}")


def program():
    functions = ["package main", "func bit(ok bool) int { if ok { return 1 }; return 0 }"]
    calls = []
    expected = []
    for i, args in enumerate(SIGNATURES):
        params = ", ".join(f"x{j} {ty}" for j, ty in enumerate(args))
        # Distinguish each position and require the high bits of both widths.
        values = [str(2**32 - 1 - j if ty == "uint32" else -(2**33) - j)
                  for j, ty in enumerate(args)]
        tests = " ".join(f"if x{j} != {n} {{ return false }};" for j, n in enumerate(values))
        functions.extend([
            f"func yes{i}({params}) bool {{ {tests} return true }}",
            f"func no{i}({params}) bool {{ return false }}",
            f"func call{i}(f {signature(args)}) bool {{ return f({', '.join(values)}) }}",
            f"func pass{i}(f {signature(args)}) bool {{ return call{i}(f) }}",
        ])
        for caller in ("call", "pass"):
            for name, want in (("yes", "1"), ("no", "0")):
                calls.append(f"println(bit({caller}{i}({name}{i})))")
                expected.append(want)
    source = "\n".join([*functions, "func main() {", *calls, "}", ""])
    return source, calls, expected


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="predicates-") as tmp:
        path, ir, exe = [Path(tmp) / file for file in ("input.gown", "app.ll", "app")]
        source, calls, expected = program()
        path.write_text(source)
        subprocess.run([CLI, "check", path], check=True, timeout=20)
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=20))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=45)
            results = subprocess.check_output([exe], text=True, timeout=15).splitlines()
            if len(results) != len(expected):
                raise SystemExit(f"{level} expected {len(expected)} results, got {len(results)}")
            for call, want, got in zip(calls, expected, results):
                if want != got:
                    raise SystemExit(f"{level} {call} expected {want}, got {got}")

        rejected = 0
        for args in SIGNATURES:
            # Exhaustive rejections run through the library tests. Exercise
            # both CLI paths on alternating widths for each larger arity.
            if len(args) > 4 and any(a == b for a, b in zip(args, args[1:])):
                continue
            check_mismatch(path, signature(args), signature(args, "int"),
                           "expected callback result 'bool', found 'int'")
            rejected += 1
            for j, ty in enumerate(args):
                wrong = list(args)
                wrong[j] = "int" if ty == "uint32" else "uint32"
                check_mismatch(path, signature(args), signature(wrong),
                               f"callback input {j + 1} requires '{ty}', found '{wrong[j]}'")
                rejected += 1
    print(f"predicates O0/O2: {len(SIGNATURES)} signatures, {len(expected)} results, "
          f"{rejected} matching E102 diagnostics")


if __name__ == "__main__":
    main()
