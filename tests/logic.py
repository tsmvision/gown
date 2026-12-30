"""Check Boolean results, evaluated operands and moves through expression joins."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
SHAPES = (((0, 1), (2, 3)), (((0, 1), 2), 3), ((0, (1, 2)), 3),
          (0, ((1, 2), 3)), (0, (1, (2, 3))))
FLAGS = "abcd"


def rightmost(tree):
    while isinstance(tree, tuple):
        tree = tree[1]
    return tree


def expressions():
    for ops in product(("&&", "||"), repeat=3):
        # Without parentheses, collect each consecutive group of ANDs
        # before testing the disjunction of the groups.
        groups = [0]
        for i, op in enumerate(ops, 1):
            if op == "&&":
                groups[-1] = (groups[-1], i)
            else:
                groups.append(i)
        default = groups[0]
        for group in groups[1:]:
            default = (default, group)
        yield ops, default, False
        for shape in SHAPES:
            yield ops, shape, True


def render(tree, ops, parens, terms):
    if isinstance(tree, int):
        return terms[tree]
    a, b = tree
    expr = " ".join([render(a, ops, parens, terms), ops[rightmost(a)],
                     render(b, ops, parens, terms)])
    return f"({expr})" if parens else expr


def reference(tree, ops, args):
    visited = []

    def evaluate(node):
        if isinstance(node, int):
            visited.append(str(node + 1))
            return args[node]
        a, b = node
        if ops[rightmost(a)] == "&&":
            return evaluate(a) and evaluate(b)
        return evaluate(a) or evaluate(b)

    value = evaluate(tree)
    return ("" if value else "-") + "".join(visited)


def reject_move(path, expr):
    source = f"""package main
func take(data []int) bool {{ return len(data) > 0 }}
func probe(a, b, c, d bool) int {{
    data := []int{{1}}
    value := {expr}
    return data[0]
}}
func main() {{}}
"""
    path.write_text(source)
    errors = []
    for action in ("check", "emit-llvm"):
        result = subprocess.run([CLI, action, path], capture_output=True, text=True, timeout=10)
        if (result.returncode != 1 or result.stdout or
                not result.stderr.startswith(f"{path}:6:12: E204:") or
                f"note: {path}:5:" not in result.stderr):
            raise SystemExit(f"{action} expected E204 after {expr}\n{result.stderr}")
        errors.append(result.stderr)
    if errors[0] != errors[1]:
        raise SystemExit(f"mismatched diagnostics after {expr}")


def main():
    functions = ["""package main
func mark(trace &mut int, id int, value bool) bool {
    *trace = *trace * 10 + id
    return value
}
"""]
    calls, expected = [], []
    rejected = 0
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="logic-") as tmp:
        path, ir, exe = [Path(tmp) / name for name in ("input.gown", "app.ll", "app")]
        for n, (ops, tree, parens) in enumerate(expressions()):
            terms = [f"mark(&mut trace, {i}, {flag})" for i, flag in enumerate(FLAGS, 1)]
            expr = render(tree, ops, parens, terms)
            functions.append(f"""func run{n}(a, b, c, d bool) int {{
    var trace int
    if {expr} {{ return trace }}
    return -trace
}}
""")
            for args in product((False, True), repeat=4):
                values = ", ".join(str(flag).lower() for flag in args)
                calls.append(f"println(run{n}({values}))")
                expected.append(reference(tree, ops, args))
            for i in range(4):
                operands = list(FLAGS)
                operands[i] = "take(data)"
                reject_move(path, render(tree, ops, parens, operands))
                rejected += 1

        path.write_text("\n".join([*functions, "func main() {", *calls, "}", ""]))
        subprocess.run([CLI, "check", path], check=True, timeout=20)
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=20))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=45)
            output = subprocess.check_output([exe], timeout=15, text=True).splitlines()
            if len(output) != len(expected):
                raise SystemExit(f"{level} expected {len(expected)} results, got {len(output)}")
            for call, want, got in zip(calls, expected, output):
                if want != got:
                    raise SystemExit(f"{level} {call} expected {want}, got {got}")
    print(f"logical operators O0/O2: {len(expected)} traces and {rejected} rejected moves")


if __name__ == "__main__":
    main()
