"""Check the provenance of an offline archive independently of its checksum."""
from contextlib import redirect_stdout
from copy import deepcopy
import hashlib
import io
import json
from pathlib import Path
from unittest.mock import patch
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from package import archive_markdown
import release
from release import VERSION, inspect, render_notes, PUBLISH_REPO
from workload import BASELINE, OUTPUTS, summarize


def workload(sha, target):
    rows = []
    for trial in range(4):
        order = ["baseline", "candidate"] if trial % 2 == 0 else ["candidate", "baseline"]
        for build in order:
            rows.append(dict(build=build, trial=trial, cpu_us=100 if not trial else trial,
                             peak_bytes=2048, exe_bytes=32, threads=1, attempts=6,
                             allocations=5, releases=5, phase_allocations=dict(channels=0, json=2, http=3)))
    return dict(candidate=sha, baseline=BASELINE, target=target, outputs=dict(OUTPUTS),
                trials=rows, failure_stages=[1, 2, 3])


def fixture(folder, target, sha, pin, stamp=VERSION, measurements=None, changed=None):
    """Materialize input metadata and shared sources. The binary is never executed."""
    folder.mkdir(parents=True, exist_ok=True)
    name = f"gown-{VERSION}-{target}"
    binary = "bin/gown.exe" if target == "windows-amd64" else "bin/gown"
    manifest = dict(version=VERSION, target=target, revision=sha,
                    workload=workload(sha, target) if measurements is None else measurements,
                    os="fixture", rust="fixture", clang="fixture")
    fields = {"manifest.json": json.dumps(manifest).encode(),
              f"upstream/{VERSION}/source.json": json.dumps(pin).encode(),
              "VERSION": VERSION.encode(), "library/gown.version": (stamp + "\n").encode(),
              binary: b"test placeholder"}
    fields.update({p: (ROOT / p).read_bytes() for p in release.SHARED_TEXT})
    fields.update(changed or {})
    archive = folder / (name + ".tar.gz")
    with tarfile.open(archive, "w:gz", compresslevel=1) as out:
        for key, body in fields.items():
            info = tarfile.TarInfo(f"{name}/{key}")
            info.size = len(body)
            out.addfile(info, io.BytesIO(body))
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    (folder / (archive.name + ".sha256")).write_bytes(f"{digest}  {archive.name}\n".encode())


def bundle(folder, sha, pin):
    installed = folder / "installed"
    dest = folder / "distribution"
    for host, target in release.HOSTS.items():
        fixture(installed / ("gown-" + host), target, sha, pin)
    with patch.multiple(release, DEST=dest, INSTALLED=installed):
        with redirect_stdout(io.StringIO()):
            release.prepare(sha, PUBLISH_REPO, 123)
        files = release.verify(sha, PUBLISH_REPO, 123)
        assert len(files) == 7 and len(set(files)) == 7 and all(p.is_file() for p in files)
        evidence = json.loads((dest / "evidence.json").read_text())
        assert evidence["upstream"]["commit"] == pin["commit"]
        assert evidence["checks"] == f"https://github.com/{PUBLISH_REPO}/actions/runs/123"
        assert {r["target"] for r in evidence["archives"]} == set(release.HOSTS.values())
        for path, invalid, message in (
            (dest / "evidence.json", json.dumps({**evidence, "run": 99}), "release files differ"),
            (dest / "notes.md", "stale notes", "release notes differ"),
            (files[2], "bad digest", "checksum mismatch"),
        ):
            original = path.read_bytes()
            path.write_text(invalid)
            try:
                release.verify(sha, PUBLISH_REPO, 123)
            except SystemExit as problem:
                assert message in str(problem), problem
            else:
                raise AssertionError(path)
            finally:
                path.write_bytes(original)


def main():
    target = "linux-amd64"
    sha = "a" * 40
    source = f"upstream/{VERSION}/source.json"
    pin = json.loads((ROOT / source).read_text(encoding="utf-8"))
    body = render_notes(sha, PUBLISH_REPO, 123, [dict(archive="a.tar.gz", sha256="f" * 64)])
    assert f"/blob/{VERSION}/docs/migration.md" in body and f"/blob/{VERSION}/examples/native/caller.cpp" in body
    assert "](" not in body.replace("](https://", "")
    text = "[book](language.md#types) [tool](../scripts/package.py) `[sample](absent)`"
    output = archive_markdown(text, "docs/install.md", "INSTALL.md", {"docs/language.md"}, sha)
    assert output == (f"[book](docs/language.md#types) [tool](https://github.com/tsmvision/gown/blob/{sha}/"
                      "scripts/package.py) `[sample](absent)`")
    for link in ("../../escape", "missing-document.md"):
        try:
            archive_markdown(f"[a]({link})", "docs/install.md", "INSTALL.md", {}, sha)
        except ValueError:
            pass
        else:
            raise AssertionError(link)
    temp = ROOT / "target"
    temp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=temp) as work:
        folder = Path(work)
        bundle(folder, sha, pin)
        samples = workload(sha, target)

        def check(data, stamp=VERSION, measurements=samples, changed=None):
            fixture(folder, target, sha, data, stamp, measurements, changed)
            return inspect(folder, target, sha)

        for path in ("bin/gown", *release.SHARED_TEXT):
            try:
                check(pin, changed={path: b""})
            except SystemExit as problem:
                assert "missing compiler" in str(problem) or f"stale {path}" in str(problem), problem
            else:
                raise AssertionError(path)
        report = check(pin)[2]
        assert report["revision"] == sha and report["medians"]["candidate"]["cpu_us"] == 2
        for damage in (
            lambda d: d.update(candidate="b" * 40),
            lambda d: d.update(target="windows-amd64"),
            lambda d: d.update(baseline="0" * 40),
            lambda d: d["trials"].pop(),
            lambda d: d["trials"].reverse(),
            lambda d: d["trials"][0].update(releases=4),
            lambda d: d["trials"][4].update(peak_bytes=0),
            lambda d: d["trials"][6]["phase_allocations"].update(http=2),
            lambda d: d["outputs"].clear(),
            lambda d: d["failure_stages"].pop(),
        ):
            wrong = deepcopy(samples)
            damage(wrong)
            try:
                check(pin, measurements=wrong)
            except SystemExit as error:
                assert "workload" in str(error), error
            else:
                raise AssertionError("invalid workload passed qualification")
        assert summarize(samples, sha, target)["baseline"]["cpu_us"] == 2
        for data, stamp, message in (
            ({**pin, "commit": "0" * 40}, VERSION, "incorrect Go source manifest"),
            (pin, "go1.0.1", "incorrect release identifier"),
        ):
            try:
                check(data, stamp)
            except SystemExit as error:
                assert str(error) == f"{message} in {target}", error
            else:
                raise AssertionError("a mismatched archive passed qualification")
    print("Verified all seven assets. Rejected stale evidence, notes, checksums, shared files and samples.")


if __name__ == "__main__":
    main()
