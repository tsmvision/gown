"""Generate independent array, buffer, view and clone bounds expectations."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")


HEADER = """package main
import list "slices"
import "strings"
import "bytes"
"""


def cases():
    # Python indexing permits a negative subscript. The Gown oracle explicitly
    # checks both ends first. Use a nonzero element pattern to expose misreads.
    for n in (0, 1, 2, 5, 9):
        for kind in ("int", "uint32", "byte", "view"):
            fixed = kind in ("int", "uint32")
            if kind == "uint32":
                values = [2**32 - 1 - i for i in range(n)]
            elif kind == "int":
                values = [-11 - i for i in range(n)]
            else:
                values = [101 + i for i in range(n)]
            ty = f"[{n}]{kind}" if fixed else "[]byte"
            init = f"data := {ty}{{{', '.join(map(str, values))}}}"
            if kind == "view":
                init += "\n    items := data[:]"
            name = "items" if kind == "view" else "data"
            for index in sorted({-1, 0, n // 2, n - 1, n, n + 1}):
                # Both paths compute the same index via different operations.
                offset = f"offsets := [2]int{{{index}, {index - 1}}}"
                select = "var i int\n    if flag { i = offsets[0] } else { i = offsets[1] + 1 }"
                body = f"{init}\n    {offset}\n    {select}\n    println({name}[i])"
                expected = values[index] if 0 <= index < n else None
                outcomes = (expected, expected) if expected is not None else None
                # Arrays check the index expression. Buffer loads check
                # the indexed access starting at the container name.
                yield body, outcomes, n, "println(data[" if fixed else "println("

    for ty in ("byte", "int"):
        start = f"a := make([]{ty}, size + 5, size + 9)"
        for width in (1, 2, 3, 4):
            for limits in (f"size:size+{width}", f"len(a)-{width}:", f"size+1:{width+1}+size"):
                body = f"{start}\n    v := a[{limits}]"
                for delta in (0, 1):
                    yield f"{body}\n    println(v[{width + delta}])", None, 3, "println("
            for n in (0, 1, 2, 5, 9):
                body = (f"{start}\n    if flag {{ a[size+{width}-1] = 93 }}"
                        f"\n    v := a[size:size+{width}]\n    println(v[{width-1}])")
                yield body, (93, 0), n, "println("

    for ty, package in (("byte", "bytes"), ("int", "list")):
        base = f"a := make([]{ty}, size, size + 3)"
        for source in ("a", "a[:]"):
            for expr in (f"{package}.Clone(a)", f"make([]{ty}, size)",
                         f"make([]{ty}, len(a))", f"make([]{ty}, cap(a))",
                         f"make([]{ty}, size + 1)", f"make([]{ty}, len(a) + 2)"):
                body = f"{base}\n    b := {expr}\n    k := copy(&mut b, {source})"
                yield f"{body}\n    println(a[k])", None, 1, "println("
                other = "b" if source == "a" else "b[:]"
                body = f"{base}\n    b := {expr}\n    k := copy(&mut a, {other})"
                yield f"{body}\n    println(a[k])", None, 1, "println("
        for n in (0, 1, 2, 5, 9):
            for expr in (f"make([]{ty}, size + 1)", f"make([]{ty}, cap(a))"):
                body = (f"{base}\n    b := {expr}\n    b[size] = 68"
                        "\n    if flag { b[size] = 11 }\n    k := copy(&mut b, a[:])"
                        "\n    println(b[k])")
                yield body, (11, 68), n, "println("
            body = (f"{base}\n    b := {package}.Clone(a)\n    k := copy(&mut a, b)"
                    f"\n    if flag {{ a = append(a, 47) }} else {{ a = make([]{ty}, k + 1) }}"
                    "\n    println(a[k])")
            yield body, (47, 0), n, "println("

    for n in (0, 1, 4, 16):
        for mutate, value in (("data = append(data, 171)", 171),
                              ("data = make([]byte, end + 1)", 0)):
            start = f"data := make([]byte, size)\n    end := len(data)"
            body = (f"{start}\n    if flag {{ {mutate} }} else {{ data = append(data, 19) }}"
                    "\n    v := data[:]\n    println(v[end])")
            yield body, (value, 19), n, "println("

    for bound in ("len", "cap"):
        for variant in ("data", "v"):
            yield (f"data := make([]byte, size)\n    v := data[:]\n    end := {bound}(v)"
                   f"\n    println({variant}[end])"), None, 0, "println("

    for ty in ("byte", "int"):
        init = (f"data := make([]{ty}, size, size + 4)\n    view := data[:]"
                "\n    end := len(view)\n    limit := cap(view)")
        for size in (0, 1, 2, 5, 9):
            spare = (f"{init}\n    a := make([]{ty}, limit)"
                     "\n    if flag { a[end] = 63 }\n    println(a[end])")
            yield spare, (63, 0), size, "println("
            for change, keep in (("data", "a"), ("a", "data")):
                grow = (f"{init}\n    a := make([]{ty}, end, limit)"
                        f"\n    if flag {{ {change} = append({change}, 19) }}"
                        f" else {{ {change} = make([]{ty}, end + 1) }}"
                        f"\n    println({change}[len({keep})])")
                yield grow, (19, 0), size, "println("
        for bound, index in (("end", "a[end]"), ("end", "a[limit]"), ("end", "data[len(a)]"),
                             ("limit", "a[limit]"), ("limit", "data[len(a)]")):
            yield f"{init}\n    a := make([]{ty}, {bound})\n    println({index})", None, 0, "println("

    for ty in ("byte", "int"):
        for cap in (0, 1, 4, 16):
            init = f"a := make([]{ty}, size, {cap})"
            for i in (cap, cap + 1):
                yield f"{init}\n    println(a[{i}])", None, 0, "println("
            grow = (f"{init}\n    if flag {{ a = append(a, 42) }}"
                    f" else {{ a = make([]{ty}, {cap + 1}) }}\n    println(a[{cap}])")
            yield grow, (42, 0), cap, "println("
            if cap:
                last = f"{init}\n    if flag {{ a[{cap - 1}] = 77 }}\n    println(a[{cap - 1}])"
                yield last, (77, 0), cap, "println("
            else:
                yield f"{init}\n    println(a[size])", None, 0, "println("

    for ty, package in (("byte", "bytes"), ("int", "list")):
        init = f"data := make([]{ty}, size, size + 2)"
        for setup, access in (
            ("", "data[size]"),
            ("copy := size", "data[copy]"),
            ("copy := size; size--", "data[copy]"),
            ("v := data[:]", "v[size]"),
            ("s := &size", "data[*s]"),
            ("moved := data", "moved[size]"),
            (f"dup := {package}.Clone(data); data = append(data, 7)", "dup[size]"),
            (f"if flag {{ data = make([]{ty}, size) }}", "data[size]"),
        ):
            yield f"{init}\n    {setup}\n    println({access})", None, 0, "println("
        for n in (0, 1, 2, 5, 9):
            body = (f"{init}\n    if flag {{ data = append(data, 49) }}"
                    f" else {{ data = make([]{ty}, size + 1) }}\n    println(data[size])")
            yield body, (49, 0), n, "println("
            if n:
                body = (f"{init}\n    copy := size\n    size--\n    data[size] = 27"
                        "\n    if flag { copy-- } else { copy = 0 }\n    println(data[copy])")
                yield body, (27, 27 if n == 1 else 0), n, "println("

    for ty in ("int", "byte"):
        init = f"data := make([]{ty}, 1, size)"
        for setup, access in (
            ("", "data[size]"),
            ("saved := size; size--", "data[saved]"),
            ("v := data[:]", "v[size]"),
            ("r := &size", "data[*r]"),
            ("moved := data", "moved[size]"),
            (f"if flag {{ data = make([]{ty}, 2, size) }}", "data[size]"),
            (f"b := make([]{ty}, cap(data))", "b[size]"),
        ):
            yield f"{init}\n    {setup}\n    println({access})", None, 2, "println("
        for n in (1, 2, 5, 9):
            # Growth from a full allocation makes the old capacity an index.
            body = (f"n := size - 1\n    data := make([]{ty}, n + 1, size)"
                    "\n    if flag { data = append(data, 29) } else { data = append(data, 91) }"
                    "\n    println(data[size])")
            yield body, (29, 91), n, "println("
            body = (f"{init}\n    if flag {{ data[0] = 37 }}\n    size = 0\n    println(data[size])")
            yield body, (37, 0), n, "println("

    for ty in ("int", "byte"):
        init = f"src := make([]{ty}, size, size + 3)\n    v := src[:]"
        for bound, key in (("len(v)", "len(src)"), ("len(v)", "cap(src)"),
                           ("cap(v)", "cap(src)"), ("cap(v)", "limit")):
            body = (f"{init}\n    limit := {bound}\n    dst := make([]{ty}, 1, limit)"
                    f"\n    println(dst[{key}])")
            yield body, None, 1, "println("
        for n in (1, 2, 5, 9):
            body = (f"{init}\n    dst := make([]{ty}, size + 1, cap(v))"
                    "\n    if flag { dst[len(src)] = 45 }\n    println(dst[len(src)])")
            yield body, (45, 0), n, "println("
            body = (f"{init}\n    dst := make([]{ty}, len(src), len(v))"
                    f"\n    if flag {{ dst = append(dst, 53) }} else {{ src = make([]{ty}, 0) }}"
                    "\n    println(dst[len(src)])")
            yield body, (53, 0), n, "println("

    for ty in ("byte", "int"):
        init = f"data := make([]{ty}, size, size + 2)"
        for bound in ("len(data)", "cap(data)"):
            for delta in (0, 1, 2, 2**63 - 1):
                for index in (f"{bound} + {delta}", f"{delta} + {bound}"):
                    yield f"{init}\n    j := {index}\n    println(data[j])", None, 2, "println("
            for n in (0, 1, 2, 5, 9):
                body = (f"{init}\n    old := {bound} + 1\n    b := make([]{ty}, {bound} + 2)"
                        "\n    if flag { b[old] = 52 }\n    println(b[old])")
                yield body, (52, 0), n, "println("
        for n in (1, 2, 5, 9):
            body = (f"{init}\n    data[size-1] = 73\n    if flag {{ data = append(data, 85) }}"
                    "\n    println(data[len(data) + (-1)])")
            yield body, (85, 73), n, "println("

    for ty in ("int", "byte"):
        for dims in ("size", "1, size"):
            for index in ("1 + size", "size + 2", "size + 9223372036854775807"):
                body = f"data := make([]{ty}, {dims})\n    j := {index}\n    println(data[j])"
                yield body, None, 2, "println("
        for n in (0, 1, 2, 5, 9):
            body = (f"data := make([]{ty}, size + 2)\n    j := size + 1"
                    "\n    if flag { data[j] = 17 }\n    println(data[j])")
            yield body, (17, 0), n, "println("
            body = (f"data := make([]{ty}, size)\n    data = append(data, 21)"
                    "\n    data = append(data, 45)\n    if flag { data[size + 1] = 11 }"
                    "\n    println(data[size + 1])")
            yield body, (11, 45), n, "println("

    for ty in ("int", "byte"):
        for bound in ("len", "cap"):
            init = (f"src := make([]{ty}, size, size + 3)\n    end := {bound}(src)"
                    f"\n    dst := make([]{ty}, end)")
            for change in ("src = append(src, 1)", "moved := src",
                           f"src = make([]{ty}, 0)", "if flag { src = append(src, 7) }"):
                yield f"{init}\n    {change}\n    println(dst[end])", None, 2, "println("
            for n in (1, 2, 5, 9):
                body = (f"{init}\n    src = make([]{ty}, 0)\n    if flag {{ dst[0] = 73 }}"
                        f"\n    println(dst[{bound}(src)])")
                yield body, (73, 0), n, "println("
                body = (f"{init}\n    src = append(src, 1)\n    dst = append(dst, 23)"
                        "\n    if flag { dst[end] = 67 }\n    println(dst[end])")
                yield body, (67, 23), n, "println("

    # A dynamic length may equal the capacity or leave genuine spare space.
    for ty in ("int", "byte"):
        for n in (0, 1, 9):
            for extra in (0, 1, 3):
                body = (f"saved := size + 1\n    dst := make([]{ty}, saved, size + {extra + 1})"
                        "\n    if flag { dst[size] = 17 }\n    println(dst[size])")
                yield body, (17, 0), n, "println("
            body = (f"src := make([]{ty}, size, size + 2)"
                    f"\n    dst := make([]{ty}, len(src) + 1, cap(src))"
                    "\n    if flag { dst[size] = 71 }\n    println(dst[size])")
            yield body, (71, 0), n, "println("

    for ty in ("int", "byte"):
        for bound in ("len", "cap"):
            for limit in (0, 1, 5):
                body = (f"src := make([]{ty}, size)\n    dst := make([]{ty}, {bound}(src) + {limit}, {limit})"
                        "\n    println(len(dst))")
                yield body, (limit, limit), 0, "println("
        for n in (-4, -1, 0):
            body = f"dst := make([]{ty}, size + 4, 4)\n    println(len(dst))"
            yield body, (n + 4, n + 4), n, "println("

    for ty in ("int", "byte"):
        for base in ("size", "len(src)", "cap(src)"):
            for minus in (1, 2):
                init = (f"src := make([]{ty}, size)\n    dst := make([]{ty}, {base} - {minus})")
                for index in (f"{base} - {minus}", base):
                    yield f"{init}\n    println(dst[{index}])", None, 5, "println("
                for n in (minus + 1, minus + 4):
                    body = (f"{init}\n    i := {base} - {minus + 1}"
                            "\n    if flag { dst[i] = 39 }\n    println(dst[i])")
                    yield body, (39, 0), n, "println("
        # The allocation length wraps to three and the index is one.
        body = (f"dst := make([]{ty}, size - 9223372036854775807)"
                "\n    if flag { dst[1] = 11 }\n    println(dst[size + 9223372036854775807])")
        yield body, (11, 0), -(2**63) + 2, "println("

    for ty in ("int", "byte"):
        for alloc, index in (("int(word)", "word"), ("size", "word"),
                             ("int(word)", "size"), ("0, int(word)", "word")):
            body = f"word := uint32(size)\n    dst := make([]{ty}, {alloc})\n    println(dst[{index}])"
            yield body, None, 5, "println("
        for bound in ("len", "cap"):
            body = (f"dst := make([]{ty}, size, size + 3)\n    w := uint32({bound}(dst))"
                    "\n    println(dst[w])")
            yield body, None, 5, "println("
        for n in (1, 2, 9):
            body = (f"word := uint32(size)\n    dst := make([]{ty}, int(word))"
                    "\n    if flag { word-- } else { dst = append(dst, 73) }\n    println(dst[word])")
            yield body, (0, 73), n, "println("
        # Underflow at zero produces the unsigned maximum, then addition
        # wraps the index to zero without growing the buffer.
        body = (f"word := uint32(size)\n    dst := make([]{ty}, int(word)+1)"
                "\n    word--\n    if flag { dst[0] = 47 }\n    println(dst[word+1])")
        yield body, (47, 0), 0, "println("

    for bound in ("len", "cap"):
        for target, marker in (
                ("a := [3]int{41, 42, 43}", "println(a["),
                ("a := []int{41, 42, 43}", "println("),
                ("owner := []byte{41, 42, 43}\n    a := owner[:]", "println("),
                ('a := ")*+"', "println(")):
            init = f"src := make([]byte, size)\n    {target}\n    n := {bound}(src)"
            for delta in (3, 4, 2**63 - 1):
                yield f"{init}\n    println(a[n+{delta}])", None, 0, marker
            for size in (0, 1, 2):
                yield f"{init}\n    println(a[n])", (41+size, 41+size), size, marker
            yield f"{init}\n    println(a[n+2])", (43, 43), 0, marker
            yield f"{init}\n    println(a[n-1])", (42, 42), 2, marker

    for body, outcomes, size in clone_cases():
        yield body, outcomes, size, "println("


def clone_cases():
    for n in (0, 1, 2, 5, 9):
        for ty, package in (("int", "list"), ("byte", "bytes")):
            values = [(-10 - i if ty == "int" else 100 + i) for i in range(n)]
            lines = [f"data := make([]{ty}, {n}, {n + 4})"]
            lines.extend(f"data[{i}] = {value}" for i, value in enumerate(values))
            for source in ("data", "data[:]"):
                init = "\n    ".join([*lines, f"dup := {package}.Clone({source})"])
                # Spare capacity belongs only to the original.
                yield f"{init}\n    println(cap(dup))", (n, n), n
                for grow, keep in (("data", "dup"), ("dup", "data")):
                    update = (f"{init}\n    if flag {{ {grow} = append({grow}, 42) }}"
                              f" else {{ {grow} = make([]{ty}, {n + 1}) }}")
                    yield f"{update}\n    println({grow}[{n}])", (42, 0), n
                    yield f"{update}\n    println({keep}[{n}])", None, n
                    if n:
                        update += f"\n    {grow}[{n - 1}] = 77"
                        want = values[-1]
                        yield f"{update}\n    println({keep}[{n - 1}])", (want, want), n

    # The compiler cannot know the incoming length. Both owners have
    # the same end until one is grown or replaced.
    for ty, package in (("int", "list"), ("byte", "bytes")):
        init = (f"data := make([]{ty}, size, size + 3)"
                f"\n    dup := {package}.Clone(data[:])")
        for change, keep in (("data", "dup"), ("dup", "data")):
            for bound in ("len", "cap"):
                body = f"{init}\n    end := {bound}({keep})\n    println({change}[end])"
                yield body, None, 0
            for n in (0, 1, 2, 5, 9):
                body = (f"{init}\n    end := len({keep})"
                        f"\n    if flag {{ {change} = append({change}, 77) }}"
                        f" else {{ {change} = make([]{ty}, end + 1) }}"
                        f"\n    println({change}[end])")
                yield body, (77, 0), n

    for text in ("", "z", "λ", "猫λ", "😎π猫"):
        encoded = text.encode("utf-8")
        n = len(encoded)
        for source in ("original", f'"{text}"'):
            init = (f'original := "{text}"\n    dup := strings.Clone({source})'
                    '\n    if flag { original = "longer string" } else { original = "" }')
            for i in sorted({0, n // 2, n - 1, n, n + 1}):
                expected = (encoded[i], encoded[i]) if 0 <= i < n else None
                yield f"{init}\n    println(dup[{i}])", expected, n


def impossible_dimensions():
    for ty in ("int", "byte"):
        for bound in ("len(src)", "cap(src)"):
            for limit in (0, 1, 5):
                body = f"dst := make([]{ty}, {bound} + {limit + 1}, {limit})"
                yield HEADER + f"func bad(src &[]{ty}) {{\n    {body}\n}}\nfunc main() {{}}\n"
            for dims in (f"{bound} + {2**60}", f"1, {bound} + {2**60}"):
                body = f"dst := make([]{ty}, {dims})"
                yield HEADER + f"func bad(src &[]{ty}) {{\n    {body}\n}}\nfunc main() {{}}\n"
        for base in ("size", "len(src)", "cap(src)"):
            for minus in (0, 1):
                body = (f"src := make([]{ty}, size)\n    "
                        f"dst := make([]{ty}, {base} - {minus}, {base} - {minus + 1})")
                yield HEADER + f"func bad(size int) {{\n    {body}\n}}\nfunc main() {{}}\n"
            for extra in (0, 1, 3):
                for delta in (1, 2):
                    body = (f"src := make([]{ty}, size, size + 3)\n    saved := {base}"
                            f"\n    dst := make([]{ty}, saved + {extra + delta}, {base} + {extra})")
                    yield HEADER + f"func bad(size int) {{\n    {body}\n}}\nfunc main() {{}}\n"


def check_rejection(path, source, marker, code="E104"):
    path.write_text(source)
    line = next(i for i, row in enumerate(source.splitlines(), 1) if marker in row)
    column = source.splitlines()[line - 1].index(marker) + len(marker) + 1
    messages = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=10)
        if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:{line}:{column}:")
                or f"{code}:" not in p.stderr):
            raise SystemExit(f"{action} expected {code} at {line}:{column}\n{source}\n{p.stderr}")
        messages.append(p.stderr)
    if messages[0] != messages[1]:
        raise SystemExit(f"diagnostics differ\n{source}\n{messages}")


def main():
    sources, calls, expected = [], [], []
    rejected = 0
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bounds-") as tmp:
        work = Path(tmp)
        path, module, exe = work / "input.gown", work / "app.ll", work / "native"
        dimensions = list(impossible_dimensions())
        for source in dimensions:
            check_rejection(path, source, "dst := ", "E105")
        for number, (body, outcomes, size, marker) in enumerate(cases()):
            function = f"func probe{number}(flag bool, size int) {{\n    {body}\n}}\n"
            if outcomes is None:
                check_rejection(path, HEADER + function + "func main() {}\n", marker)
                rejected += 1
                continue
            sources.append(function)
            for flag, value in zip(("true", "false"), outcomes):
                calls.append(f"probe{number}({flag}, {size})")
                expected.append(str(value))
        path.write_text(HEADER + "".join(sources) + "func main() {\n"
                        + "\n".join(calls) + "\n}\n")
        subprocess.run([CLI, "check", path], check=True, timeout=20)
        module.write_bytes(subprocess.check_output([CLI, "emit-llvm", path], timeout=20))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", module, "-o", exe],
                           check=True, timeout=45)
            actual = subprocess.check_output([exe], text=True, timeout=15).splitlines()
            if len(actual) != len(expected):
                raise SystemExit(f"{level} expected {len(expected)} outputs, got {len(actual)}")
            for call, want, got in zip(calls, expected, actual):
                if got != want:
                    raise SystemExit(f"{level} {call} expected {want}, got {got}")
    print(f"bounds O0/O2: {len(sources)} functions, {len(calls)} results, "
          f"{rejected} E104 and {len(dimensions)} E105 rejections at matching locations")


if __name__ == "__main__":
    main()
