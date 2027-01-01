"""Build isolated drivers with broken library fragments and check the reported source."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
EMBED = "src/embed/open.gown"
CASES = (
    ("E201", "// π\nfunc bad() {\n    buf := []byte{3}\n    ref := &buf\n    buf[0] = 1\n    println(len(ref))\n}\n", 5),
    ("E102", '// π\nfunc bad() {\n    n := 42\n    n = "oops"\n}\n', 4),
    ("E002", "// π\nfunc bad( { return }\n", 2),
)


# One extra rebuild covers four independent failures. HTTP only loads
# a file handler or transport when the corresponding call is present.
ASSISTED = (
    ("src/os/env.gown", "io/ioutil", "", CASES[1]),
    ("src/bufio/writer.gown", "bufio", "", CASES[0]),
    ("src/net/http/transport.gown", "net/http",
     'http.Get("unused", "/")', CASES[0]),
    ("src/net/http/files.gown", "net/http",
     'm := http.NewServeMux()\nm.Handle("/f/", http.FileServer(http.Dir("files")))', CASES[2]),
)


def build(root):
    subprocess.run([os.environ.get("CARGO", "cargo"), "build", "-p", "gown", "--offline", "--locked"],
                   cwd=root, env=dict(os.environ, CARGO_TARGET_DIR=str(root / "target")), timeout=300, check=True)


def verify(root, fragment, package, body, case):
    code, source, line = case
    payload = (root / fragment).read_bytes()
    prefix = payload[:payload.index(source.encode())].count(b"\n")
    caller = f'package main\nimport "{package}"\nfunc probe() {{\n{body}\n}}\nfunc main() {{}}\n'
    (root / "example.gown").write_bytes(caller.encode())
    cli = root / "target/debug" / ("gown.exe" if os.name == "nt" else "gown")
    output = root / ("rejected.exe" if os.name == "nt" else "rejected")
    for action in ("check", "emit-llvm", "build", "run"):
        flags = ["-o", output] if action == "build" else []
        for mode in ("text", "json"):
            p = subprocess.run([cli, action, "-diagnostics=" + mode, *flags, "example.gown"],
                               capture_output=True, encoding="utf-8", cwd=root, timeout=45)
            assert p.returncode == 1 and not p.stdout and not output.exists(), p
            assert "example.gown" not in p.stderr, p
            if mode == "text":
                assert p.stderr.startswith(f"{fragment}:{prefix + line}:") and code in p.stderr, p
                assert source.splitlines()[line - 1].strip() in p.stderr, p
                if code == "E201":
                    assert f"last used at line {prefix + 6}" in p.stderr, p
                    assert all(f"{fragment}:{prefix + n}:" in p.stderr for n in (4, 6)), p
            else:
                error = json.loads(p.stderr)
                assert error["code"] == code and error["span"]["file"] == fragment, p
                assert error["span"]["line"] == prefix + line, p
                if code == "E201":
                    assert [item["span"]["line"] for item in error["related"]] == [prefix + 4, prefix + 6], p
                    assert all(item["span"]["file"] == fragment for item in error["related"]), p


def run():
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="bundled source ", dir=ROOT / "target") as work:
        root = Path(work)
        for path in ("Cargo.toml", "Cargo.lock", "VERSION", "cmd/gown/Cargo.toml", "compiler/gownc/Cargo.toml"):
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / path, root / path)
        for path in ("src", "compiler/gownc/src", "cmd/gown/src"):
            shutil.copytree(ROOT / path, root / path)
        for case in CASES:
            (root / EMBED).write_bytes(case[1].encode())
            build(root)
            verify(root, EMBED, "embed", "", case)
        shutil.copyfile(ROOT / EMBED, root / EMBED)
        for fragment, _, _, case in ASSISTED:
            path = root / fragment
            # Keep package declarations, imports and signatures intact.
            path.write_bytes(path.read_bytes() + b"\n" + case[1].encode())
        build(root)
        for fragment, package, body, case in ASSISTED:
            verify(root, fragment, package, body, case)
    print("Bundled syntax, type and borrow errors reported the original file on four actions and two formats")


if __name__ == "__main__":
    run()
