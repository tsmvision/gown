"""Build an offline, versioned desktop distribution in a clean checkout."""
from fnmatch import fnmatchcase
import hashlib
import json
import os
from pathlib import Path
import platform
import posixpath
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
    "upstream/*/source.json", "upstream/*/stdlib.json", "src", "examples", "tests/pass", "tests/fail", "tests/platform/*.gown",
    "tests/data", "tests/contracts/consumers.json", "compiler/gownc/src/llvm/scheduler",
    "compiler/gownc/src/llvm/net.c", "docs/*.md", "docs/gown-one-page.html",
)


def archive_source(path):
    """Match the repository-relative paths copied into an offline installation."""
    return not path.startswith("docs/history/") and any(
        path.startswith(spec + "/") or fnmatchcase(path, spec) for spec in ARCHIVE_SOURCES
    )


def archive_markdown(text, source, dest, included, revision):
    """Keep installed links local and point source-only references at the exact commit."""
    def rewrite(match):
        if not match[1] or match[2].startswith(("https://", "http://", "#")):
            return match[0]
        name, sep, anchor = match[2].partition("#")
        path = posixpath.normpath(posixpath.join(posixpath.dirname(source), name))
        if path.startswith(("/", "../")) or path == ".." or "\\" in path:
            raise ValueError(f"invalid package link in {source}: {name}")
        if path in included:
            if source == dest:
                return match[0]
            href = posixpath.relpath(path, posixpath.dirname(dest) or ".")
        else:
            target = ROOT / path
            if not target.exists():
                raise ValueError(f"missing package link in {source}: {name}")
            kind = "tree" if target.is_dir() else "blob"
            href = f"https://github.com/tsmvision/gown/{kind}/{revision}/{path}"
        return match[1] + href + sep + anchor + ")"

    return re.sub(r"```.*?```|`[^`\n]*`|(\[[^\]\n]*\]\()([^)]+)\)", rewrite, text, flags=re.S)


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
    assert output(binary, "version") == f"gown version {version} {target.replace('-', '/')}"
    DIST.mkdir(parents=True)
    stage = ROOT / "target/package" / name
    (stage / "bin").mkdir(parents=True)
    shutil.copy2(binary, stage / "bin" / binary.name)
    tracked = output("git", "ls-files", *ARCHIVE_SOURCES).splitlines()
    included = {p for p in tracked if archive_source(p)} | {"VERSION"}
    for path in sorted(included):
        dest = stage / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        if path.startswith("docs/") and path.endswith(".md"):
            text = (ROOT / path).read_text(encoding="utf-8")
            dest.write_text(archive_markdown(text, path, path, included, revision), encoding="utf-8")
        else:
            shutil.copyfile(ROOT / path, dest)
    manual = stage / "docs/gown-one-page.html"
    for href in re.findall(r'href="([^"#]+)', manual.read_text(encoding="utf-8")):
        if not href.startswith(("https:", "http:")):
            dest = (manual.parent / href).resolve()
            if not dest.is_relative_to(stage.resolve()) or not dest.exists():
                raise SystemExit(f"missing offline manual reference: {href}")
    (stage / "library").mkdir()
    (stage / "library/gown.version").write_bytes((version + "\n").encode())
    for notice in ("LICENSE", "PATENTS"):
        shutil.copyfile(stage / "src/slices" / notice, stage / ("GO-" + notice))
        shutil.copyfile(ROOT / "upstream/go1.0.1" / notice, stage / ("GO1-" + notice))
    install = (ROOT / "docs/install.md").read_text(encoding="utf-8")
    (stage / "INSTALL.md").write_text(
        archive_markdown(install, "docs/install.md", "INSTALL.md", included, revision), encoding="utf-8")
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
