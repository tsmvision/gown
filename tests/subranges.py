"""Compare nested half-open views with Python and count releases on loop exits."""
from itertools import combinations_with_replacement, product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from memory import instrument

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
TEXT = "λ猫😃x"
LIMIT = len(TEXT.encode("utf-8"))


def functions(kind):
    init = (f'copy(&mut data, "{TEXT}")' if kind == "byte" else
            "for j := 0; j < n; j++ { data[j] = j * 4294967311 - 17000000001 }")
    # Reflect twice around a fixed sum to restore the original for the next case.
    total = 255 if kind == "byte" else 2**35 + 9
    return f"""
func reflect{kind}(a &mut []{kind}) {{
    for j := 0; j < len(a); j++ {{
        a[j] = {total} - a[j]
    }}
}}

func edit{kind}(data &mut []{kind}, lo, left, right, hi int) {{
    outer := &mut data[lo:hi]
    sub := &mut outer[left-lo:right-lo]
    reflect{kind}(sub)
    println(len(sub))
    println(cap(sub))
    println(len(outer))
    println(cap(outer))
    for _, x := range data {{ println(x) }}
    reflect{kind}(&mut data[left:right])
    println(len(data))
    println(cap(data))
    for _, x := range data {{ println(x) }}
}}

func clip{kind}(source &[]{kind}, start, stop int) &[]{kind} {{
    return source[start:stop]
}}

func walk{kind}(a &[]{kind}, early bool) int {{
    var total int
    for i, v := range a {{
        saved := []int{{v}}
        if i == 1 {{ continue }}
        if i == 3 {{
            if early {{ return saved[0] }}
            break
        }}
        total = total + saved[0]
        i = 99
        v++
    }}
    return total
}}

func probe{kind}(data &[]{kind}, lo, left, right, hi int) {{
    prefix := data[:hi]
    outer := prefix[lo:]
    sub := clip{kind}(outer, left - lo, right - lo)
    println(len(outer))
    println(cap(outer))
    println(len(sub))
    println(cap(sub))
    for index, value := range sub {{
        println(index)
        println(value)
    }}
    println(walk{kind}(sub, left % 2 == 0))
}}

func all{kind}(n int) {{
    data := make([]{kind}, n, n + 3)
    {init}
    for lo := 0; lo <= n; lo++ {{
        for left := lo; left <= n; left++ {{
            for right := left; right <= n; right++ {{
                for hi := right; hi <= n; hi++ {{
                    probe{kind}(data, lo, left, right, hi)
                    edit{kind}(&mut data, lo, left, right, hi)
                }}
            }}
        }}
    }}
    for _, x := range data {{ println(x) }}
}}
"""


def endpoint(value):
    if value is None:
        return ""
    return f"len(a){value}" if value < 0 else str(value)


def apply_range(indices, bounds):
    # Python slices clip bad indices. Gown must reject them instead.
    lo, hi = (len(indices) if x is None else len(indices) + x if x < 0 else x
              for x in bounds)
    if 0 <= lo <= hi <= len(indices):
        return indices[lo:hi]
    return None


