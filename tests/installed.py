"""Verify a downloaded distribution on a host with no source checkout."""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile

DIST = Path(__file__).resolve().parent
WORK = DIST.parent / "Gown installation tests"
EXT = ".exe" if os.name == "nt" else ""
TARGETS = {("Windows", "amd64"): "windows-amd64", ("Linux", "x86_64"): "linux-amd64",
           ("Darwin", "arm64"): "darwin-arm64"}


def extract(archive, prefix):
    prefix.mkdir()
    with tarfile.open(archive, "r:gz") as reader:
        for member in reader:
            dest = prefix / member.name
            if not dest.resolve().is_relative_to(prefix.resolve()):
                raise ValueError(member.name)
            if member.isdir():
                dest.mkdir(parents=True, exist_ok=True)
                continue
            if not member.isfile():
                raise ValueError(member.name)
            dest.parent.mkdir(parents=True, exist_ok=True)
            with reader.extractfile(member) as src, dest.open("xb") as out:
                shutil.copyfileobj(src, out)
            dest.chmod(member.mode & 0o755)
    return prefix / archive.name[:-7]


def call(*args, reject=False, **settings):
    result = subprocess.run(args, cwd=WORK, capture_output=True, encoding="utf-8", timeout=90,
                            env=dict(os.environ, **settings))
    if result.returncode != int(reject):
        raise AssertionError((args, result.returncode, result.stdout, result.stderr))
    return result


def cli(path):
    return path / "bin" / ("gown" + EXT)


def verify():
    assert not (DIST.parent / "Cargo.toml").exists()
    WORK.mkdir()
    temp = WORK / "tmp"
    temp.mkdir()
    for name in ("TMPDIR", "TEMP", "TMP"):
        os.environ[name] = str(temp)
    archive, = DIST.glob("gown-*.tar.gz")
    sha = hashlib.sha256(archive.read_bytes()).hexdigest()
    assert Path(str(archive) + ".sha256").read_bytes() == f"{sha}  {archive.name}\n".encode()
    stable = extract(archive, WORK / "installed")
    manifest = json.loads((stable / "manifest.json").read_text(encoding="utf-8"))
    version = manifest["version"]
    target = TARGETS[platform.system(), platform.machine().lower()]
    assert manifest["target"] == target and manifest["revision"] == os.environ["GITHUB_SHA"]
    assert stable.name == f"gown-{version}-{target}"
    assert all((stable / file).is_file() for file in (
        "GO-LICENSE", "GO-PATENTS", "library/slices/slices.gown", "docs/install.md",
        "compiler/gownc/src/llvm/scheduler/runtime.c", "compiler/gownc/src/llvm/net.c"))
    manual = stable / "docs/gown-one-page.html"
    page = manual.read_text(encoding="utf-8")
    assert version in page
    for href in re.findall(r'href="([^"#]+)', page):
        if not href.startswith(("https:", "http:")):
            assert (manual.parent / href).exists(), href
    assert not list(stable.rglob("*.py"))
    gown = cli(stable)
    assert call(gown, "--version").stdout.strip() == "gown " + version
    app = WORK / "my app"
    app.mkdir()
    main = app / "main.gown"
    main.write_bytes(b'package main\nfunc   main(){println(answer())}\nfunc answer() int{return 42}\n')
    (app / "answer_test.gown").write_bytes(b'package main\nimport "testing"\n'
                                          b'func TestAnswer(t &mut testing.T){t.Check(answer()==42)}\n')
    earlier = WORK / "gown-0.21.0" / "bin" / ("gown" + EXT)
    earlier.parent.mkdir(parents=True)
    shutil.copyfile(DIST / ("baseline" + EXT), earlier)
    earlier.chmod(0o755)
    assert call(earlier, "--version").stdout.strip() == "gown 0.21.0"
    assert call(earlier, "run", app).stdout == "42\n"
    call(gown, "fmt", app, "--check", reject=True)
    call(gown, "fmt", app)
    call(gown, "fmt", app, "--check")
    assert call(gown, "test", app).stdout == "PASS TestAnswer\n"
    exe = WORK / ("answer" + EXT)
    call(gown, "build", app, "-o", exe)
    assert call(exe).stdout == "42\n"
    print("Verified archive", archive.name, sha, manifest["revision"])

    other = extract(archive, WORK / "upgrade candidate")
    assert call(cli(other), "run", app).stdout == "42\n"
    bad = WORK / ("must not exist" + EXT)
    args = ("build", app, "-o", bad)
    result = call(cli(other), *args, reject=True, GOWN_CLANG=str(WORK / "absent clang"))
    assert "GOWN_CLANG" in result.stderr and not bad.exists()
    unresolved = WORK / "missing symbol.gown"
    unresolved.write_bytes(b'package main\nextern "C" { func missing_test_symbol_71() int }\n'
                           b'func main() { println(missing_test_symbol_71()) }\n')
    call(cli(other), "check", unresolved)
    result = call(cli(other), "build", unresolved, "-o", bad, reject=True)
    assert "missing_test_symbol_71" in result.stdout + result.stderr and "native linker" in result.stderr
    assert not bad.exists()
    stamp = other / "library/gown.version"
    stamp.write_bytes(b"0.0.1\n")
    result = call(cli(other), *args, reject=True)
    assert "incompatible package set" in result.stderr and "matching archive" in result.stderr
    assert not bad.exists()
    stamp.unlink()
    assert "complete gown" in call(cli(other), *args, reject=True).stderr and not bad.exists()
    assert call(gown, "run", app).stdout == call(exe).stdout == "42\n"
    assert call(earlier, "run", app).stdout == "42\n"
    print("Installation passed: version, format, test, native output, missing linker, mismatched packages and rollback")


if __name__ == "__main__":
    verify()
