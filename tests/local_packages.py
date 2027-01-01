"""Exercise explicit mappings and local package discovery through all four CLI actions."""
from itertools import product
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
ENTRY = "examples/local/main.gown"
COUNTER = "demo/counter=examples/local/counter.gown"
MATH = "demo/math=examples/local/math.gown"


def run(*args, status=0, env=None):
    p = subprocess.run(args, cwd=ROOT, env=env, text=True, capture_output=True, timeout=30)
    assert p.returncode == status, (args, p)
    return p


def check_failure(work, dependency, line, code, *, entry=ENTRY, flags=None):
    if flags is None:
        flags = ["--package", COUNTER, "--package", f"demo/math={dependency}"]
    message = reject_all(work, entry, flags)
    assert message.startswith(f"{dependency}:{line}:") and code in message, message
    assert "^" in message, message
    return message


def reject_all(work, entry, flags):
    env = dict(os.environ, GOWN_CLANG=str(work / "missing-clang"))
    messages = []
    out = work / "invalid"
    for action in ("check", "emit-llvm", "build", "run"):
        dest = ["-o", out] if action == "build" else []
        p = run(CLI, action, entry, *flags, *dest, status=1, env=env)
        assert not p.stdout and not out.exists(), p
        assert p.stderr, p
        messages.append(p.stderr)
    assert len(set(messages)) == 1
    return messages[0]


def subrange_graph(work):
    root = ROOT / "examples/local"
    entry = root / "regions.gown"
    flags = ["--package-root", root]
    mapped = [item for name in ("region", "window")
              for item in ("--package", f"demo/{name}={root}/demo/{name}.gown")]
    expected = "2\n3\n9\n42\n91\n-4294967297\n10\n42\n92\n2\n3\n2\n4\n206\n187\n5\n2\n3\n187\n2\n"
    run(CLI, "check", entry, *flags)
    assert run(CLI, "run", entry, *flags).stdout == expected
    ir = run(CLI, "emit-llvm", entry, *flags).stdout
    assert ir == run(CLI, "emit-llvm", entry, *mapped).stdout
    module, exe = work / "regions.ll", work / "regions"
    module.write_text(ir)
    for level in ("-O0", "-O2"):
        run(CLANG, level, "-Wno-override-module", module, "-o", exe)
        assert run(exe).stdout == expected, level

    for src, old, new, code in [
        (entry, "r.Cut(3, output, 1)", "r.Cut(1, output, 3)", "E104"),
        (entry, "r.Skip(view, 1)", "r.Skip(view, 3)", "E104"),
        (entry, "println(tail[0])", "println(tail[1])", "E104"),
        (entry, "println(len(sorted))", "data[1]++", "E201"),
        (entry, "println(cap(sorted))", "println(sorted[2])", "E104"),
        (entry, "println(len(body))", "input[2]++", "E201"),
        (entry, "println(cap(body))", "println(body[2])", "E104"),
        (entry, "println(cap(body))", "v := &mut body[:]", "E203"),
        (root / "demo/region.gown", "return head[1:]", "return head[1:4]", "E104"),
        (root / "demo/window.gown", "return src[:3]", "local := []byte{1}; return local[:]", "E205"),
    ]:
        original = src.read_text()
        line = original[:original.index(old)].count("\n") + 1
        bad = work / src.name
        bad.write_text(original.replace(old, new))
        args = flags if src == entry else [*flags, "--package", f"demo/{src.stem}={bad}"]
        check_failure(work, bad, line, code, entry=bad if src == entry else entry, flags=args)
    print("local subranges O0/O2: transitive integer and byte views, 10 located rejections")


