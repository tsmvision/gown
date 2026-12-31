"""Read the upstream release identifier without normalizing its spelling."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]


def release_id():
    value = (ROOT / "VERSION").read_bytes().decode("ascii")
    if not re.fullmatch(r"go[1-9][0-9]*(?:\.(?:0|[1-9][0-9]*)){1,2}", value):
        raise ValueError(f"invalid release identifier in VERSION: {value!r}")
    return value


def check_release_branch(ref, version):
    prefix = "refs/heads/release/"
    if ref.startswith(prefix) and ref != prefix + version:
        raise ValueError(f"expected release/{version}, got {ref}")
