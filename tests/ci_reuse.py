"""Exercise the main-branch decision with recorded response shapes."""
import copy
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from verified_release import HOSTS, NATIVE, UNIX, release_run

SHA = "a" * 40
REPO = "example/gown"
RUN = dict(head_sha=SHA, head_branch="release/0.15.0", event="push", conclusion="success",
           head_repository={"full_name": REPO}, id=1234)
JOBS = [dict(name=f"desktop ({host})", head_sha=SHA, conclusion="success",
             steps=[dict(name=NATIVE, conclusion="success"),
                    dict(name=UNIX, conclusion="skipped" if host.startswith("windows") else "success")])
        for host in HOSTS]


def lookup(run=RUN, jobs=JOBS):
    def api(path):
        if path.endswith("/jobs"):
            assert path == "actions/runs/1234/jobs"
            return {"jobs": jobs}
        assert "desktop.yml/runs?" in path and f"head_sha={SHA}" in path
        return {"workflow_runs": [run]}
    return release_run(api, REPO, SHA, "0.15.0")


assert lookup() == 1234
for diff in [dict(head_branch="main"), dict(head_branch="release/0.15.1"), dict(head_sha="b"*40),
             dict(conclusion="failure"), dict(event="workflow_dispatch"),
             dict(head_repository={"full_name": "outside/gown"})]:
    assert lookup({**RUN, **diff}) is None
assert lookup(jobs=JOBS[:2]) is None
assert lookup(jobs=JOBS + JOBS[:1]) is None
for i in range(3):
    for diff in [dict(conclusion="skipped"), dict(head_sha="c"*40), dict(steps=[])]:
        jobs = copy.deepcopy(JOBS)
        jobs[i].update(diff)
        assert lookup(jobs=jobs) is None
    if i:
        jobs = copy.deepcopy(JOBS)
        jobs[i]["steps"][1]["conclusion"] = "skipped"
        assert lookup(jobs=jobs) is None
print("Only the matching release push with three complete host checks can be reused")
