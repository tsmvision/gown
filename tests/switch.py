"""Compare ordered tests, selected bodies and nested exits with a Python model."""
from itertools import combinations, product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
NAMES = "abcdef"
GROUPS = ((0, 1), (2,), (3, 4, 5))


def dispatch():
    # Digits 1..6 are observable calls. A tagged switch records an initial
    # 7. The final digit identifies the body, including default and no match.
    for kind, hit, miss, tagged in (("int", "-7", "8", True),
                                   ("uint32", "4294967295", "0", True),
                                   ("bool", "false", "true", True),
                                   ("bool", "true", "false", False)):
        marker = f"mark{kind}"
        tag = f" {marker}(&mut trace,7,{hit})" if tagged else ""
        for position in range(-1, len(GROUPS) + 1):
            name = f"run{kind}{int(tagged)}at{position+1}"
            clauses = []
            for index, group in enumerate(GROUPS, 1):
                tests = [f"{marker}(&mut trace,{i+1},{NAMES[i]})" for i in group]
                clauses.append(f"case {', '.join(tests)}: body = {index}")
            if position >= 0:
                clauses.insert(position, "default: body = 4")
            lines = "\n".join(clauses)
            source = f"""func {name}({', '.join(NAMES)} {kind}) int {{
    var trace int
    var body int
    switch{tag} {{
{lines}
    }}
    return trace*10+body
}}"""
            traces = []
            for mask in product((False, True), repeat=len(NAMES)):
                args = ", ".join(hit if bit else miss for bit in mask)
                first = next((i for i, bit in enumerate(mask) if bit), None)
                label = next((n for n, group in enumerate(GROUPS, 1) if first in group),
                             4 if position >= 0 else 0)
                digits = "123456" if first is None else "123456"[:first+1]
                traces.append((f"{name}({args})", ("7" if tagged else "") + digits + str(label)))
            yield source, traces


def nested():
    source = """func nested(data [3]int) int {
    var trace int
    for _, v := range data {
        switch v {
        case 0:
            continue
        case 1, 2:
            switch v {
            case 1:
                trace = trace*10+1
                break
            default:
                trace = trace*10+2
                continue
            }
            trace = trace*10+3
            break
        default:
            trace = trace*10+4
        }
        trace = trace*10+5
    }
    return trace
}"""
    effects = ("", "135", "2", "45")
    traces = []
    for items in product(range(4), repeat=3):
        args = ", ".join(map(str, items))
        result = "".join(effects[v] for v in items)
        traces.append((f"nested([3]int{{{args}}})", result or "0"))
    return source, traces


def reject(path, source, reason, at, previous):
    path.write_text(source)
    reports = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path], capture_output=True, text=True, timeout=10)
        if (p.returncode != 1 or p.stdout or
                not p.stderr.startswith(f"{path}:{at}: {reason}:") or
                f"note: {path}:{previous}:" not in p.stderr):
            raise SystemExit(f"{action} expected {reason} at {at}\n{source}\n{p.stderr}")
        reports.append(p.stderr)
    if reports[0] != reports[1]:
        raise SystemExit(f"diagnostics differ for {source}")


def rejections(path):
    total = 0
    for kind in ("int", "uint32"):
        for i, j in combinations(range(6), 2):
            values = [str(n) for n in range(6)]
            values[j] = f"{i+1}-1"
            lines = ["package main", "func main() {", f"var x {kind}", "switch x {"]
            positions = []
            for group in GROUPS:
                line = "case " + ", ".join(values[n] for n in group) + ":"
                positions.extend(f"{len(lines)+1}:{line.index(values[n])+1}" for n in group)
                lines.append(line)
            source = "\n".join([*lines, "}", "}", ""])
            reject(path, source, "E102", positions[j], positions[i])
            total += 1
    for i in range(6):
        values = list(NAMES)
        values[i] = "take(data)"
        lines = ["package main", "func take(v []int) int { return len(v) }",
                 f"func probe({', '.join(NAMES)} int) {{", "data := []int{1}", "switch 0 {"]
        for group in GROUPS:
            line = "case " + ", ".join(values[n] for n in group) + ":"
            if i in group:
                moved = f"{len(lines)+1}:{line.index('data')+1}"
            lines.append(line)
        source = "\n".join([*lines, "}", "println(data[0])", "}", "func main() {}", ""])
        reject(path, source, "E204", "10:9", moved)
        total += 1
    return total


def main():
    funcs = ["package main"]
    for kind in ("int", "uint32", "bool"):
        funcs.append(f"""func mark{kind}(trace &mut int, id int, value {kind}) {kind} {{
    *trace = *trace*10+id
    return value
}}""")
    expected = []
    for body, traces in [*dispatch(), nested()]:
        funcs.append(body)
        expected.extend(traces)
    calls = [f"println({call})" for call, _ in expected]
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="switch-") as tmp:
        path, ir, exe = [Path(tmp) / name for name in ("app.gown", "app.ll", "app")]
        count = rejections(path)
        path.write_text("\n".join([*funcs, "func main() {", *calls, "}", ""]))
        subprocess.run([CLI, "check", path], check=True, timeout=30)
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=60)
            rows = subprocess.check_output([exe], text=True, timeout=15).splitlines()
            if len(rows) != len(expected):
                raise SystemExit(f"{level} got {len(rows)} of {len(expected)} traces")
            for (call, want), actual in zip(expected, rows):
                if want != actual:
                    raise SystemExit(f"{level} {call}: wanted {want}, got {actual}")
    print(f"switch O0/O2: {len(expected)} traces, {count} rejected cases with locations")


if __name__ == "__main__":
    main()
