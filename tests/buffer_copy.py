"""Check copy counts, exact contents and ownership against Python lists."""
from itertools import combinations_with_replacement, product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
LENGTHS = (0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 255, 256, 257)
TEXTS = ("", "a", "λ", "猫", "😃", "π猫x", "e\u0301", "𐀀λ" * 11, "猫" * 86)
MODES = ("src", "&src", "src[:]", "named", "viewK(src)")


def buffer(kind):
    value = "(255 + i * 113) % 256" if kind == "byte" else "i * 4294967311 - 900000000000"
    branches = "\n".join(f"    if mode == {i} {{ k = copy(&mut dst, {source}) }}"
                         for i, source in enumerate(MODES))
    return ("""
func viewK(src &[]K) &[]K { return src[:] }

func transferK(n, m, mode int) {
    dst := make([]K, n, n + 7)
    src := make([]K, m, m + 3)
    for i := 0; i < n; i++ { dst[i] = 29 }
    for i := 0; i < m; i++ { src[i] = VALUE }
    named := src[:]
    k := -1
BRANCHES
    println(k)
    println(len(dst))
    println(cap(dst))
    println(len(src))
    println(cap(src))
    for i := 0; i < n; i++ { println(dst[i]) }
    for i := 0; i < m; i++ { println(src[i]) }
    dst = append(dst, 45)
    println(dst[n])
    println(cap(dst))
}
""".replace("BRANCHES", branches).replace("VALUE", value).replace("K", kind))


def copy_values():
    """Generate complete destinations and shorter views with known last bytes."""
    for text in ("a", "λ", "猫", "😃", "aλ猫😃", "e\u0301"):
        data = text.encode("utf-8")
        for n in range(1, len(data) + 1):
            for form, source in (
                ("literal", f'"{text}"'),
                ("text", "text"),
                ("suffix", "text[1:]"),
                ("binary", "raw[1:]"),
                ("clone", "snapshot"),
            ):
                setup = [f"dst := make([]byte,{n},{n + 2})"]
                if form == "suffix":
                    setup.append(f'text := "x{text}"')
                if form == "text":
                    setup.append(f'text := "{text}"')
                if form in ("binary", "clone"):
                    setup.append("raw := []byte{255," + ",".join(map(str, data)) + "}")
                if form == "clone":
                    setup.extend(["snapshot := bytes.Clone(raw[1:])", "raw[1] = 0"])
                setup.append(f"copy(&mut dst,{source})")
                if form == "binary":
                    setup.append("raw[1] = 0")
                yield setup, f"dst[{n - 1}]", data[n - 1]
    for n in range(1, 7):
        for kind in ("int", "byte"):
            for m in sorted({0, n - 1, n, n + 1}):
                setup = [f"dst := make([]{kind},{n})", f"src := make([]{kind},{m})",
                         "copy(&mut dst,src)"]
                yield setup, f"dst[{n-1}]", 0
        for start in range(n):
            data = list(range(250, 250 + n))
            setup = [f"dst := make([]byte,{n+2})",
                     "raw := []byte{" + ",".join(map(str, data)) + "}",
                     f"part := &mut dst[{start + 1}:{n + 1}]",
                     f"copy(part,raw[{start}:])", "raw[0] = 0"]
            yield setup, f"part[{n-start-1}]", data[-1]


def value_cases(path, cases):
    """Turn each byte value into a zero divisor and a nearby valid result."""
    functions = []
    calls = []
    rejected = 0
    for i, (steps, read, value) in enumerate(copy_values()):
        body = "\n".join("    " + step for step in steps)
        prefix = f'package main\nimport "bytes"\nfunc main() {{\n{body}\n'
        line = prefix.count("\n") + 1
        source = prefix + f"    println(42 / ({read} - {value}))\n}}\n"
        path.write_text(source, encoding="utf-8")
        messages = []
        for action in ("check", "emit-llvm"):
            p = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=15)
            if (p.returncode != 1 or p.stdout or
                    not p.stderr.startswith(f"{path}:{line}:18: E107: integer division by zero")):
                raise SystemExit(f"{action} missed copied value\n{source}{p.stderr}")
            messages.append(p.stderr)
        if messages[0] != messages[1]:
            raise SystemExit(f"inconsistent copy diagnostics\n{source}")
        rejected += 1
        call = f"copied{i}()"
        calls.append(call)
        functions.append(f"func {call} {{\n{body}\n    println({read})\n"
                         f"    println(42 / ({read} - {value + 1}))\n"
                         f"    {read} = 7\n    println(42 / {read})\n}}")
        cases.append((call, [value, -42, 6]))
    return functions, calls, rejected


