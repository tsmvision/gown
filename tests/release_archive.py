"""Check the provenance of an offline archive independently of its checksum."""
from copy import deepcopy
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from package import archive_markdown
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


def main():
    target = "linux-amd64"
    sha = "a" * 40
    name = f"gown-{VERSION}-{target}"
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
        archive = folder / (name + ".tar.gz")
        checksum = folder / (archive.name + ".sha256")

        samples = workload(sha, target)

        def check(data, stamp=VERSION, measurements=samples):
            fields = {"manifest.json": json.dumps(dict(version=VERSION, target=target, revision=sha, workload=measurements)),
                      source: json.dumps(data), "VERSION": VERSION, "library/gown.version": stamp + "\n"}
            with tarfile.open(archive, "w:gz") as out:
                for key, text in fields.items():
                    body = text.encode("utf-8")
                    info = tarfile.TarInfo(f"{name}/{key}")
                    info.size = len(body)
                    out.addfile(info, io.BytesIO(body))
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            checksum.write_bytes(f"{digest}  {archive.name}\n".encode())
            return inspect(folder, target, sha)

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
    print("Matching archive accepted. Rejected changed source, stale stamp and ten invalid workload reports.")


if __name__ == "__main__":
    main()
