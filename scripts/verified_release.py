"""Reuse a fully verified release tip after a fast-forward to main."""
import json
import os
import subprocess

from release_id import release_id

HOSTS = ("windows-2025, python", "ubuntu-24.04, python3", "macos-26, python3")
SOURCE = "Verify the source manifest and work items"
NATIVE = "Build and test the compiler and native programs"
PACKAGE = "Package the native toolchain"
SAVE = "Save the installation bundle"
INSTALL = "Check installation without a checkout"
QUALIFY = "Verify the three installation archives"
BUNDLE = "Save the release files"
UNIX = "Run regression, AddressSanitizer and fuzz tests"


def verified(jobs, sha):
    for host in HOSTS:
        checks = {NATIVE, PACKAGE, SAVE}
        if host.startswith("ubuntu"):
            checks.add(SOURCE)
        if not host.startswith("windows"):
            checks.add(UNIX)
        for stage, required in (("desktop", checks), ("install", {INSTALL})):
            matches = [j for j in jobs if j["name"] == f"{stage} ({host})"]
            if len(matches) != 1:
                return False
            job = matches[0]
            if job["head_sha"] != sha or job["conclusion"] != "success":
                return False
            passed = {s["name"] for s in job["steps"] if s["conclusion"] == "success"}
            if not required.issubset(passed):
                return False
    final = [j for j in jobs if j["name"] == "qualify"]
    if len(final) != 1 or final[0]["head_sha"] != sha or final[0]["conclusion"] != "success":
        return False
    return {QUALIFY, BUNDLE}.issubset(s["name"] for s in final[0]["steps"] if s["conclusion"] == "success")


def release_run(api, repo, sha, version):
    runs = api(f"actions/workflows/desktop.yml/runs?event=push&head_sha={sha}&status=success")
    for run in runs["workflow_runs"]:
        if (run["head_sha"] != sha or run["head_branch"] != f"release/{version}"
                or run["event"] != "push" or run["conclusion"] != "success"
                or run["head_repository"]["full_name"] != repo):
            continue
        run_id = int(run["id"])
        if verified(api(f"actions/runs/{run_id}/jobs")["jobs"], sha):
            return run_id
    return None


def main():
    repo = os.environ["GITHUB_REPOSITORY"]
    sha = os.environ["GITHUB_SHA"]

    def api(path):
        data = subprocess.check_output(["gh", "api", f"repos/{repo}/{path}"], timeout=20)
        return json.loads(data)

    try:
        version = release_id()
        prior = release_run(api, repo, sha, version)
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as error:
        print(f"Could not verify a prior release run ({type(error).__name__}). Running all hosts.")
        return
    if prior is not None:
        url = f"{os.environ['GITHUB_SERVER_URL']}/{repo}/actions/runs/{prior}"
        line = f"Verified all three hosts for {sha} in [release run {prior}]({url})."
        print(line)
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
            print(line, file=summary)
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print("verified=true", file=output)


if __name__ == "__main__":
    main()
