"""Generate independent array, buffer and view bounds expectations."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")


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
                yield body, outcomes, n

    for n in (0, 1, 4, 16):
        for mutate, value in (("data = append(data, 171)", 171),
                              ("data = make([]byte, end + 1)", 0)):
            start = f"data := make([]byte, size)\n    end := len(data)"
            body = (f"{start}\n    if flag {{ {mutate} }} else {{ data = append(data, 19) }}"
                    "\n    v := data[:]\n    println(v[end])")
            yield body, (value, 19), n

    for bound in ("len", "cap"):
        for variant in ("data", "v"):
            yield (f"data := make([]byte, size)\n    v := data[:]\n    end := {bound}(v)"
                   f"\n    println({variant}[end])"), None, 0


def check_rejection(path, source):
    path.write_text(source)
    line = next(i for i, row in enumerate(source.splitlines(), 1) if "println(" in row)
    messages = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path], text=True, capture_output=True, timeout=10)
        if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:{line}:")
                or "E104:" not in p.stderr):
            raise SystemExit(f"{action} expected E104 at line {line}\n{source}\n{p.stderr}")
        messages.append(p.stderr)
    if messages[0] != messages[1]:
        raise SystemExit(f"diagnostics differ\n{source}\n{messages}")


def main():
    sources, calls, expected = [], [], []
    rejected = 0
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bounds-") as tmp:
        work = Path(tmp)
        path, module, exe = work / "input.gown", work / "app.ll", work / "native"
        for number, (body, outcomes, size) in enumerate(cases()):
            function = f"func probe{number}(flag bool, size int) {{\n    {body}\n}}\n"
            if outcomes is None:
                check_rejection(path, "package main\n" + function + "func main() {}\n")
                rejected += 1
                continue
            sources.append(function)
            for flag, value in zip(("true", "false"), outcomes):
                calls.append(f"probe{number}({flag}, {size})")
                expected.append(str(value))
        path.write_text("package main\n" + "".join(sources) + "func main() {\n"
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
          f"{rejected} rejected with matching E104 locations")


if __name__ == "__main__":
    main()
