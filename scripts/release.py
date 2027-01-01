"""Qualify a single revision. Publication only consumes the qualified files."""
import hashlib
import json
import os
from pathlib import Path
import posixpath
import re
import shutil
import subprocess
import sys
import tarfile

from release_id import check_release_branch, release_id
from verified_release import release_run
from workload import summarize

HOSTS = {"windows-2025": "windows-amd64", "ubuntu-24.04": "linux-amd64", "macos-26": "darwin-arm64"}
DEST = Path("target/distribution")
VERSION = release_id()
PUBLISH_TAG = "go1.27.5"
PUBLISH_REPO = "tsmvision/gown"
INSTALLED = Path("target/installed")
SHARED_TEXT = (
    "docs/gown-one-page.md", "docs/gown-one-page.html", "tests/contracts/consumers.json",
    "examples/native/caller.cpp", "examples/shop/quote_test.gown",
)


def require(ok, problem):
    if not ok:
        raise SystemExit(problem)


def read(*args):
    return subprocess.check_output(args, timeout=120, encoding="utf-8").strip()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect(folder, target, sha):
    name = f"gown-{VERSION}-{target}"
    archive = folder / (name + ".tar.gz")
    check = folder / (archive.name + ".sha256")
    value = digest(archive)
    require(check.read_bytes() == f"{value}  {archive.name}\n".encode(), f"checksum mismatch for {target}")
    with tarfile.open(archive, "r:gz") as reader:
        paths = reader.getnames()
        require(len(set(paths)) == len(paths), f"duplicate archive entries in {target}")
        binary = name + ("/bin/gown.exe" if target == "windows-amd64" else "/bin/gown")
        require(binary in paths and reader.getmember(binary).isfile() and reader.getmember(binary).size > 0,
                f"missing compiler in {target}")
        manifest = json.load(reader.extractfile(name + "/manifest.json"))
        require(all(isinstance(manifest.get(k), str) and manifest[k].strip() for k in ("os", "rust", "clang")),
                f"incomplete toolchain information in {target}")
        for path in SHARED_TEXT:
            key = name + "/" + path
            require(key in paths and reader.getmember(key).isfile()
                    and reader.extractfile(key).read().replace(b"\r\n", b"\n")
                    == Path(path).read_bytes().replace(b"\r\n", b"\n"),
                    f"stale {path} in {target}")
        source = f"upstream/{VERSION}/source.json"
        require(json.load(reader.extractfile(name + "/" + source)) ==
                json.loads(Path(source).read_text(encoding="utf-8")),
                f"incorrect Go source manifest in {target}")
        require(reader.extractfile(name + "/VERSION").read() == VERSION.encode("ascii")
                and reader.extractfile(name + "/library/gown.version").read() == (VERSION + "\n").encode("ascii"),
                f"incorrect release identifier in {target}")
        require(manifest["revision"] == sha and manifest["version"] == VERSION
                and manifest["target"] == target, f"incorrect revision or platform for {target}")
    try:
        medians = summarize(manifest.get("workload"), sha, target)
    except ValueError as problem:
        raise SystemExit(str(problem)) from problem
    return archive, check, dict(manifest, archive=archive.name, sha256=value, medians=medians)


def render_notes(sha, repo, run, reports):
    url = f"https://github.com/{repo}"
    docs = f"{url}/blob/{VERSION}/docs"

    def absolute(match):
        path, _, fragment = match[1].partition("#")
        if path.startswith("https://"):
            return match[0]
        path = posixpath.normpath(posixpath.join("docs", path))
        require(not path.startswith(("/", "../")) and Path(path).is_file(),
                f"unknown release note link: {path}")
        anchor = "#" + fragment if fragment else ""
        return f"]({url}/blob/{VERSION}/{path}{anchor})"

    body = re.sub(r"\]\(([^)]+)\)", absolute, Path("docs/release-notes.md").read_text(encoding="utf-8"))
    require(body.startswith(f"# {VERSION}\n") and "Development snapshot" not in body, "stale release notes")
    links = [f"[{label}]({docs}/{path}.md)" for label, path in
             (("Install and roll back", "install"), ("Compatibility", "compatibility"),
              ("Migration", "migration"), ("Manual", "gown-one-page"))]
    sections = [body.strip(), " · ".join(links),
                f"Built from [\x60{sha}\x60]({url}/commit/{sha}). "
                f"[All platform and installation checks]({url}/actions/runs/{run}) ran on this revision.",
                "## SHA-256", "\n".join(f"- {r['archive']}  \x60{r['sha256']}\x60" for r in reports)]
    return "\n\n".join(sections) + "\n"


