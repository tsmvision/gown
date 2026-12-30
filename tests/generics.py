"""Check scalar generic calls against independently computed argument and result values."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
MODES = ("", "&", "&mut ")
VALUES = {"int": -8589934595, "uint32": 4294967293, "bool": True}


def argument(name, mode):
    return "&mut " + name if mode == "&mut " else name


def output(expr, ty):
    return f"println(bit({expr}))" if ty == "bool" else f"println({expr})"


def comparisons(definitions, calls, expected):
    domains = (("int", (-(2**63), -(2**32), -1, 0, 1, 2**31, 2**32, 2**63-1)),
               ("uint32", (0, 1, 2**31-1, 2**31, 2**32-1)))
    for ty, numbers in domains:
        definitions.extend([
            f"func cmp_{ty}(a, b {ty}, compare func({ty}, {ty}) int, less func({ty}, {ty}) bool) {{",
            "println(order.Compare(a, b))",
            f"println(bit(order.Less[{ty}](a, b)))",
            "println(compare(a, b))",
            "println(bit(less(a, b)))",
            "}",
        ])
        for a, b in product(numbers, repeat=2):
            left, right = ("-9223372036854775807 - 1" if v == -(2**63) else str(v) for v in (a, b))
            call = f"cmp_{ty}({left}, {right}, order.Compare, order.Less)"
            calls.append(call)
            pair = [(a > b) - (a < b), int(a < b)]
            expected.extend((call, str(value)) for value in pair * 2)


def cases():
    definitions = ["package main", 'import order "cmp"', "func bit(x bool) int { if x { return 1 }; return 0 }"]
    calls, expected = [], []
    for index, (position, modes) in enumerate(product(range(3), product(MODES, repeat=3))):
        order = ["a", "b"]
        order.insert(position, "v")
        mode = dict(zip(order, modes))
        types = {"a": "int", "b": "uint32", "v": "T"}
        read = {x: ("*" if mode[x] else "") + x for x in order}
        params = ", ".join(f"{x} {mode[x]}{types[x]}" for x in order)
        definitions.extend([
            f"func Probe{index}[T any]({params}) (T, int, uint32) {{",
            f"var old T = {read['v']}",
            f"left := {read['a']}",
            f"right := {read['b']}",
        ])
        for x in order:
            if mode[x] == "&mut ":
                if x == "v":
                    definitions.extend(["var empty T", "*v = empty"])
                else:
                    definitions.append(f"*{x} = 0")
        definitions.extend(["return old, left, right", "}"])
        args = ", ".join(argument(x, mode[x]) for x in order)
        for ty, value in VALUES.items():
            for suffix in ("", f"[{ty}]"):
                name = f"run{len(calls)}"
                call = f"Probe{index}{suffix}({args})"
                definitions.extend([
                    f"func {name}() {{",
                    "a := -4294967299",
                    "var b uint32 = 4294967295",
                    f"var v {ty} = {str(value).lower()}",
                    f"old, left, right := {call}",
                    output("old", ty), "println(left)", "println(right)",
                    output("v", ty), "println(a)", "println(b)", "}",
                ])
                calls.append(f"{name}()")
                originals = [int(value), -4294967299, 4294967295]
                current = [0 if mode[x] == "&mut " else n
                           for x, n in zip(("v", "a", "b"), originals)]
                expected.extend((call, str(n)) for n in originals + current)
    base = len(expected)
    comparisons(definitions, calls, expected)
    return "\n".join([*definitions, "func main() {", *calls, "}", ""]), expected, base


def errors():
    for ty in VALUES:
        for suffix in ("", f"[{ty}]"):
            for pos, fixed in product(range(3), MODES):
                params = [f"x {fixed}int", "n uint32"]
                args = [argument("bad", fixed), "0"]
                params.insert(pos, "y T")
                args.insert(pos, "v")
                call = f"probe{suffix}({', '.join(args)})"
                lines = ["package main", f"func probe[T any]({', '.join(params)}) {{}}",
                         f"func main() {{ var bad bool; var v {ty}", call, "}"]
                yield "\n".join(lines), "E102", call.index(argument("bad", fixed)) + 1
            for left, right in product(MODES[1:], repeat=2):
                if left == right == "&":
                    continue
                for a, b in ((ty, "T"), ("T", ty)):
                    call = f"probe{suffix}({argument('x', left)}, {argument('x', right)})"
                    lines = ["package main", f"func probe[T any](a {left}{a}, b {right}{b}) {{}}",
                             f"func main() {{ var x {ty}", call, "}"]
                    yield "\n".join(lines), "E201", 1


def reject(path, source, code, column):
    path.write_text(source + "\n")
    env = dict(os.environ, GOWN_CLANG=str(path.parent / "no-compiler"))
    binary = path.parent / "invalid"
    diagnostics = []
    for action in ("check", "emit-llvm", "build", "run"):
        flags = ["-o", binary] if action == "build" else []
        p = subprocess.run([CLI, action, path, *flags], env=env, text=True,
                           capture_output=True, timeout=10)
        if (p.returncode != 1 or p.stdout or binary.exists() or
                not p.stderr.startswith(f"{path}:4:{column}: {code}:") or
                (code == "E201" and p.stderr.count(f"note: {path}:4:") != 2)):
            raise SystemExit(f"{action} expected {code} at 4:{column}\n{source}\n{p.stderr}")
        diagnostics.append(p.stderr)
    if len(set(diagnostics)) != 1:
        raise SystemExit(f"diagnostics differ for {source}")


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="generics-") as tmp:
        path, ir, exe = [Path(tmp) / file for file in ("input.gown", "app.ll", "app")]
        source, expected, base = cases()
        path.write_text(source)
        subprocess.run([CLI, "check", path], check=True, timeout=30)
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=60)
            actual = subprocess.check_output([exe], text=True, timeout=15).splitlines()
            if len(actual) != len(expected):
                raise SystemExit(f"{level} expected {len(expected)} results, got {len(actual)}")
            for (call, want), got in zip(expected, actual):
                if want != got:
                    raise SystemExit(f"{level} {call} expected {want}, got {got}")
        rejected = list(errors())
        for source, code, column in rejected:
            reject(path, source, code, column)
    print(f"generics O0/O2: {base // 6} calls, {base} results, {(len(expected) - base) // 4} cmp pairs, "
          f"{len(rejected)} matching E102 and E201 diagnostics")


if __name__ == "__main__":
    main()