def check_known_values(path, call, lines, pairs):
    """Every known value must match. The differences are too small to overflow."""
    for expr, expected in pairs:
        lines.extend([f"diff = {expr} - ({expected})", "total = total + diff*diff"])
    pos = len(lines) + 1
    lines.extend(["println(1 / total)", "}"])
    path.write_text("\n".join(lines), encoding="utf-8")
    reports = []
    for action in ("check", "emit-llvm"):
        result = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=15)
        assert result.returncode == 1 and not result.stdout, (call, action, result)
        assert result.stderr.startswith(f"{path}:{pos}:13: E107:"), (call, result.stderr)
        reports.append(result.stderr)
    assert reports[0] == reports[1], (call, reports)
    lines[pos-1] = "println(1 / (total + 1))"
    path.write_text("\n".join(lines), encoding="utf-8")
    subprocess.run([CLI, "check", path], check=True, timeout=15)


def mixed_byte_copies(path, cases):
    """Copy three bytes with one dynamic position across all storage pairs."""
    functions, calls = [], []
    dst = bytes([99, 7, 0, 9, 255, 88, 15])
    src = bytes([11, 0, 127, 128, 255, 3, 33])
    for left, right, a, c, hole in product(("literal", "sparse"), ("literal", "sparse"),
                                            range(3), range(3), range(3)):
        body = []
        for name, data, kind in (("dst", dst, left), ("src", src, right)):
            if kind == "literal":
                body.append(f"{name} := []byte{{" + ",".join(map(str, data)) + "}")
            else:
                body.append(f"{name} := make([]byte, {len(data)})")
                body.extend(f"{name}[{i}] = {v}" for i, v in enumerate(data) if v)
        edited = 1 + c + hole
        body += [f"src[{edited}] = value", "saved := bytes.Clone(dst)",
                 "outer := &mut dst[1:6]", "inner := src[1:6]",
                 f"n := copy(&mut outer[{a}:{a+3}], inner[{c}:{c+3}])",
                 f"src[{edited}] = 29"]
        expected = bytearray(dst)
        expected[1+a:4+a] = src[1+c:4+c]
        changed = bytearray(src)
        changed[edited] = 29
        hidden = 1 + a + hole
        reads = ["n", *(f"{name}[{i}]" for name in ("dst", "saved", "src") for i in range(7))]
        pairs = [(expr, value) for i, (expr, value) in
                 enumerate(zip(reads, [3, *expected, *dst, *changed])) if i != hidden + 1]
        label = f"mixed{len(functions)}"
        lines = ["package main", 'import "bytes"', "func main() {}", "func probe(value int) {",
                 *body, "var diff int", "var total int"]
        check_known_values(path, label, lines, pairs)
        functions.append("\n".join([f"func {label}(value int) {{", *body,
                                    *(f"println({expr})" for expr in reads), "}"]))
        for value in (0, 101, 255):
            expected[hidden] = value
            call = f"{label}({value})"
            calls.append(call)
            cases.append((call, [3, *expected, *dst, *changed]))
    return functions, calls


def window_cases(path, cases, kind):
    """Verify a transferred prefix and untouched neighbors through the owner."""
    if kind == "sparse":
        dst = bytearray([231, 97, 0, 0, 255, 27])
        src = bytearray([123, 0, 205, 250, 0, 42])
    elif kind == "byte":
        dst = bytearray([32, 32, 0, 97, 32, 32])
        src = bytearray([29, 194, 160, 255, 0, 31])
    else:
        dst = [17, 1, 0, -4, 3, 23]
        src = [29, 7, -1, 0, 9, 31]
    intervals = list(combinations_with_replacement(range(5), 2))
    calls = []
    header = ["package main"]
    setup = []
    for name, data in (("dst", dst), ("src", src)):
        if kind == "sparse":
            setup.append(f"{name} := make([]byte,{len(data)})")
            setup.extend(f"{name}[{i}] = {v}" for i, v in enumerate(data) if v)
        else:
            setup.append(f"{name} := []{kind}{{" + ",".join(map(str, data)) + "}")
    reads = ["n", *(f"dst[{i}]" for i in range(len(dst)))]
    if kind != "int":
        header.append('import "bytes"')
        setup.append("saved := bytes.Clone(dst)")
        reads.extend(f"saved[{i}]" for i in range(len(dst)))
    if kind == "sparse":
        reads.extend(f"src[{i}]" for i in range(len(src)))
    elif kind == "byte":
        reads.extend(["bytes.IndexByte(dst,255)", "bytes.LastIndexByte(dst,0)",
                      "len(bytes.TrimSpace(dst))"])
    setup.extend(["outer := &mut dst[1:5]", "input := src[1:5]"])

    def steps(a, b, c, d):
        return setup + [f"n := copy(&mut outer[{a}:{b}], input[{c}:{d}])", f"src[1+{c}] = 53"]

    for (a, b), (c, d) in product(intervals, repeat=2):
        values = dst.copy()
        prefix = src[1 + c:1 + d][:b - a]
        values[1 + a:1 + a + len(prefix)] = prefix
        call = f"window{kind}({a},{b},{c},{d})"
        calls.append(call)
        wanted = [len(prefix), *values]
        if kind == "sparse":
            changed = src.copy()
            changed[1 + c] = 53
            wanted.extend([*dst, *changed])
        elif kind == "byte":
            # A transfer can copy just one byte of the nonbreaking space.
            text = values.decode("utf-8", errors="surrogateescape")
            trimmed = text.strip().encode("utf-8", errors="surrogateescape")
            wanted.extend([*dst, values.find(255), values.rfind(0), len(trimmed)])
        assert len(wanted) == len(reads)
        cases.append((call, wanted))

        lines = [*header, "func main() {", *steps(a, b, c, d), "var diff int", "var total int"]
        check_known_values(path, call, lines, zip(reads, wanted))

    function = [f"func window{kind}(a,b,c,d int) {{", *steps("a", "b", "c", "d"),
                *(f"println({expr})" for expr in reads), "}"]
    return "\n".join(function), calls


