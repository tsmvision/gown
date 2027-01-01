"""Check offline resolution, native execution and original file coordinates."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from installed import assert_test_pass

ROOT = Path(__file__).resolve().parents[1]
SAMPLE = ROOT / "examples/shop"
OUTPUT = "10\n20\n21\n30\n31\n42\n"


def invoke(*args, reject=False):
    env = os.environ.copy()
    if reject:
        env["GOWN_CLANG"] = str(ROOT / "target/missing-linker")
    p = subprocess.run(args, cwd=ROOT, env=env, capture_output=True,
                       encoding="utf-8", timeout=60)
    if p.returncode != int(reject):
        raise AssertionError((args, p.returncode, p.stdout[:150], p.stderr))
    return p


def check_inputs(cli, work):
    roots = [work / "alpha project", work / "different/location"]
    for root in roots:
        shutil.copytree(SAMPLE, root)
        invoke(cli, "check", root)
    ir = [invoke(cli, "emit-llvm", root).stdout for root in roots]
    assert ir[0] == ir[1] and ir[0].count("call void @gown.local.1.init.") == 1
    root = roots[0]
    # Directory enumeration must be independent of creation order and junk.
    (root / ".hidden.gown").write_bytes(b"\xff")
    (root / "_scratch.gown").write_bytes(b"\xff")
    (root / "unused_test.gown").write_bytes(b"\xff")
    (root / "vendor/price.gown").write_bytes(b"\xff")
    assert invoke(cli, "emit-llvm", root).stdout == ir[1]
    pin = ["--package-version", "vendor/price=v2.3.4"]
    assert invoke(cli, "emit-llvm", root, *pin).stdout == ir[1]
    # An explicit unpinned file can replace a directory inside the module.
    mapped = root / "override/order.gown"
    mapped.parent.mkdir()
    mapped.write_text("package order\nconst Fee=3\ntype Cart[T int] struct{N T}\n"
                      "func(c &Cart[T]) Total() int{return c.N*13}\n")
    override = invoke(cli, "emit-llvm", root, "--package", f"demo/shop/order={mapped}")
    assert "i64 20)" not in override.stdout and "i64 31)" in override.stdout
    return roots


def failures(cli, work):
    root = work / "bad"
    shutil.copytree(SAMPLE, root)
    order = root / "order"
    manifest = root / "gown.mod"
    original = manifest.read_text()
    method = order / "methods.gown"
    current = method.read_text()
    dep = root / "vendor/price@v2.3.4/gown.mod"
    original_dep = dep.read_text()
    errors = 0

    def fail(needle, *flags):
        nonlocal errors
        output = work / "unexpected"
        messages = []
        for action in ("check", "emit-llvm", "build", "run"):
            extra = ["-o", output] if action == "build" else []
            p = invoke(cli, action, root, *flags, *extra, reject=True)
            assert not output.exists() and not p.stdout and needle in p.stderr, (needle, p)
            assert "missing-linker" not in p.stderr
            messages.append(p.stderr)
        assert len(set(messages)) == 1
        errors += 1
        return messages[0]

    for suffix, message in [
        ("require vendor/price v2.3.5", "multiple versions"),
        ("require tools/other latest", "exact dependency version"),
        ("require ../escape v1.0.0", "invalid or reserved"),
        ("module other/app", "duplicate module"),
        ("require demo/shop/order v1.0.0", "local package"),
        ("require example.io/tool v1.0.0 // comment\nreplace x y", "expected module"),
    ]:
        manifest.write_text(original + suffix + "\n")
        fail(message)
    manifest.write_text(original)
    fail("multiple versions", "--package-version", "vendor/price=v9.9.9")
    fail("choose either", "--package", f"vendor/price={method}")
    fail("escapes", "--package", f"demo/shop/order={SAMPLE / 'order/cart.gown'}")
    dep.write_text(original_dep + "require vendor/other v1.0.0\n")
    fail("conflicting requirement")
    dep.write_text(original_dep)
    for body, message in [
        ("package order\nfunc broken() {\n  b := []byte{1}\n  moved := b\n  println(len(b))\n}\n",
         f"{method}:5:"),
        ("package order\nfunc bad(){\n  n:=1\n  r:=&n\n  n++\n  println(*r)\n}\n","last used at line 6"),
        ("package order\nfunc f(){}\nfunc f(){}\n", f"{method}:3:"),
        ("package order\nimport \"demo/shop/order\"\n", "cycle"),
        ("package order\nimport \"../../other\"\n", "invalid local import"),
        ("package wrong\n", "does not match"),
        ("package order\nfunc init(x int) {}\n", "expected func init()"),
        ("package order\nfunc init() { init() }\n", "E101"),
        ("package order\nfunc x(){", f"{method}:3:"),
    ]:
        method.write_text(body)
        error = fail(message)
        if "moved :=" in body:
            assert "E204" in error and f"note: {method}:4:" in error
        if message == "cycle":
            assert f"{method}:2:8: E101: import cycle through demo/shop/order -> demo/shop/order" in error, error
        if "wrong" in body:
            assert f"note: {order / 'cart.gown'}:1:" in error
    method.write_bytes(b"package order\n\xff")
    fail(f"{method}:2:1: E001")
    method.write_text(current)
    (root / "vendor/price@v2.3.4.gown").write_text("package price\n")
    fail("ambiguous package")
    (root / "vendor/price@v2.3.4.gown").unlink()
    if os.name != "nt":
        (order / "alias.gown").symlink_to(SAMPLE / "order/cart.gown")
        fail("symbolic links")
    return errors


def check_repository_tags(cli, work):
    root = work / "offline tags"
    folder = root / "example.org"
    folder.mkdir(parents=True)
    entry = work / "repository.gown"
    flags = ["--package-root", root]

    def use(name):
        entry.write_text(f'package main\nimport "{name}"\nfunc main() {{ println(counter.Value()) }}\n')

    def source(file, value):
        file.write_text(f"package counter\nfunc Value() int {{ return {value} }}\n")

    def expect(value, *extra):
        p = invoke(cli, "run", entry, *flags, *extra)
        assert p.stdout == f"{value}\n", p

    def reject(reason):
        output = work / ("snapshot.exe" if os.name == "nt" else "snapshot")
        errors = []
        for action in ("check", "emit-llvm", "build", "run"):
            extra = ["-o", output] if action == "build" else []
            p = invoke(cli, action, entry, *flags, *extra, reject=True)
            assert not p.stdout and not output.exists() and reason in p.stderr, p
            assert "missing-linker" not in p.stderr
            errors.append(p.stderr)
        assert len(set(errors)) == 1

    path = "example.org/counter"
    use(path)
    plain = folder / "counter.gown"
    tagged = folder / "counter@go1.gown"
    source(plain, 1)
    source(folder / "counter@go1.0.1.gown", 2)
    other = folder / "counter@GO1.gown"
    source(other, 3)
    expect(1)
    other.unlink()
    source(tagged, 4)
    expect(4)
    source(folder / "counter@v1.2.3.gown", 5)
    expect(5, "--package-version", f"{path}=v1.2.3")
    expect(1, "--package", f"{path}={plain}")
    multi = folder / "counter@go1"
    multi.mkdir()
    source(multi / "counter.gown", 6)
    reject("ambiguous package")
    tagged.unlink()
    expect(6)
    if os.name != "nt":
        tagged.symlink_to(plain)
        reject("symbolic links")
        tagged.unlink()
    for name, reason in [
        ("counter", "doesn't contain a slash"),
        ("local/counter", "doesn't contain a hostname"),
    ]:
        use(name)
        file = root / f"{name}@go1.gown"
        file.parent.mkdir(exist_ok=True)
        source(file, 7)
        reject(reason)
        source(root / f"{name}.gown", 8)
        expect(8)
    use(path)
    manifest = root / "gown.mod"
    manifest.write_text("module shop\n")
    reject("missing exact requirement")
    manifest.write_text("module shop\nrequire example.org/counter v1.2.3\n")
    expect(5)


def run(cli, work):
    check_repository_tags(cli, work)
    roots = check_inputs(cli, work)
    for i, root in enumerate(roots):
        assert invoke(cli, "run", root).stdout == OUTPUT
        output = work / (f"shop {i}" + (".exe" if os.name == "nt" else ""))
        invoke(cli, "build", root, "-o", output)
        assert invoke(output).stdout == OUTPUT
    assert_test_pass(invoke(cli, "test", "-v", roots[1]).stdout, "demo/shop",
                     cases=[("TestQuote", "10\n20\n21\n30\n31\n")])
    assert_test_pass(invoke(cli, "test", roots[1]).stdout, "demo/shop")
    errors = failures(cli, work)
    print(f"Modules: two checkouts, identical IR, 2 native run/build pairs, {errors} rejections on four commands")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="modules ") as tmp:
        run(Path(sys.argv[1]).resolve(), Path(tmp))
