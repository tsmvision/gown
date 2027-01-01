"""Qualify a single revision. Publication only consumes the qualified files."""
import hashlib
import json
import os
from pathlib import Path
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
        manifest = json.load(reader.extractfile(name + "/manifest.json"))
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


def prepare(sha, repo, run):
    check_release_branch(os.environ.get("GITHUB_REF", ""), VERSION)
    DEST.mkdir(parents=True)
    reports = []
    for host, target in HOSTS.items():
        folder = Path("target/installed") / ("gown-" + host)
        archive, check, report = inspect(folder, target, sha)
        for path in (archive, check):
            shutil.copyfile(path, DEST / path.name)
        reports.append(report)
        print("Qualified", report["archive"], report["sha256"], sha)
    url = f"https://github.com/{repo}"
    evidence = dict(source=sha, version=VERSION, run=run, archives=reports)
    (DEST / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
    links = [f"[{label}]({url}/blob/{VERSION}/docs/{path}.md)" for label, path in
             (("Install and roll back", "install"), ("Compatibility", "compatibility"),
              ("Migration", "migration"), ("Manual", "gown-one-page"))]
    notes = [Path("docs/release-notes.md").read_text().strip(),
             " · ".join(links),
             f"Built from [\x60{sha}\x60]({url}/commit/{sha}). "
             f"[All platform and installation checks]({url}/actions/runs/{run}) ran on this revision.",
             "## SHA-256", "\n".join(f"- {r['archive']}  \x60{r['sha256']}\x60" for r in reports)]
    (DEST / "notes.md").write_text("\n\n".join(notes) + "\n")
    verify(sha, run)


def verify(sha, run):
    files = [DEST / "evidence.json"]
    reports = []
    for target in HOSTS.values():
        archive, check, report = inspect(DEST, target, sha)
        reports.append(report)
        files.extend([archive, check])
    evidence = json.loads(files[0].read_text())
    require(evidence == dict(source=sha, version=VERSION, run=run, archives=reports),
            "release files differ from the verified build")
    notes = (DEST / "notes.md").read_text()
    require(notes.startswith(f"# {VERSION}\n") and f"/blob/{VERSION}/docs/" in notes
            and sha in notes and all(r["sha256"] in notes for r in reports), "incomplete notes")
    return files


def publish(sha, repo):
    tag = "v1.0.0"
    require(repo == "tsmvision/gown" and VERSION == tag
            and os.environ["GITHUB_REF"] == "refs/tags/" + tag, "wrong release target")

    def api(path):
        return json.loads(read("gh", "api", f"repos/{repo}/{path}"))

    require(api("commits/main")["sha"] == sha == api("commits/" + tag)["sha"],
            "main and the release tag must both identify this checkout")
    run = release_run(api, repo, sha, VERSION)
    require(run is not None, "no complete release branch verification")
    subprocess.run(["gh", "run", "download", str(run), "--name", "verified-distribution",
                    "--repo", repo, "--dir", DEST], timeout=120, check=True)
    files = verify(sha, run)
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
