"""Check cleanup for every subset of three owned results on two control paths."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

from memory import instrument

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
HEAD = """package main

@drop(Finish)
type Ticket struct { id int; label string }

func (t &Ticket) Finish() { println(t.id) }

func batch(early bool) (Ticket, Ticket, Ticket, bool) {
    println(10)
    return Ticket{id: 1, label: "a"}, Ticket{id: 2, label: "b"}, Ticket{id: 3, label: "c"}, early
}

func consume(t Ticket) {}
"""
INDICES = (1, 2, 3)


def bindings(keep):
    return ", ".join(f"v{i}" if i in keep else "_" for i in INDICES)


def accepted(mask, keep):
    # The early branch transfers its first retained owner into a separate call.
    move = f"consume(v{keep[0]})" if keep else ""
    code = f"""
func test{mask}(early bool) {{
    if {bindings(keep)}, ok := batch(early); ok {{
        println(20)
        {move}
        println(21)
        return
    }} else {{
        println(30)
    }}
    println(31)
}}
"""
    discarded = [n for n in reversed(INDICES) if n not in keep]
    # A result has exactly one of three lifetimes: immediate, until the
    # consumer returns, or until control exits the conditional.
    early = [10, *discarded, 20, *keep[:1], 21, *reversed(keep[1:])]
    joined = [10, *discarded, 30, *reversed(keep), 31]
    return code, early + joined


def rejected(keep, n):
    names = bindings(keep)
    yield HEAD + f"""
func main() {{
    if {names}, ok := batch(true); ok {{
        consume(v{n})
        println(v{n}.id)
    }}
}}
""", "E204", "println(v"
    yield f"""package main
func buffers() ([]int, []int, []int, bool) {{
    return []int{{1}}, []int{{2}}, []int{{3}}, true
}}
func escape(src &[]int) &[]int {{
    if {names}, ok := buffers(); ok {{
        return v{n}[:]
    }}
    return src[:]
}}
func main() {{}}
""", "E205", "return v"


def reject(path, source, code, marker):
    path.write_text(source)
    line = next(i for i, row in enumerate(source.splitlines(), 1) if marker in row)
    reports = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path], capture_output=True, text=True, timeout=10)
        if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:{line}:")
                or f"{code}:" not in p.stderr or "note:" not in p.stderr):
            raise SystemExit(f"expected {code} at line {line}\n{source}\n{p.stderr}")
        reports.append(p.stderr)
    if reports[0] != reports[1]:
        raise SystemExit(f"diagnostics differ\n{source}\n{reports}")


def main():
    (ROOT / "target/tmp").mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "target/tmp", prefix="owners-") as tmp:
        path, module, exe = [Path(tmp) / name for name in ("owners.gown", "owners.ll", "owners")]
        functions, calls, expected = [HEAD], [], []
        failures = 0
        for mask in range(8):
            keep = [n for n in INDICES if mask & (1 << (n - 1))]
            body, events = accepted(mask, keep)
            functions.append(body)
            expected.extend(map(str, events))
            calls.extend([f"test{mask}(true)", f"test{mask}(false)"])
            for n in keep:
                for source, code, marker in rejected(keep, n):
                    reject(path, source, code, marker)
                    failures += 1
        path.write_text("".join(functions) + "\nfunc main() {\n" + "\n".join(calls) + "\n}\n")
        subprocess.run([CLI, "check", path], timeout=15, check=True)
        ir = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                     text=True, timeout=15)
        module.write_text(instrument(ir))
        owners = len(calls) * len(INDICES)
        expected.append(f"acquired={owners} released={owners} resized=0")
        env = dict(os.environ)
        env.pop("GOWN_TEST_FAIL", None)
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", module, ROOT / "tests/memory.c",
                            "-o", exe], check=True, timeout=45)
            actual = subprocess.check_output([exe], env=env, timeout=15, text=True).splitlines()
            if actual != expected:
                raise SystemExit(f"{level} cleanup mismatch\nexpected {expected}\nobserved {actual}")
    print(f"result cleanup O0/O2: {len(calls)} paths, {owners} releases, {failures} located rejections")


if __name__ == "__main__":
    main()