def program(path):
    source = ["package main", 'import "bytes"', buffer("byte"), buffer("int"), """
func showText(s &string) {
    println(len(s))
    for i := 0; i < len(s); i++ { println(s[i]) }
}
"""]
    calls = []
    cases = []
    for kind, n, m, mode in product(("byte", "int"), LENGTHS, LENGTHS, range(len(MODES))):
        src = [(255 + i * 113) % 256 if kind == "byte" else i * 4294967311 - 900000000000
               for i in range(m)]
        k = min(n, m)
        with_tail = src[:k] + [29] * (n - k)
        call = f"transfer{kind}({n}, {m}, {mode})"
        calls.append(call)
        cases.append((call, [k, n, n + 7, m, m + 3, *with_tail, *src, 45, n + 7]))
    for index, text in enumerate(TEXTS):
        src = list(text.encode("utf-8"))
        for kind, arg in (("literal", f'"{text}"'), ("named", "s")):
            name = f"text{index}{kind}"
            source.append(f'''
func {name}(n int) {{
    dst := make([]byte, n, n + 2)
    for i := 0; i < n; i++ {{ dst[i] = 249 }}
    s := "{text}"
    println(copy(&mut dst, {arg}))
    println(len(dst))
    println(cap(dst))
    for i := 0; i < n; i++ {{ println(dst[i]) }}
    showText(s)
}}
''')
            for n in LENGTHS:
                call = f"{name}({n})"
                calls.append(call)
                k = min(n, len(src))
                cases.append((call, [k, n, n + 2, *src[:k], *([249] * (n - k)), len(src), *src]))
    functions, checks, rejected = value_cases(path, cases)
    for kind in ("int", "byte", "sparse"):
        function, ranges = window_cases(path, cases, kind)
        functions.append(function)
        checks.extend(ranges)
        rejected += len(ranges)
    mixed, invocations = mixed_byte_copies(path, cases)
    functions.extend(mixed)
    checks.extend(invocations)
    rejected += len(mixed)
    source.extend([*functions, "func main() {", *calls, *checks, "}"])
    return "\n".join(source), cases, rejected


def rejections(path):
    rejected = 0
    for kind, wrong in (("byte", "int"), ("int", "byte")):
        for n in (0, 1, 257):
            for call, code in (("copy(&mut a, a)", "E201"), ("copy(&mut a, a[:])", "E201"),
                               ("copy(&mut a, b)", "E102"), ("copy(a, a)", "E203")):
                source = (f"package main\nfunc main() {{\n    a := make([]{kind}, {n})\n"
                          f"    b := make([]{wrong}, {n})\n    {call}\n}}\n")
                path.write_text(source)
                errors = []
                for action in ("check", "emit-llvm"):
                    p = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=15)
                    if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:5:")
                            or f": {code}:" not in p.stderr):
                        raise SystemExit(f"expected {code} at line 5 for {action}\n{source}{p.stderr}")
                    errors.append(p.stderr)
                if errors[0] != errors[1]:
                    raise SystemExit(f"inconsistent diagnostics\n{source}")
                rejected += 1
    return rejected


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="copy-") as tmp:
        path, ir, exe = [Path(tmp) / name for name in ("input.gown", "prog.ll", "prog")]
        rejected = rejections(path)
        source, cases, divisors = program(path)
        path.write_text(source, encoding="utf-8")
        subprocess.run([CLI, "check", path], check=True, timeout=30)
        ir.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=30))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, "-o", exe],
                           check=True, timeout=60)
            values = iter(map(int, subprocess.check_output([exe], timeout=25).splitlines()))
            for name, expected in cases:
                for i, want in enumerate(expected):
                    actual = next(values, None)
                    if actual != want:
                        raise SystemExit(f"{level} {name} output {i}: expected {want}, got {actual}")
            if next(values, None) is not None:
                raise SystemExit(f"{level} unexpected extra output")
    print(f"copy O0/O2: {len(cases)} transfers, {sum(len(v) for _, v in cases)} results, "
          f"{rejected} invalid calls, {divisors} known zero divisors")


if __name__ == "__main__":
    main()
