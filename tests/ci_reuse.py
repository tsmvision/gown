"""Exercise the main-branch decision with recorded response shapes."""
import copy
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from verified_release import BUNDLE, QUALIFY, HOSTS, INSTALL, NATIVE, PACKAGE, SAVE, SOURCE, UNIX, release_run
from release_id import check_release_branch, release_id
from release import PUBLISH_REPO, PUBLISH_TAG, check_tag, publication_target

SHA = "a" * 40
REPO = "example/gown"
RUN = dict(head_sha=SHA, head_branch="release/0.23.0", event="push", conclusion="success",
           head_repository={"full_name": REPO}, id=1234)
JOBS = [dict(name=f"desktop ({host})", head_sha=SHA, conclusion="success",
             steps=[dict(name=SOURCE, conclusion="success" if host.startswith("ubuntu") else "skipped"),
                    dict(name=NATIVE, conclusion="success"),
                    dict(name=PACKAGE, conclusion="success"), dict(name=SAVE, conclusion="success"),
                    dict(name=UNIX, conclusion="skipped" if host.startswith("windows") else "success")])
        for host in HOSTS]
JOBS += [dict(name=f"install ({host})", head_sha=SHA, conclusion="success",
              steps=[dict(name=INSTALL, conclusion="success")]) for host in HOSTS]


JOBS.append(dict(name="qualify", head_sha=SHA, conclusion="success",
                 steps=[dict(name=QUALIFY, conclusion="success"), dict(name=BUNDLE, conclusion="success")]))


def lookup(run=RUN, jobs=JOBS, version="0.23.0"):
    def api(path):
        if path.endswith("/jobs"):
            assert path == "actions/runs/1234/jobs"
            return {"jobs": jobs}
        assert "desktop.yml/runs?" in path and f"head_sha={SHA}" in path
        return {"workflow_runs": [run]}
    return release_run(api, REPO, SHA, version)


assert lookup() == 1234
for version in (release_id(), "go1.1", "go1.20.14", "go1.21.0"):
    branch = "release/" + version
    check_release_branch("refs/heads/" + branch, version)
    assert lookup({**RUN, "head_branch": branch}, version=version) == 1234
    for wrong in (version[2:], "v" + version[2:], version + ".0", version.rsplit(".", 1)[0]):
        assert lookup({**RUN, "head_branch": "release/" + wrong}, version=version) is None
        try:
            check_release_branch("refs/heads/release/" + wrong, version)
        except ValueError as error:
            assert version in str(error)
        else:
            raise AssertionError(wrong)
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

# The publishing workflow narrows the generic desktop policy to one repository,
# one version and an annotated tag pointing directly to the verified commit.
tag = release_id()
ref = "refs/tags/" + tag
assert PUBLISH_REPO == "tsmvision/gown" and tag == PUBLISH_TAG
assert publication_target(PUBLISH_REPO, ref, tag) == tag
workflow = (Path(__file__).resolve().parents[1] / ".github/workflows/publish.yml").read_text()
assert [s.strip() for s in workflow.splitlines() if s.strip().startswith("tags:")] == [f'tags: ["{tag}"]']
assert f"if: github.ref == '{ref}' && github.repository == '{PUBLISH_REPO}'" in workflow


def refused(action):
    try:
        action()
    except SystemExit as error:
        assert isinstance(error.code, str) and error.code
        return
    raise AssertionError("incorrect publication accepted")


for wrong in ("v1.0.0", "go1.0.1", tag[2:], "v" + tag[2:], tag + ".0", tag.rsplit(".", 1)[0]):
    refused(lambda: publication_target(PUBLISH_REPO, "refs/tags/" + wrong, tag))
    refused(lambda: publication_target(PUBLISH_REPO, ref, wrong))
refused(lambda: publication_target("other/gown", ref, tag))
refused(lambda: publication_target(PUBLISH_REPO, "refs/heads/release/" + tag, tag))
refused(lambda: publication_target(PUBLISH_REPO, "refs/heads/main", tag))
tag_path = "git/ref/tags/" + tag
object_path = "git/tags/" + "f" * 40
metadata = {
    "commits/main": {"sha": SHA},
    tag_path: {"ref": ref, "object": {"type": "tag", "sha": "f" * 40}},
    object_path: {"tag": tag, "object": {"type": "commit", "sha": SHA}},
}
check_tag(metadata.__getitem__, SHA, tag)
for path, patch in [
    ("commits/main", {"sha": "b" * 40}),
    (tag_path, {"ref": "refs/tags/go1.0.1"}),
    (tag_path, {"object": {"type": "commit", "sha": SHA}}),
    (object_path, {"tag": "go1.0.1"}),
    (object_path, {"object": {"type": "tag", "sha": SHA}}),
    (object_path, {"object": {"type": "commit", "sha": "b" * 40}}),
]:
    wrong_tag = copy.deepcopy(metadata)
    wrong_tag[path].update(patch)
    refused(lambda: check_tag(wrong_tag.__getitem__, SHA, tag))
print("Publication requires the selected annotated tag, repository and matching main")
