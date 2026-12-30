"""Exercise all integer input lists and result kinds across the host C ABI."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
WIDTHS = ("int64", "uint32")
SIGNATURES = [s for n in range(9) for s in product(WIDTHS, repeat=n)]
RESULTS = (("", "void", ""), ("int64", "int64_t", "-17179869193"),
           ("uint32", "uint32_t", "4294967293"),
           ("bool", "_Bool", "true"), ("bool", "_Bool", "false"))

# Both callees report the signature ID and each received integer to this
# observer. The C oracle computes the expected values from the position.
ORACLE = """
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static int signature, seen, arity, mask;

static void require(int ok) {
    if (!ok) {
        fprintf(stderr, "callback signature %d, observed %d events\\n", signature, seen);
        exit(1);
    }
}

void observe(int64_t value) {
    require(seen <= arity);
    int pos = seen++ - 1;
    if (pos < 0) {
        require(value == signature);
    } else {
        int64_t wanted = (mask & (1 << pos)) ? INT64_C(4294967295) - pos
                                             : -INT64_C(8589934593) - pos;
        require(value == wanted);
    }
}

static void begin(int id, int count, int widths) {
    signature = id;
    seen = 0;
    arity = count;
    mask = widths;
}
"""


def generate(result, c_result, answer):
    ret = " " + result if result else ""
    imports = ['extern "C" {', 'func observe(v int64)']
    functions, c, cases = [], [ORACLE], ["int main(void) {"]
    for index, args in enumerate(SIGNATURES):
        callback = f"func({', '.join(args)}){ret}"
        params = ", ".join(f"x{i} {ty}" for i, ty in enumerate(args))
        cparams = ", ".join(f"{ty}_t x{i}" for i, ty in enumerate(args)) or "void"
        mask = sum((ty == "uint32") << i for i, ty in enumerate(args))
        values = ", ".join(str(2**32 - 1 - i if ty == "uint32" else -(2**33) - 1 - i)
                           for i, ty in enumerate(args))
        imports.append(f"func invoke{index}(f {callback}){ret}")
        prefix = "return " if result else ""
        functions.extend([
            f'export "C" func send{index}(f {callback}){ret} {{ {prefix}f({values}) }}',
            f'export "C" func via{index}(){ret} {{ {prefix}invoke{index}(report{index}) }}',
            f"func report{index}({params}){ret} {{",
            f"observe({index})",
        ])
        c.extend([
            f"typedef {c_result} (*callback{index})({cparams});",
            f"{c_result} send{index}(callback{index});",
            f"{c_result} via{index}(void);",
            f"{c_result} invoke{index}(callback{index} f) {{ {prefix}f({values}); }}",
            f"static {c_result} report{index}({cparams}) {{",
            f"observe({index});",
        ])
        for i in range(len(args)):
            functions.append(f"observe(int64(x{i}))")
            c.append(f"observe(x{i});")
        if result:
            functions.append(f"return {answer}")
            c.append(f"return {answer};")
        functions.append("}")
        c.append("}")
        for call in (f"send{index}(report{index})", f"via{index}()"):
            cases.extend([f"begin({index}, {len(args)}, {mask});",
                          f"require({call} == {answer});" if result else f"{call};",
                          "require(seen == arity + 1);"])
    gown = "\n".join(["package widths", *imports, "}", *functions, ""])
    host = "\n".join([*c, *cases, "return 0;", "}", ""])
    return gown, host


def reject(path, expected, actual):
    source = f"""package widths
extern "C" {{
    func sink(f {expected})
}}
export "C" func forward(f {actual}) {{
    sink(f)
}}
"""
    path.write_text(source)
    messages = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path, "--lib"], capture_output=True,
                           text=True, timeout=15)
        if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:6:10: E102:") or
                expected not in p.stderr or actual not in p.stderr or
                f"note: {path}:5:" not in p.stderr):
            raise SystemExit(f"{action} expected a mismatch\n{source}\n{p.stderr}")
        messages.append(p.stderr)
    if len(set(messages)) != 1:
        raise SystemExit(f"inconsistent diagnostics\n{source}")


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="cb-abi-") as tmp:
        src, host, ir, exe = [Path(tmp) / name for name in ("widths.gown", "host.c", "test.ll", "test")]
        rejected = 0
        for count in range(9):
            args = list(("int", "uint32") * 4)[:count]
            expected = f"func({', '.join(args)}) int"
            for index in range(count):
                wrong = args.copy()
                wrong[index] = "int" if args[index] == "uint32" else "uint32"
                reject(src, expected, f"func({', '.join(wrong)}) int")
                rejected += 1
            base = f"func({', '.join(args)})"
            for wanted, wrong_results in ((" int", ("", " uint32", " bool")),
                                          (" bool", ("", " int", " uint32"))):
                for ret in wrong_results:
                    reject(src, base + wanted, base + ret)
                    rejected += 1
        print(f"callback ABI: {rejected} matching signature rejections", flush=True)
        for result in RESULTS:
            gown, oracle = generate(*result)
            src.write_text(gown)
            host.write_text(oracle)
            subprocess.run([CLI, "check", src, "--lib"], check=True, timeout=60)
            ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", src, "--lib"], timeout=60))
            for level in ("-O0", "-O2"):
                subprocess.run([CLANG, level, "-std=c11", "-Wno-override-module",
                                "-Wall", "-Wextra", "-Werror", host, ir, "-o", exe],
                               check=True, timeout=120)
                subprocess.run([exe], check=True, timeout=15)
                label = " ".join(result[1:]) if result[0] == "bool" else result[1]
                print(f"callback ABI {level}: {len(SIGNATURES)} {label} signatures "
                      "in both directions", flush=True)


if __name__ == "__main__":
    main()