def returned_cases(path):
    bounds = [(0, None), (0, 4), (1, 4), (2, None), (1, -1), (-3, None), (-3, -1), (1, 1)]
    for kind in ("int", "byte"):
        for first, second in product(bounds, repeat=2):
            # Search concrete inputs for the first one on which both
            # operations are valid. Keep the original indices for capacity.
            valid = []
            for n in range(11):
                outer = apply_range(range(n), first)
                if outer is not None:
                    sub = apply_range(outer, second)
                    if sub is not None:
                        valid.append((n, sub))
            if not valid:
                continue

            def view(pair):
                return f"a[{endpoint(pair[0])}:{endpoint(pair[1])}]"

            number = 201 if kind == "byte" else -4294967297
            functions = f"""func first(a &[]{kind}) &[]{kind} {{ return {view(first)} }}
func both(input &[]{kind}) &[]{kind} {{
    a := first(input)
    return {view(second)}
}}
"""
            minimum = valid[0][0]
            too_short = int(minimum > 0)
            if minimum:
                reject(path, f"data := make([]{kind}, {minimum-1}, 16)\n    both(data)",
                       "data)", "E104", functions)
            for n, sub in (valid[0], valid[-1]):
                start = f"data := make([]{kind}, {n}, {n+3})\n    "
                invalid = f"part[{len(sub)}]"
                reject(path, start + f"part := both(data)\n    println({invalid})",
                       invalid, "E104", functions)
                init = f"for j := 0; j < len(data); j++ {{ data[j] = j + ({number}) }}" if n else ""
                last = f"println(part[{len(sub)-1}])" if sub else ""
                program = f"""{functions}func probe() {{
    {start}{init}
    part := both(data)
    println(len(part))
    println(cap(part))
    {last}
}}
"""
                expected = [len(sub), n + 3 - sub.start]
                if sub:
                    expected.append(number + sub[-1])
                yield (kind, first, second, n), program, expected, 1 + too_short
                too_short = 0



def scalar_intervals():
    for kind, word in product(("int", "byte"), ("int", "uint32")):
        tag = kind + word
        helpers = f"""
func cut{tag}(a &[]{kind}, start, stop {word}) &[]{kind} {{
    return a[start:stop]
}}
func relay{tag}(stop {word}, a &[]{kind}, start {word}) &[]{kind} {{
    return cut{tag}(a, start, stop)
}}
func tail{tag}(a &[]{kind}, start {word}) &[]{kind} {{
    return a[start:]
}}
"""
        calls = []
        events = []
        for n in range(5):
            values = [i + 207 if kind == "byte" else i - 2**34 for i in range(n)]
            calls.append(f"    sweep{tag}{n}()\n")
            lines = [f"func sweep{tag}{n}() {{", f"    a := make([]{kind}, {n}, {n+7})"]
            for index, value in enumerate(values):
                lines.append(f"    a[{index}] = {value}")
            for lo in range(n+1):
                for hi in range(lo, n+1):
                    expressions = [f"cut{tag}(a, {lo}, {hi})", f"relay{tag}({hi}, a, {lo})"]
                    if hi == n:
                        expressions.append(f"tail{tag}(a, {lo})")
                    part = values[lo:hi]
                    for expr in expressions:
                        name = f"p{len(events)}"
                        lines.extend((f"    {name} := {expr}", f"    println(len({name}))",
                                      f"    println(cap({name}))"))
                        lines.extend(f"    println({name}[{j}])" for j in range(len(part)))
                        events.append(((kind, word, n, expr), [len(part), n+7-lo, *part]))
            helpers += "\n".join(lines) + "\n}\n"
        yield helpers, calls, events


def generate(path):
    source = "package main\n" + functions("byte") + functions("int")
    source += f"""func main() {{
    for n := 0; n <= {LIMIT}; n++ {{
        allbyte(n)
        allint(n)
    }}
"""
    events = []
    allocations = 0
    for n in range(LIMIT + 1):
        for kind in ("byte", "int"):
            raw = (list(TEXT.encode("utf-8")[:n]) if kind == "byte" else
                   [i * 4294967311 - 17000000001 for i in range(n)])
            allocations += 1
            for lo, left, right, hi in combinations_with_replacement(range(n + 1), 4):
                sub = raw[left:right]
                values = [hi - lo, n + 3 - lo, len(sub), n + 3 - left]
                for i, value in enumerate(sub):
                    values.extend((i, value))
                allocations += min(4, len(sub))
                result = sub[3] if left % 2 == 0 and len(sub) >= 4 else sum(sub[:3:2])
                values.append(result)
                total = 255 if kind == "byte" else 2**35 + 9
                changed = raw.copy()
                changed[left:right] = [total - v for v in sub]
                values.extend((len(sub), n + 3 - left, hi - lo, n + 3 - lo))
                values.extend(changed)
                values.extend((n, n + 3))
                values.extend(raw)
                events.append(((kind, n, lo, left, right, hi), values))
            events.append(((kind, n), raw))
    helpers, calls = [], []
    rejections = 0
    for i, (case, program, expected, failures) in enumerate(returned_cases(path)):
        for name in ("first", "both", "probe"):
            program = program.replace(f"{name}(", f"{name}{i}(")
        helpers.append(program)
        calls.append(f"    probe{i}()\n")
        events.append((case, expected))
        allocations += 1
        rejections += failures
    returned = len(calls)
    intervals = 0
    for definitions, extra_calls, cases in scalar_intervals():
        helpers.append(definitions)
        calls.extend(extra_calls)
        events.extend(cases)
        allocations += len(extra_calls)
        intervals += len(cases)
    source += "".join(calls) + "}\n" + "".join(helpers)
    return source, events, allocations, returned, intervals, rejections


