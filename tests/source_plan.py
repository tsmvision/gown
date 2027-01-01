"""Reject unreviewable checkpoints, source drift and a stale release marker."""

from copy import deepcopy
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from go_source import MANIFEST, PLAN, ROOT, TAG, check_markers, read_plan, validate


def rejects(call, *args):
    try:
        call(*args)
    except ValueError:
        return
    raise AssertionError("a malformed plan or source manifest passed")


def main():
    text = PLAN.read_text(encoding="utf-8")
    tasks = read_plan(text)
    original = json.loads(MANIFEST.read_text(encoding="utf-8"))
    validate(original, tasks)
    for before, after in [
        ("| 02 |", "| 03 |"),
        ("## Stage 2.", "## Stage 3."),
        ("**Review after item 16**", ""),
        ("`scripts/go_source.py`", "`unknown/file.rs`"),
        ("`scripts/go_source.py`", "`../outside.rs`"),
    ]:
        assert text.count(before) == 1
        rejects(read_plan, text.replace(before, after))
    row = next(line for line in text.splitlines() if line.startswith("| 01 |"))
    rejects(read_plan, text.replace(row, row.rsplit(" | ", 1)[0] + " |  |"))
    for key in ("tag", "commit", "tree"):
        data = deepcopy(original)
        data[key] = "stale"
        rejects(validate, data, tasks)
    data = deepcopy(original)
    data["items"]["03"] = "src/io/io.go"
    rejects(validate, data, tasks)
    data = deepcopy(original)
    del data["blobs"]["src/io/multi_test.go"]
    rejects(validate, data, tasks)
    data = deepcopy(original)
    data["blobs"]["VERSION"] = "bad"
    rejects(validate, data, tasks)
    paths = {}

    def read(path):
        paths[path] = (ROOT / path).read_text(encoding="utf-8")
        return paths[path]

    check_markers(read)
    for path in paths:
        stale = {**paths, path: paths[path].replace(TAG, TAG + ".0")}
        rejects(check_markers, stale.__getitem__)
    print(f"source plan: valid input accepted and {12 + len(paths)} invalid inputs rejected")


if __name__ == "__main__":
    main()
