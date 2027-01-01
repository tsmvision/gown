"""Build an offline, versioned desktop distribution in a clean checkout."""
from fnmatch import fnmatchcase
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile

from release_id import check_release_branch, release_id
from workload import summarize

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "target/dist"
EXT = ".exe" if os.name == "nt" else ""
TARGETS = {("Windows", "amd64"): "windows-amd64", ("Linux", "x86_64"): "linux-amd64",
           ("Darwin", "arm64"): "darwin-arm64"}


ARCHIVE_SOURCES = (
    "upstream/*/source.json", "library", "examples", "tests/pass", "tests/fail", "tests/platform/*.gown",
    "tests/data", "tests/contracts/consumers.json", "compiler/gownc/src/llvm/scheduler",
    "compiler/gownc/src/llvm/net.c", "docs/*.md", "docs/gown-one-page.html",
)


def archive_source(path):
    """Match the repository-relative paths copied into an offline installation."""
    return not path.startswith("docs/history/") and any(
        path.startswith(spec + "/") or fnmatchcase(path, spec) for spec in ARCHIVE_SOURCES
    )


def output(*cmd):
    return subprocess.check_output(cmd, cwd=ROOT, encoding="utf-8", timeout=60).strip()


def package():
    target = TARGETS[platform.system(), platform.machine().lower()]
    revision = output("git", "rev-parse", "HEAD")
    if revision != os.environ["GITHUB_SHA"] or output("git", "status", "--porcelain", "--untracked-files=no"):
        raise SystemExit("Expected an unmodified release revision")
    version = release_id()
    check_release_branch(os.environ.get("GITHUB_REF", ""), version)
    name = f"gown-{version}-{target}"
    subprocess.run(["cargo", "build", "--workspace", "--release", "--locked", "--offline"],
                   cwd=ROOT, timeout=300, check=True)
    binary = ROOT / "target/release" / ("gown" + EXT)
    assert output(binary, "--version") == "gown " + version
    assert output(binary, "version") == "gown version " + version
    DIST.mkdir(parents=True)
    stage = ROOT / "target/package" / name
    (stage / "bin").mkdir(parents=True)
    shutil.copy2(binary, stage / "bin" / binary.name)
    tracked = output("git", "ls-files", *ARCHIVE_SOURCES).splitlines()
    for path in tracked:
        if not archive_source(path):
            continue
        dest = stage / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / path, dest)
    manual = stage / "docs/gown-one-page.html"
    for href in re.findall(r'href="([^"#]+)', manual.read_text(encoding="utf-8")):
        if not href.startswith(("https:", "http:")):
            dest = (manual.parent / href).resolve()
            if not dest.is_relative_to(stage.resolve()) or not dest.exists():
                raise SystemExit(f"missing offline manual reference: {href}")
    (stage / "library/gown.version").write_bytes((version + "\n").encode())
    shutil.copyfile(ROOT / "VERSION", stage / "VERSION")
    for notice in ("LICENSE", "PATENTS"):
        shutil.copyfile(stage / "library/slices" / notice, stage / ("GO-" + notice))
        shutil.copyfile(ROOT / "upstream/go1.0.1" / notice, stage / ("GO1-" + notice))
    shutil.copyfile(stage / "docs/install.md", stage / "INSTALL.md")
    measurements = json.loads((ROOT / "target/workload.json").read_text(encoding="utf-8"))
    summarize(measurements, revision, target)
    manifest = dict(version=version, target=target, revision=revision, os=platform.platform(),
                    workload=measurements,
                    rust=output("rustc", "--version"), clang=output("clang", "--version").splitlines()[0])
    (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    archive = DIST / (name + ".tar.gz")
    with tarfile.open(archive, "x:gz") as writer:
        writer.add(stage, arcname=name)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    (DIST / (archive.name + ".sha256")).write_bytes(f"{digest}  {archive.name}\n".encode())
    shutil.copyfile(ROOT / "tests/installed.py", DIST / "installed.py")
    shutil.copyfile(ROOT / "target/baseline-build/debug" / binary.name, DIST / ("baseline" + EXT))
    print("Packaged", archive.name, digest, revision)


if __name__ == "__main__":
    package()
