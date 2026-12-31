"""Exercise the main-branch decision with recorded response shapes."""
import copy
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from verified_release import BUNDLE, QUALIFY, HOSTS, INSTALL, NATIVE, PACKAGE, SAVE, UNIX, release_run

SHA = "a" * 40
REPO = "example/gown"
RUN = dict(head_sha=SHA, head_branch="release/0.23.0", event="push", conclusion="success",
           head_repository={"full_name": REPO}, id=1234)
JOBS = [dict(name=f"desktop ({host})", head_sha=SHA, conclusion="success",
             steps=[dict(name=NATIVE, conclusion="success"),
                    dict(name=PACKAGE, conclusion="success"), dict(name=SAVE, conclusion="success"),
                    dict(name=UNIX, conclusion="skipped" if host.startswith("windows") else "success")])
        for host in HOSTS]
JOBS += [dict(name=f"install ({host})", head_sha=SHA, conclusion="success",
              steps=[dict(name=INSTALL, conclusion="success")]) for host in HOSTS]


JOBS.append(dict(name="qualify", head_sha=SHA, conclusion="success",
                 steps=[dict(name=QUALIFY, conclusion="success"), dict(name=BUNDLE, conclusion="success")]))


def lookup(run=RUN, jobs=JOBS):
    def api(path):
        if path.endswith("/jobs"):
            assert path == "actions/runs/1234/jobs"
            return {"jobs": jobs}
        assert "desktop.yml/runs?" in path and f"head_sha={SHA}" in path
        return {"workflow_runs": [run]}
    return release_run(api, REPO, SHA, "0.23.0")


assert lookup() == 1234
for diff in [dict(head_branch="main"), dict(head_branch="release/0.23.1"), dict(head_sha="b"*40),
             dict(conclusion="failure"), dict(event="workflow_dispatch"),
             dict(head_repository={"full_name": "outside/gown"})]:
    assert lookup({**RUN, **diff}) is None
assert lookup(jobs=JOBS[:2]) is None
assert lookup(jobs=JOBS + JOBS[:1]) is None
for i in range(len(JOBS)):
    for diff in [dict(conclusion="skipped"), dict(head_sha="c"*40), dict(steps=[])]:
        jobs = copy.deepcopy(JOBS)
        jobs[i].update(diff)
        assert lookup(jobs=jobs) is None
    for k, step in enumerate(JOBS[i]["steps"]):
        if step["conclusion"] == "success":
            jobs = copy.deepcopy(JOBS)
            jobs[i]["steps"][k]["conclusion"] = "skipped"
            assert lookup(jobs=jobs) is None
assert lookup(jobs=JOBS[:3]) is None
assert lookup(jobs=JOBS[:-1]) is None
print("Only complete release builds, installations and distribution checks can be reused")