def versions(work):
    root = work / "pinned tree"
    folder = root / "demo"
    folder.mkdir(parents=True)
    flags = ["--package-root", root]
    counter = folder / "counter.gown"
    counter.write_text((ROOT / "examples/local/counter.gown").read_text())
    (folder / "math.gown").write_text((ROOT / "examples/local/math.gown").read_text())
    pinned = folder / "math@v2.3.4.gown"
    pinned.write_text("package math\nfunc Add(x, y int) int { return x + y + 1 }\n")
    pin = ["--package-version", "demo/math=v2.3.4"]
    # One import in counter, another in main. Each Add contributes one extra.
    run(CLI, "check", ENTRY, *pin, *flags)
    assert run(CLI, "run", ENTRY, *flags).stdout == "42\n"
    assert run(CLI, "run", ENTRY, *flags, *pin).stdout == "44\n"
    assert run(CLI, "run", ENTRY, "--package", COUNTER, *flags, *pin).stdout == "44\n"
    module = run(CLI, "emit-llvm", ENTRY, *pin, *flags).stdout
    mapped = run(CLI, "emit-llvm", ENTRY, "--package", COUNTER,
                 "--package", f"demo/math={pinned}").stdout
    assert module == mapped
    exe = work / "versioned"
    run(CLI, "build", ENTRY, *flags, *pin, "-o", exe)
    assert run(exe).stdout == "44\n"
    for version, expected in [("v1.0.0", "30\n"), ("v1.1.0", "36\n")]:
        assert run(CLI, "run", "examples/local/versioned.gown", "--package-root", "examples/local",
                   "--package-version", f"demo/pricing={version}").stdout == expected

    # A version that is absent must never fall back to the unversioned source.
    missing = [*flags, "--package-version", "demo/math=v2.3.5"]
    assert "math@v2.3.5.gown" in check_failure(work, counter, 3, "E101", flags=missing)
    linked = folder / "math@v0.0.1.gown"
    linked.symlink_to(pinned)
    assert "symbolic" in check_failure(work, counter, 3, "E101",
                                       flags=[*flags, "--package-version", "demo/math=v0.0.1"])
    pinned.write_text('package math\nimport "demo/counter"\n')
    assert "cycle" in check_failure(work, pinned, 2, "E101", flags=[*flags, *pin])
    pinned.write_text("package math\nfunc bad() { a := []int{1}; b := a; println(len(a)) }\n")
    check_failure(work, pinned, 2, "E204", flags=[*flags, *pin])
    for invalid in [
        pin, [*flags, *pin, *pin], [*flags, *pin, "--package-version", "demo/math=v1.0.0"],
        [*flags, "--package", MATH, *pin], [*flags, *pin, "--package", MATH],
        [*flags, "--package-version", "fmt=v1.0.0"],
        [*flags, "--package-version", "../math=v1.0.0"],
        [*flags, "--package-version", "demo/math"],
    ]:
        p = run(CLI, "emit-llvm", ENTRY, *invalid, status=1)
        assert not p.stdout and p.stderr and "E204" not in p.stderr, p
    for version in ("", "1.2.3", "v1", "v1.2", "v1.0.0.1", "v01.2.3", "v1.0.00",
                    "v1.2.3-rc1", "v0.1.*", "latest", "v1.+2.3", "v1.2.3/../x"):
        p = run(CLI, "emit-llvm", ENTRY, *flags, "--package-version", f"demo/math={version}", status=1)
        assert not p.stdout and "invalid version" in p.stderr, p


