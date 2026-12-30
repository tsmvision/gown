"""Cross-check borrowed integer record layouts against the host C compiler."""
from itertools import product
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
LAYOUTS = [ts for count in range(1, 7) for ts in product(("uint32", "int64"), repeat=count)]


def fields(types):
    return "; ".join(f"v{i} {ty}" for i, ty in enumerate(types))


def reject(path, source, location, reason):
    path.write_text(source)
    messages = []
    for action in ("check", "emit-llvm"):
        p = subprocess.run([CLI, action, path, "--lib"], text=True, capture_output=True, timeout=15)
        if (p.returncode != 1 or p.stdout or not p.stderr.startswith(f"{path}:{location}:")
                or reason not in p.stderr):
            raise SystemExit(f"{action} expected {location} and {reason}\n{source}\n{p.stderr}")
        messages.append(p.stderr)
    if messages[0] != messages[1]:
        raise SystemExit(f"inconsistent diagnostics\n{source}")


def rejections(path):
    for count in range(1, 7):
        types = ("int64", "uint32") * 3
        header = f"package layouts\n@repr(C)\ntype Item struct {{ {fields(types[:count])} }}\n"
        reject(path, header + 'export "C" func send(a Item) {}\n',
               "4:22: E301", "passed by reference")
        reject(path, header.replace("@repr(C)", "") + 'export "C" func send(a &Item) {}\n',
               "4:22: E301", "no C layout guarantee")
        reject(path, header + '''extern "C" { func visit(a &mut Item, b &Item) }
func send(a &mut Item) {
    visit(a, a)
}
''', "6:5: E201", "overlapping arguments")


def generate():
    types, imports, bodies, probes = [], [], [], []
    host = ["#include <stdint.h>", "#include <stddef.h>", "#include <assert.h>",
            "#include <string.h>"]
    tests = []
    for index, layout in enumerate(LAYOUTS):
        name = f"Record{index}"
        types += ["@repr(C)", f"type {name} struct {{ {fields(layout)} }}"]
        imports.append(f"func host{index}(p &mut {name})")
        inputs = [(2**32 - 1 - i if t == "uint32" else -(2**33) - i)
                  for i, t in enumerate(layout)]
        changed = [(2**31 + i if t == "uint32" else -(2**34) - i)
                   for i, t in enumerate(layout)]
        result = " + ".join(f"int64(p.v{i})" for i in range(len(layout)))
        literal = ", ".join(f"v{i}: {x}" for i, x in enumerate(inputs))
        bodies += [f'export "C" func bridge{index}(p &mut {name}, src &{name}) int64 {{',
                   "*p = *src", f"return update{index}(p)", "}",
                   f'export "C" func local{index}() int64 {{',
                   f"p := {name}{{{literal}}}", f"return update{index}(&mut p)", "}",
                   f"func update{index}(p &mut {name}) int64 {{"]
        bodies.extend(f"p.v{i}++" for i in range(len(layout)))
        bodies += [f"host{index}(p)", f"return {result}", "}"]

        record = f"%record.{index}"
        # A byte followed by this record exposes its ABI alignment. The next
        # element and individual field addresses use Gown's actual LLVM types.
        positions = [f"{record}, ptr %p, i32 1",
                     f"{{ i8, {record} }}, ptr %p, i32 0, i32 1"]
        positions.extend(f"{record}, ptr %p, i32 0, i32 {i}" for i in range(len(layout)))
        probes.append(f"define void @positions{index}(ptr %p, ptr %output) {{")
        for i, expr in enumerate(positions):
            probes.extend([f"  %v{i} = getelementptr {expr}",
                           f"  %a{i} = getelementptr ptr, ptr %output, i32 {i}",
                           f"  store ptr %v{i}, ptr %a{i}"])
        probes += ["  ret void", "}"]

        host.append("typedef struct {")
        host.extend(f"    {ty}_t v{i};" for i, ty in enumerate(layout))
        host += [f"}} {name};",
                 f"void positions{index}({name} *, void **);",
                 f"int64_t bridge{index}({name} *, const {name} *);",
                 f"int64_t local{index}(void);",
                 f"void host{index}({name} *p) {{",
                 f"    assert((uintptr_t)p % _Alignof({name}) == 0);"]
        for i, (ty, n) in enumerate(zip(layout, inputs)):
            expected = (n + 1) % 2**32 if ty == "uint32" else n + 1
            host += [f"    assert(p->v{i} == {expected});", f"    p->v{i} = {changed[i]};"]
        # Supply every pure uint32 record at an address with only four-byte
        # alignment, irrespective of array stride.
        narrow = all(t == "uint32" for t in layout)
        prefix = "uint32_t pad;" if narrow and len(layout) % 2 == 0 else ""
        host += ["}", f"static void test{index}(void) {{",
                 f"    _Alignas(8) struct {{ {prefix} {name} a[3]; }} box;",
                 "    memset(&box, 0xA5, sizeof(box));",
                 f"    {name} *p = &box.a[1];",
                 f"    assert((uintptr_t)p % 8 == {4 if narrow else 0});",
                 f"    void *positions[{len(positions)}];",
                 f"    positions{index}(p, positions);",
                 "    assert(positions[0] == &box.a[2]);",
                 f"    assert(positions[1] == (unsigned char *)p + _Alignof({name}));"]
        host.extend(f"    assert(positions[{i+2}] == &p->v{i});" for i in range(len(layout)))
        host += [f"    {name} src = {{ {', '.join(map(str, inputs))} }};",
                 "    unsigned char guard[sizeof(*p)];",
                 "    memset(guard, 0xA5, sizeof guard);",
                 f"    assert(bridge{index}(p, &src) == {sum(changed)});",
                 "    assert(!memcmp(guard, &box.a[0], sizeof guard));",
                 "    assert(!memcmp(guard, &box.a[2], sizeof guard));"]
        for i in range(len(layout)):
            host += [f"    assert(src.v{i} == {inputs[i]});", f"    assert(p->v{i} == {changed[i]});"]
        host += [f"    assert(local{index}() == {sum(changed)});", "}"]
        tests.append(f"    test{index}();")
    gown = ["package layouts", *types, 'extern "C" {', *imports, "}", *bodies]
    host += ["int main(void) {", *tests, "    return 0;", "}"]
    return tuple("\n".join(lines) + "\n" for lines in (gown, probes, host))


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="layouts-") as tmp:
        src, ir, host, exe = (Path(tmp) / name for name in ("records.gown", "records.ll", "host.c", "test"))
        rejections(src)
        print("record ABI: 12 layout and 6 alias rejections passed", flush=True)
        gown, probes, oracle = generate()
        src.write_text(gown)
        host.write_text(oracle)
        subprocess.run([CLI, "check", src, "--lib"], check=True, timeout=30)
        module = subprocess.check_output([CLI, "emit-llvm", src, "--lib"], text=True, timeout=30)
        ir.write_text(module + "\n" + probes)
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-std=c11", "-Wno-override-module", "-Wall",
                            "-Wextra", "-Werror", host, ir, "-o", exe], check=True, timeout=90)
            subprocess.run([exe], check=True, timeout=10)
            print(f"record ABI {level}: {len(LAYOUTS)} layouts, {sum(map(len, LAYOUTS))} offsets, "
                  "alignment, stride, guards and two call paths passed", flush=True)


if __name__ == "__main__":
    main()
