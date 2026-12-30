"""Check copy counts, exact contents and ownership against Python lists."""
from itertools import product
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


def program():
    source = ["package main", buffer("byte"), buffer("int"), """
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
    source.extend(["func main() {", *calls, "}"])
    return "\n".join(source), cases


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
        source, cases = program()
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
          f"{rejected} matching diagnostics")


if __name__ == "__main__":
    main()
