"""Check the provenance of an offline archive independently of its checksum."""
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from release import VERSION, inspect


def main():
    target = "linux-amd64"
    sha = "a" * 40
    name = f"gown-{VERSION}-{target}"
    source = f"upstream/{VERSION}/source.json"
    pin = json.loads((ROOT / source).read_text(encoding="utf-8"))
    temp = ROOT / "target"
    temp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=temp) as work:
        folder = Path(work)
        archive = folder / (name + ".tar.gz")
        checksum = folder / (archive.name + ".sha256")

        def check(data, stamp=VERSION):
            fields = {"manifest.json": json.dumps(dict(version=VERSION, target=target, revision=sha)),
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

        assert check(pin)[2]["revision"] == sha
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
    print("Matching archive accepted. Changed source and stale library stamp rejected.")


if __name__ == "__main__":
    main()