def version_graphs(work):
    # The workers share a short name and a dependency. Give the version of
    # each worker a separate decimal place so swapping paths changes the answer.
    root = work / "version graphs"
    paths = {"left": "one/worker", "right": "two/worker", "data": "shared/data"}
    files = {}
    for alias, path in paths.items():
        base = root / path
        base.parent.mkdir(parents=True)
        # The default is valid but observably different from either version.
        for major in (0, 1, 2):
            file = Path(f"{base}@v{major}.0.0.gown" if major else f"{base}.gown")
            if alias == "data":
                code = f"package data\nfunc Value() int {{ return {major} }}\n"
            else:
                extra = major * (10 if alias == "left" else 100)
                code = ('package worker\nimport d "shared/data"\n'
                        f'func Value() int {{ return d.Value() + {extra} }}\n')
            file.write_text(code)
            files[alias, major] = file

    def pins(versions):
        flags = ["--package-root", root, "--package-version", "unused/pkg=v8.0.0"]
        for alias in reversed(paths):
            flags.extend(["--package-version", f"{paths[alias]}=v{versions[alias]}.0.0"])
        return flags

    entry = work / "graph.gown"
    module = work / "graph.ll"
    exe = work / "graph-exe"
    for imports in [("data", "left", "right"), ("right", "left"), ("left", "right", "data")]:
        declarations = "".join(f'    {alias} "{paths[alias]}"\n' for alias in imports)
        expression = " + ".join(f"{alias}.Value()" for alias in imports)
        entry.write_text(f"package main\nimport (\n{declarations})\n"
                         f"func main() {{ println({expression}) }}\n")
        # Package indices in the IR follow first discovery, not flag order.
        order = list(dict.fromkeys([imports[0], "data", *imports[1:]]))
        for left, right, data in product((1, 2), repeat=3):
            versions = dict(left=left, right=right, data=data)
            expected = f"{left * 10 + right * 100 + data * len(imports)}\n"
            mapped = []
            for alias in order:
                mapped.extend(["--package", f"{paths[alias]}={files[alias, versions[alias]]}"])
            flags = pins(versions)
            run(CLI, "check", entry, *flags)
            ir = run(CLI, "emit-llvm", entry, *flags).stdout
            assert ir == run(CLI, "emit-llvm", entry, *mapped).stdout, (imports, versions)
            module.write_text(ir)
            for opt in ("-O0", "-O2"):
                run(CLANG, opt, "-Wno-override-module", module, "-o", exe)
                assert run(exe).stdout == expected, (opt, imports, versions)

        chosen = dict(left=1, right=2, data=1)
        for alias in paths:
            if alias == "data" and imports[0] != "data":
                owner, line = files[imports[0], chosen[imports[0]]], 2
            else:
                owner, line = entry, 3 + imports.index(alias)
            flags = pins({**chosen, alias: 9})
            msg = check_failure(work, owner, line, "E101", entry=entry, flags=flags)
            assert f"{paths[alias]}@v9.0.0.gown" in msg, msg
        flags = pins(dict(left=1, right=2, data="01"))
        assert "invalid version for 'shared/data'" in reject_all(work, entry, flags)
        bad = root / "shared/data@v3.0.0.gown"
        bad.write_text("package data\nfunc Value() int {\n    a := []int{1}\n"
                       "    b := a\n    return len(a)\n}\n")
        msg = check_failure(work, bad, 5, "E204", entry=entry, flags=pins({**chosen, "data": 3}))
        assert f"note: {bad}:4:" in msg, msg
    print("version graphs: 24 selections at O0/O2, 15 rejections across all four CLI actions")


def discovery(work):
    example = ROOT / "examples/local/discovery.gown"
    assert run(CLI, "run", example, "--package-root", example.parent).stdout == "42\n"
    root = work / "source tree"
    demo = root / "demo"
    demo.mkdir(parents=True)
    counter, math = demo / "counter.gown", demo / "math.gown"
    counter.write_text((ROOT / "examples/local/counter.gown").read_text())
    math.write_text((ROOT / "examples/local/math.gown").read_text())
    (demo / "unused.gown").write_bytes(b"\xff")
    flags = ["--package-root", root]
    run(CLI, "check", ENTRY, *flags)
    assert run(CLI, "run", ENTRY, *flags).stdout == "42\n"
    ir = run(CLI, "emit-llvm", ENTRY, *flags).stdout
    assert ir == run(CLI, "emit-llvm", ENTRY, "--package", COUNTER, "--package", MATH).stdout
    exe = work / "discovered"
    run(CLI, "build", ENTRY, *flags, "-o", exe)
    assert run(exe).stdout == "42\n"
    run(CLI, "check", ENTRY, *flags, *flags, status=1)
    run(CLI, "check", ENTRY, "--package-root", math, status=1)
    for command in ("check", "emit-llvm", "build", "run"):
        for flag in ("package", "package-version", "package-root"):
            for prefix in ("-", "--"):
                p = run(CLI, command, ENTRY, *flags, prefix + flag, status=2)
                assert not p.stdout and p.stderr.startswith(
                    f"flag needs an argument: -{flag}\nusage: gown {command} "
                ), p

    math.write_bytes(b"package math\n\xff")
    assert run(CLI, "run", ENTRY, *flags, "--package", MATH).stdout == "42\n"
    check_failure(work, math, 2, "E001", flags=flags)
    math.write_text('package math\nimport "demo/counter"\n')
    assert "cycle" in check_failure(work, math, 2, "E101", flags=flags)
    math.write_text('package math\nfunc bad() {\n a := []int{1}\n b := a\n println(len(a))\n}\n')
    message = check_failure(work, math, 5, "E204", flags=["--package", COUNTER, *flags])
    assert f"note: {math}:4:" in message
    counter.write_text('package counter\nimport "not/found"\n')
    assert "not/found" in check_failure(work, counter, 2, "E101", flags=flags)
    counter.write_text('package counter\nimport "../escape"\n')
    assert "invalid local import" in check_failure(work, counter, 2, "E101", flags=flags)
    # Both targets are ordinary project-local files. Test final and parent links.
    (demo / "linked.gown").symlink_to(math)
    (root / "alias").symlink_to(demo, target_is_directory=True)
    (demo / "folder.gown").mkdir()
    for name, expected in [("demo/linked", "symbolic"), ("alias/math", "symbolic"),
                           ("demo/folder", "regular")]:
        counter.write_text(f'package counter\nimport "{name}"\n')
        assert expected in check_failure(work, counter, 2, "E101", flags=flags)
    # An adjacent file is invisible without the opt-in root.
    entry = root / "main.gown"
    entry.write_text((ROOT / ENTRY).read_text())
    assert "unknown package" in check_failure(work, entry, 4, "E101", entry=entry, flags=[])