def evidence_for(sha, repo, run, reports):
    upstream = json.loads(Path(f"upstream/{VERSION}/source.json").read_text(encoding="utf-8"))
    return dict(source=sha, version=VERSION, run=run, archives=reports,
                checks=f"https://github.com/{repo}/actions/runs/{run}",
                upstream={k: upstream[k] for k in ("repository", "tag", "commit", "tree")})


def prepare(sha, repo, run):
    check_release_branch(os.environ.get("GITHUB_REF", ""), VERSION)
    DEST.mkdir(parents=True)
    reports = []
    for host, target in HOSTS.items():
        folder = INSTALLED / ("gown-" + host)
        archive, check, report = inspect(folder, target, sha)
        for path in (archive, check):
            shutil.copyfile(path, DEST / path.name)
        reports.append(report)
        print("Qualified", report["archive"], report["sha256"], sha)
    evidence = evidence_for(sha, repo, run, reports)
    (DEST / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    (DEST / "notes.md").write_text(render_notes(sha, repo, run, reports), encoding="utf-8")
    verify(sha, repo, run)


def verify(sha, repo, run):
    files = [DEST / "evidence.json"]
    reports = []
    for target in HOSTS.values():
        archive, check, report = inspect(DEST, target, sha)
        reports.append(report)
        files.extend([archive, check])
    evidence = json.loads(files[0].read_text())
    require(evidence == evidence_for(sha, repo, run, reports),
            "release files differ from the verified build")
    notes = (DEST / "notes.md").read_text(encoding="utf-8")
    require(notes == render_notes(sha, repo, run, reports), "release notes differ from this checkout")
    return files


def publication_target(repo, ref, version):
    require(repo == PUBLISH_REPO and version == PUBLISH_TAG and ref == "refs/tags/" + PUBLISH_TAG,
            "wrong release target")
    return PUBLISH_TAG


def check_tag(api, sha, tag):
    require(api("commits/main")["sha"] == sha, "main must identify this checkout")
    ref = api("git/ref/tags/" + tag)
    obj = ref["object"]
    require(ref["ref"] == "refs/tags/" + tag and obj["type"] == "tag", "expected an annotated tag")
    annotation = api("git/tags/" + obj["sha"])
    target = annotation["object"]
    require(annotation["tag"] == tag and target["type"] == "commit" and target["sha"] == sha,
            "the release tag must identify this checkout")


def publish(sha, repo):
    tag = publication_target(repo, os.environ.get("GITHUB_REF"), VERSION)

    def api(path):
        return json.loads(read("gh", "api", f"repos/{repo}/{path}"))

    check_tag(api, sha, tag)
    run = release_run(api, repo, sha, VERSION)
    require(run is not None, "no complete release branch verification")
    subprocess.run(["gh", "run", "download", str(run), "--name", "verified-distribution",
                    "--repo", repo, "--dir", DEST], timeout=120, check=True)
    files = verify(sha, repo, run)
    check_tag(api, sha, tag)
    subprocess.run(["gh", "release", "create", tag, "--repo", repo, "--verify-tag",
                    "--title", VERSION, "--notes-file", DEST / "notes.md", *files],
                   timeout=240, check=True)
    release = api("releases/tags/" + tag)
    assets = {a["name"]: a["digest"] for a in release["assets"]}
    require(assets == {p.name: "sha256:" + digest(p) for p in files}, "published assets differ")
    print("Published and verified", release["html_url"], sha, len(files))


if __name__ == "__main__":
    head = read("git", "rev-parse", "HEAD")
    repository = os.environ["GITHUB_REPOSITORY"]
    if sys.argv[1:] == ["--publish"]:
        publish(head, repository)
    else:
        require(not sys.argv[1:] and head == os.environ["GITHUB_SHA"], "wrong source checkout")
        prepare(head, repository, int(os.environ["GITHUB_RUN_ID"]))
