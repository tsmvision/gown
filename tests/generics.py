"""Check scalar generic calls against independently computed argument and result values."""
from itertools import permutations, product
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


def callback_cases(definitions, calls, expected):
    """Put each of two callbacks on either side of the inferred mutable element."""
    definitions.extend([
        "func double[T int | uint32](x T) T { return x + x }",
        "func mark(r &mut int, n int) int {",
        "*r = *r * 10 + n",
        "if n == 3 { return 0 }",
        "return n",
        "}",
    ])
    params = {"f": "func(T) T", "g": "func(T, T) bool", "x": "&mut T",
              "a": "int", "b": "int"}
    for i, order in enumerate(permutations(params)):
        signature = ", ".join(f"{k} {params[k]}" for k in order)
        definitions.extend([
            f"func mix{i}[T int | uint32]({signature}) (T, bool, int) {{",
            "old := *x",
            "*x = f(old)",
            "return old, g(old, *x), a*10+b",
            "}",
        ])
        digits = {"a": "1", "b": "2", "x": "3"}
        trace = int("".join(digits[k] for k in order if k in digits))
        for ty in ("int", "uint32"):
            value = VALUES[ty] if i % 2 == 0 else 21
            doubled = value * 2
            if ty == "uint32":
                doubled %= 2**32
            for suffix, instance in (("", f"[{ty}]"), (f"[{ty}]", "")):
                args = {"a": "mark(&mut trace,1)", "b": "mark(&mut trace,2)",
                        "x": "&mut words[mark(&mut trace,3)]",
                        "f": f"double{instance}", "g": f"order.Less{instance}"}
                call = f"mix{i}{suffix}({', '.join(args[k] for k in order)})"
                name = f"ordered{len(calls)}"
                definitions.extend([
                    f"func {name}() {{",
                    "var trace int",
                    f"words := [2]{ty}{{{value}, 7}}",
                    f"old, test, fixed := {call}",
                    "println(old)", "println(bit(test))", "println(fixed)",
                    "println(words[0])", "println(words[1])", "println(trace)", "}",
                ])
                calls.append(f"{name}()")
                expected.extend((call, str(n)) for n in
                                [value, int(value < doubled), 12, doubled, 7, trace])


def callback_errors():
    for ty in ("int", "uint32"):
        other = "uint32" if ty == "int" else "int"
        for suffix in ("", f"[{ty}]"):
            for pos in range(3):
                for name, bad in (("wrongInput", f"({other}) {ty}"),
                                  ("wrongResult", f"({ty}) {other}"),
                                  ("wrongBool", f"({ty}) bool")):
                    params = ["x &mut T", "a int"]
                    args = ["&mut x", "0"]
                    params.insert(pos, "f func(T) T")
                    args.insert(pos, name)
                    call = f"probe{suffix}({', '.join(args)})"
                    return_value = "false" if name == "wrongBool" else "0"
                    lines = ["package main", f"func probe[T int | uint32]({', '.join(params)}) {{}}",
                             f"func {name}{bad.replace('(', '(n ')} {{ return {return_value} }}; "
                             f"func main() {{ var x {ty}", call, "}"]
                    yield "\n".join(lines), "E102", call.index(name) + 1
                params = ["x &mut T", "y &T"]
                args = ["&mut x", "x"]
                params.insert(pos, "f func(T) T")
                args.insert(pos, "identity")
                lines = ["package main", f"func probe[T int | uint32]({', '.join(params)}) {{}}",
                         f"func identity(n {ty}) {ty} {{ return n }}; func main() {{ var x {ty}",
                         f"probe{suffix}({', '.join(args)})", "}"]
                yield "\n".join(lines), "E201", 1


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
    pairs = (len(expected) - base) // 4
    start = len(calls)
    callback_cases(definitions, calls, expected)
    program = "\n".join([*definitions, "func main() {", *calls, "}", ""])
    return program, expected, base, pairs, len(calls) - start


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
    return diagnostics[0]


def callback_domains(path, ir, exe):
    """Intersect the outer constraint with both callback constraints independently."""
    domains = {i: {ty for j, ty in enumerate(VALUES) if (1 << j) & i} for i in range(1, 8)}
    definitions = ["package main"]
    for i, domain in domains.items():
        allowed = " | ".join(t for t in VALUES if t in domain)
        definitions.extend([
            f"func step{i}[U {allowed}](x U) U {{ println({i}); return x }}",
            f"func choose{i}[T {allowed}](f func(T) T, g func(T) T) {{ var zero T; g(f(zero)) }}",
        ])
    calls, selected, expected = [], [], []
    unique = ambiguous = first = second = 0
    for outer, left, right in product(domains, repeat=3):
        partial = domains[outer] & domains[left]
        common = partial & domains[right]
        args = f"(step{left}, step{right})"
        call = f"choose{outer}{args}"
        if len(common) == 1:
            unique += 1
        else:
            # Keep the primary location at line four for all CLI actions.
            source = "\n".join(["package main", "; ".join(definitions[1:]), "func main() {", call, "}"])
            if not partial:
                column = call.index("(") + 2
                first += 1
            elif not common:
                column = call.index(",") + 3
                second += 1
            else:
                column = 1
                ambiguous += 1
            diagnostic = reject(path, source, "E102", column)
            if common:
                matches = " | ".join(t for t in VALUES if t in common)
                if f"matching types are {matches}" not in diagnostic or "specify a type argument" not in diagnostic:
                    raise SystemExit(f"{call} expected ambiguity over {matches}\n{diagnostic}")
        for ty in VALUES:
            if ty not in common:
                continue
            explicit = f"choose{outer}[{ty}]{args}"
            calls.append(call if len(common) == 1 else explicit)
            selected.append(f"choose{outer}[{ty}](step{left}[{ty}], step{right}[{ty}])")
            expected.extend([str(left), str(right)])

    def compile_calls(body):
        path.write_text("\n".join([*definitions, "func main() {", *body, "}", ""]))
        subprocess.run([CLI, "check", path], check=True, timeout=20)
        return subprocess.check_output([CLI, "emit-llvm", path], timeout=20)

    inferred = compile_calls(calls)
    if inferred != compile_calls(selected):
        raise SystemExit("callback inference changed the IR relative to fully explicit selection")
    ir.write_bytes(inferred)
    for level in ("-O0", "-O2"):
        subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe], check=True, timeout=30)
        if subprocess.check_output([exe], text=True, timeout=10).splitlines() != expected:
            raise SystemExit(f"{level} callback order differs from the two argument positions")
    print(f"callback domains O0/O2: {unique} unique, {ambiguous} ambiguous, "
          f"{first} first and {second} second conflicts, {len(calls)} matching selections")


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="generics-") as tmp:
        path, ir, exe = [Path(tmp) / file for file in ("input.gown", "app.ll", "app")]
        callback_domains(path, ir, exe)
        source, expected, base, pairs, callbacks = cases()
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
        rejected = [*errors(), *callback_errors()]
        for source, code, column in rejected:
            reject(path, source, code, column)
    print(f"generics O0/O2: {base // 6} calls, {base} results, {pairs} cmp pairs, "
          f"{callbacks} callback traces, "
          f"{len(rejected)} matching E102 and E201 diagnostics")


if __name__ == "__main__":
    main()
