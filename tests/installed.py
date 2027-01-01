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


def checked_extract(archive, expected, prefix):
    if hashlib.sha256(archive.read_bytes()).hexdigest() != expected:
        raise ValueError("checksum mismatch before installation")
    return extract(archive, prefix)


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


def check_transfer_failure(stable, root, case):
    """The published sender loses ownership at the send, before the next read."""
    assert case["revision"] == "ca03753518510f85020ad01f94372dd147bbca83"
    source = root / "channel-moved.gown"
    body = (stable / "tests/fail" / source.name).read_bytes().replace(b"\r\n", b"\n")
    assert hashlib.sha256(body).hexdigest() == case["rejected"][source.name]
    source.write_bytes(body)
    output = root / ("rejected-transfer" + EXT)
    first = None
    for action in ("check", "emit-llvm", "build", "run"):
        args = ("-o", output) if action == "build" else ()
        result = call(cli(stable), action, source, "--diagnostics", "json", *args,
                      reject=True, GOWN_CLANG=str(root / "absent clang"))
        assert not result.stdout and not output.exists()
        issue = json.loads(result.stderr)
        assert issue["code"] == "E204" and "data" in issue["message"], issue
        assert issue["span"] == {"file": str(source), "line": 7, "column": 10}, issue
        move = issue["related"][0]["span"]
        assert move["file"] == str(source) and move["line"] == 6 and issue["help"], issue
        if first is not None:
            assert issue == first, (action, issue, first)
        first = issue
    print("v1.0.0 channel transfer passed. E204 at 7:10 refers to the send on line 6.")


def consumers(stable):
    """Build the historical sources exactly as pinned, normalizing checkout line endings."""
    cases = json.loads((stable / "tests/contracts/consumers.json").read_text(encoding="utf-8"))
    assert set(cases) == {"v0.1.0", "v0.6.0", "v0.17.0", "v0.19.0", "v0.20.0", "v1.0.0"}
    root = WORK / "older projects"
    root.mkdir()
    for tag, case in cases.items():
        assert re.fullmatch("[0-9a-f]{40}", case["revision"])
        for source, digest in case["files"].items():
            body = (stable / "examples" / source).read_bytes().replace(b"\r\n", b"\n")
            assert hashlib.sha256(body).hexdigest() == digest, (tag, source)
            dest = root / source
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(body)
    gown = cli(stable)

    def build(path, expected, *args):
        exe = root / (path.stem + "-program" + EXT)
        call(gown, "build", path, *args, "-o", exe)
        assert call(exe).stdout == expected
        return exe

    build(root / "local/generic.gown", "42\n4294967295\n1\n7\n4294967295\n",
          "--package", "demo/values=" + str(root / "local/values.gown"))
    build(root / "wait-group.gown", "4\n48\n1\n")
    build(root / "channel-transfer.gown", "65\n0\n")
    check_transfer_failure(stable, root, cases["v1.0.0"])
    build(root / "service.gown", "200\ntext/plain\n42\n0\n")
    payload = b'{"profile":{"name":"Jo","id":42},"values":[1,2],"tags":["x"]}'
    (WORK / "input.json").write_bytes(payload)
    convert = build(root / "convert", f"{len(payload)}\n")
    assert (WORK / "output.json").read_bytes() == payload
    (WORK / "input.json").write_bytes(b'{"profile":{"id":0}}')
    assert call(convert).stdout == "decode config: missing JSON field\n1\n$.profile.name\n"
    assert (WORK / "output.json").read_bytes() == payload

    native = root / "native"
    flags = ("--lib", "--allocator", "external")
    for action, suffix in (("emit-header", ".h"), ("emit-llvm", ".ll")):
        (native / ("native" + suffix)).write_text(call(gown, action, native, *flags).stdout, encoding="utf-8")
    exe = native / ("bridge" + EXT)
    call("clang", "-std=c11", "-O2", "-Wno-override-module", native / "caller.c", native / "native.ll", "-o", exe)
    assert call(exe).stdout == "offsets=0,8,16 size=24 amount=42 callbacks=2 allocations=1 releases=1\n"
    print("Consumers: generic library, worker pool, file converter, HTTP, C bridge and channel transfer, 0 source edits")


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
    stable = checked_extract(archive, sha, WORK / "installed")
    manifest = json.loads((stable / "manifest.json").read_text(encoding="utf-8"))
    version = manifest["version"]
    source = json.loads((stable / "upstream" / version / "source.json").read_text(encoding="utf-8"))
    assert source["tag"] == version and source["repository"] == "https://github.com/golang/go"
    assert source["items"]["02"] == "src/cmd/go/internal/version/version.go"
    assert (stable / "VERSION").read_bytes() == version.encode("ascii")
    assert (stable / "library/gown.version").read_bytes() == (version + "\n").encode("ascii")
    target = TARGETS[platform.system(), platform.machine().lower()]
    assert manifest["target"] == target and manifest["revision"] == os.environ["GITHUB_SHA"]
    assert stable.name == f"gown-{version}-{target}"
    assert all((stable / file).is_file() for file in (
        "GO-LICENSE", "GO-PATENTS", "GO1-LICENSE", "GO1-PATENTS",
        "library/slices/slices.gown", "docs/install.md",
        "compiler/gownc/src/llvm/scheduler/runtime.c", "compiler/gownc/src/llvm/net.c"))
    manual = stable / "docs/gown-one-page.html"
    page = manual.read_text(encoding="utf-8")
    assert f'<span class="version">{version}</span>' in page
    for href in re.findall(r'href="([^"#]+)', page):
        if not href.startswith(("https:", "http:")):
            assert (manual.parent / href).exists(), href
    assert not list(stable.rglob("*.py"))
    gown = cli(stable)
    assert call(gown, "version").stdout == f"gown version {version}\n"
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
    consumers(stable)
    print("Verified archive", archive.name, sha, manifest["revision"])

    # A rejected candidate never reaches extraction or replaces the earlier version.
    corrupt = WORK / archive.name
    corrupt.write_bytes(archive.read_bytes()[:-20])
    try:
        checked_extract(corrupt, sha, WORK / "broken upgrade")
    except ValueError as problem:
        assert "checksum" in str(problem)
    else:
        raise AssertionError("truncated upgrade was accepted")
    assert not (WORK / "broken upgrade").exists() and call(exe).stdout == "42\n"
    other = checked_extract(archive, sha, WORK / "upgrade candidate")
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
    for wrong in ("0.0.1", "go1.0.1", version[2:], "v" + version[2:], version + ".0", version + " "):
        stamp.write_bytes((wrong + "\n").encode("ascii"))
        result = call(cli(other), *args, reject=True)
        assert "incompatible package set" in result.stderr and "matching archive" in result.stderr
        assert not bad.exists()
    stamp.unlink()
    assert "complete gown" in call(cli(other), *args, reject=True).stderr and not bad.exists()
    assert call(gown, "run", app).stdout == call(exe).stdout == "42\n"
    assert call(earlier, "run", app).stdout == "42\n"
    print("Rollback passed: rejected a truncated candidate before extraction")
    print("Installation passed: version, format, test, native output, missing linker, mismatched packages and rollback")


if __name__ == "__main__":
    verify()