def main():
    (ROOT / "target/tmp").mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "target/tmp", prefix="local sources ") as tmp:
        work = Path(tmp)
        discovery(work)
        subrange_graph(work)
        versions(work)
        version_graphs(work)
        flags = ["--package", COUNTER, "--package", MATH]
        run(CLI, "check", ENTRY, *flags)
        assert run(CLI, "run", ENTRY, *flags).stdout == "42\n"
        ir = run(CLI, "emit-llvm", ENTRY, *flags).stdout
        module = work / "app.ll"
        module.write_text(ir)
        exe = work / "native"
        run(CLANG, "-O0", "-Wno-override-module", module, "-o", exe)
        assert run(exe).stdout == "42\n"
        built = work / "built"
        run(CLI, "build", ENTRY, "-o", built, *flags)
        assert run(built).stdout == "42\n"
        source = work / "math.gown"
        source.write_text('''package math
func helper(n int) int { return n * 2 }
func apply(n int, f func(int) int) int { return f(n) }
func Add(a, b int) int {
    return apply(a, helper) + apply(b, func(v int) int { return v + 1 })
}
''')
        # Both importers use Add(a, b) = 2*a + b + 1. Add(19, 19) yields
        # 58 inside counter, then Add(58, 4) yields 121 in main.
        assert run(CLI, "run", ENTRY, *flags[:-1], f"demo/math={source}").stdout == "121\n"
        source.write_text('''package math
func unused() {
    a := []int{1}
    b := a
    println(len(a))
}
''')
        message = check_failure(work, source, 5, "E204")
        assert f"note: {source}:4:" in message and "println(len(a))" in message
        source.write_text('package math\nimport "demo/counter"\n')
        assert "cycle" in check_failure(work, source, 2, "E101")
        source.write_bytes(b"package math\n\xff")
        check_failure(work, source, 2, "E001")
        run(CLI, "check", ENTRY, "--package", "missing-mapping", status=1)
        # Shared JSON scanner helpers must stay available to generated decoders.
        source.write_text("""package math
import "encoding/json"
func Decode(src &[]byte, dst &mut int) error { return json.Unmarshal(src, dst) }
""")
        reader = work / "reader.gown"
        reader.write_text((ROOT / "examples/load-user.gown").read_text().replace(
            "import (", 'import (\n    "demo/math"'
        ))
        args = (reader, "--package", f"demo/math={source}")
        module.write_text(run(CLI, "emit-llvm", *args).stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "7\nJo\n"
        callbacks = ROOT / "examples/local/callbacks.gown"
        dispatch = "demo/dispatch=examples/local/dispatch.gown"
        mappings = ["--package", dispatch, "--package", MATH]
        module.write_text(run(CLI, "emit-llvm", callbacks, *mappings).stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "42\n42\n"
        broken = work / "bad callback.gown"
        broken.write_text(callbacks.read_text().replace("m.Add", "m.hidden"))
        message = check_failure(work, broken, 9, "E101", entry=broken, flags=mappings)
        assert "m.hidden" in message and "local.1" not in message

        generic = ROOT / "examples/local/generic.gown"
        mapping = ["--package", "demo/values=examples/local/values.gown"]
        module.write_text(run(CLI, "emit-llvm", generic, *mapping).stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "42\n4294967295\n1\n7\n4294967295\n"
        forward = work / "forward.gown"
        forward.write_text(generic.read_text().replace("v.At[Item](index, a, b)", "v.Max[Item](a, b)"))
        message = check_failure(work, forward, 20, "E102", entry=forward, flags=mapping)
        assert "v.Max" in message and "choose[bool]" in message
        assert f"note: {forward}:3:" in message and "local.0" not in message
        bad_pair = work / "bad-pair.gown"
        bad_pair.write_text(generic.read_text().replace("lo, _ :=", "lo, _, ok :="))
        check_failure(work, bad_pair, 14, "E102", entry=bad_pair, flags=mapping)
        choose = work / "choose.gown"
        choose.write_text("""package main
import v "demo/values"
func pick(f func(uint32, uint32) uint32) uint32 { return f(0, 4294967295) }
func main() { println(pick(v.Max)) }
""")
        module.write_text(run(CLI, "emit-llvm", choose, *mapping).stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "4294967295\n"
        choose.write_text(choose.read_text().replace("v.Max", "v.Raise"))
        message = check_failure(work, choose, 4, "E102", entry=choose, flags=mapping)
        assert "v.Raise" in message and f"note: {choose}:2:" in message
        choose.write_text("""package main
import v "demo/values"
func pick(f func(int, uint32, uint32) uint32) uint32 { return f(1, 0, 4294967295) }
func main() { println(pick(v.At)) }
""")
        module.write_text(run(CLI, "emit-llvm", choose, *mapping).stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "4294967295\n"
        choose.write_text(choose.read_text().replace("func(int,", "func(uint32,"))
        message = check_failure(work, choose, 4, "E102", entry=choose, flags=mapping)
        assert "v.At" in message and f"note: {choose}:2:" in message
        bad_local = work / "bad-local.gown"
        bad_local.write_text("""package values
func One[T int | bool](a T) T {
    var value T = 1
    return value
}
""")
        message = check_failure(work, bad_local, 3, "E102", entry=generic,
                                flags=["--package", f"demo/values={bad_local}"])
        assert f"note: {bad_local}:2:" in message and "One[bool]" in message
        invalid = work / "constraint.gown"
        invalid.write_text(generic.read_text().replace("v.Max[int64](42, 7)", "v.Max[bool](true, false)"))
        message = check_failure(work, invalid, 7, "E102", entry=invalid, flags=mapping)
        assert "v.Max" in message and f"note: {invalid}:3:" in message
        assert "int | uint32" in message and "local.0" not in message
        records = ROOT / "examples/local/records.gown"
        flags = ["--package", "demo/tickets=examples/local/tickets.gown"]
        module.write_text(run(CLI, "emit-llvm", records, *flags).stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "1\nfirst\n4294967295\n-1\n1\nlast\n7\n"
        invalid.write_text(records.read_text().replace("consume(first)", "consume(first)\n\tfirst.Use()"))
        message = check_failure(work, invalid, 16, "E204", entry=invalid, flags=flags)
        assert "first.Use()" in message and f"note: {invalid}:15:" in message

        # Exercise two generated adapters with distinct record IDs in one program.
        model = work / "model.gown"
        model.write_text("""package model
import "encoding/json"
type Item struct { ID int `json:"id"`; Name string `json:"name"` }
func Read(data &[]byte) Item {
    var item Item
    json.Unmarshal(data, &mut item)
    return item
}
""")
        reader.write_text((ROOT / "examples/load-user.gown").read_text().replace(
            "import (", 'import (\n    "demo/model"'
        ).replace("var u User", "item := model.Read(data)\n\tprintln(item.Name)\n\tvar u User"))
        module.write_text(run(CLI, "emit-llvm", reader, "--package", f"demo/model={model}").stdout)
        for level in ("-O0", "-O2"):
            run(CLANG, level, "-Wno-override-module", module, "-o", exe)
            assert run(exe).stdout == "Jo\n7\nJo\n"
    print("local packages O0/O2: versions, discovery, records, cleanup, JSON, generics, callbacks and located errors passed")


if __name__ == "__main__":
    main()