def reject(path, body, marker, code, functions=""):
    source = "package main\n" + functions + "func main() {\n    " + body + "\n}\n"
    path.write_text(source)
    line = next(i for i, row in enumerate(source.splitlines(), 1) if marker in row)
    col = source.splitlines()[line - 1].index(marker) + 1
    errors = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=10)
        if p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:{line}:{col}: {code}:"):
            raise SystemExit(f"{action} expected {line}:{col}: {code}\n{source}\n{p.stderr}")
        errors.append(p.stderr)
    if errors[0] != errors[1]:
        raise SystemExit(f"inconsistent diagnostics\n{source}")


def rejections(path):
    count = 0
    for kind in ("byte", "int"):
        for n in (0, 1, 3, LIMIT):
            start = f"data := make([]{kind}, {n}, {n+3})\n    "
            for bounds, marker in [("-1:", "-1"), (":-1", "-1"), (":limit", "limit]"),
                                   ("limit:", "limit:")]:
                body = f"{start}limit := len(data) + 1\n    part := data[{bounds}]"
                reject(path, body, marker, "E104")
                count += 1
            for lo in range(n + 1):
                outer = f"{start}part := data[{lo}:]\n    "
                body = f"{outer}n := {n-lo}\n    println(part[n])"
                reject(path, body, "part[n]", "E104")
                reject(path, f"{outer}data = append(data, 3)\n    println(len(part))", "data, 3", "E201")
                reject(path, f"{outer}p := &mut part[:]", "&mut part", "E203")
                unique = f"{start}v := &mut data[{lo}:]\n    "
                reject(path, f"{unique}v[{n-lo}]++", f"v[{n-lo}]", "E104")
                reject(path, f"{unique}println(len(data))\n    println(len(v))", "len(data)", "E201")
                reject(path, f"{start}copy(&mut data[{lo}:], data[:{lo}])", f"data[:{lo}]", "E201")
                count += 6
    return count


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="slices-") as tmp:
        src, ir, exe = [Path(tmp) / name for name in ("cases.gown", "cases.ll", "native")]
        rejected = rejections(src)
        source, events, count, returned, intervals, extra = generate(src)
        rejected += extra
        src.write_text(source, encoding="utf-8")
        subprocess.run([CLI, "check", src], check=True, timeout=20)
        module = subprocess.check_output([CLI, "emit-llvm", src, "--allocator", "external"],
                                         text=True, timeout=20)
        ir.write_text(instrument(module))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                            "-o", exe], check=True, timeout=30)
            actual = iter(subprocess.check_output([exe], text=True, timeout=20).splitlines())
            for case, outputs in events:
                for i, want in enumerate(outputs):
                    got = next(actual, None)
                    if got != str(want):
                        raise SystemExit(f"{level} {case} output {i}: expected {want}, got {got}")
            if list(actual) != [f"acquired={count} released={count} resized=0"]:
                raise SystemExit(f"{level} expected exactly {count} allocations and releases")
    pairs = sum(len(case) == 6 for case, _ in events)
    print(f"slices O0/O2: {pairs} shared and {pairs} writable subranges, "
          f"{returned} returned views, {intervals} scalar calls, {sum(len(v) for _, v in events)} outputs, "
          f"{count} releases and {rejected} matching diagnostics")


if __name__ == "__main__":
    main()
