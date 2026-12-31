# Gown release progress and resumption

Read this page on startup and after a pause. Check the repository and the latest owner instruction before choosing the next action. Update this page with each implementation checkpoint so resumption works from a fresh checkout.

## Current checkpoint

| Item | Last recorded state |
|---|---|
| Published Gown release | [`v1.0.0`](https://github.com/tsmvision/gown/releases/tag/v1.0.0) at [`ca03753`](https://github.com/tsmvision/gown/commit/ca03753518510f85020ad01f94372dd147bbca83). All 26 milestones are complete. Preserve this tag and its assets. |
| Release evidence | [Desktop checks](https://github.com/tsmvision/gown/actions/runs/52911036923), [publication](https://github.com/tsmvision/gown/actions/runs/52913377884) and [distribution record](release-plan.md#final-distribution). |
| Work after 1.0.0 | Planning only. [Release rules](go-language-plan.md#release-workflow), [296 exact release IDs](go-release-index.md) and [individual implementation plans](go-implementation-plan.md) are documented. No later implementation branch or release has started. |
| Later releases verified | **0 of 296** as of the 2026-12-31 upstream review. Each entry is a plan. Tests on documentation commits provide no evidence of a completed port. |
| Next implementation | When the owner starts the series, open `release/go1.0.1` from verified `main`. [Establish the inherited baseline](go-implementation-plan.md#establish-the-go1-baseline), then apply the [first patch](go-releases/2012.md#go101). |
| First Go comparison | [`go1`](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d) to [`go1.0.1`](https://github.com/golang/go/tree/2fffba7fe19690e038314d17a117d6b87979c89f). The first focus is closure escape analysis and lifetime diagnostics. |
| First open checks | Release ID plumbing, the complete Go 1 inventory, migrations for features introduced later, first patch regression cases and fresh three-host results on the implementation SHA. |

## Standing instructions

- Work from the Gown root. Keep source checkouts, caches and temporary results inside the project. Use Git commands for Git metadata. Leave project agent configuration and global settings unchanged. Preserve unrelated files and staging.
- Use English for project documents, the [Markdown manual](gown-one-page.md) and the [single-page HTML manual](gown-one-page.html). Update both manuals when syntax changes. Report progress to the owner in Korean.
- Follow the [exact Go format and sequence](go-language-plan.md#version-policy). The official identifier, including `go`, the dots and all digits, is the Gown release ID and annotated Git tag. Work on `release/<Go release ID>`. Include every completed patch. Never invent a release, move a published tag or substitute a later feature.
- Read the matching release notes, then compare both pinned Go trees, tests and API records. [Reuse upstream implementations](go-reuse.md) and earlier ports. Create, modify or remove only the required behavior. Explain independent code and retain provenance and notices.
- Preserve Go-style declarations, calls, packages, error handling, tasks and channels. Gown retains Rust-style ownership, borrowing, deterministic cleanup and C/C++-style native access. Go source compatibility is outside scope. Never rely on hidden clones or garbage collection. Report proven safety violations during compilation and emit no IR or executable.
- Use [GitHub Actions](testing.md#desktop-acceptance) for Windows, Linux (Ubuntu) and macOS. Reuse results only for the matching revision and required jobs. Keep routine local macOS, OrbStack and physical-board work outside this queue.
- During active work, proceed across tasks and releases without waiting for another instruction between them. Commit and push reviewed checkpoints to [tsmvision/gown](https://github.com/tsmvision/gown). Follow the user's pause and scope limits. Keep the original 1.0.0 limit until the owner starts the later series.

## Resume in order

1. Check the last delivered hourly report and the next local deadline. Follow the [hourly reporting rules](roadmap.md#how-to-continue) even during editing, builds and CI. Show the exact release ID and ordinal, a ten-cell progress bar out of 100 and current work. Report overall completion and Windows, Ubuntu and macOS evidence separately. A progress preview leaves the next deadline unchanged.
2. Check the branch, worktree, index, remote heads and relevant annotated tag targets. Retrieve the latest documentation checkpoint with `git log -1 -- docs/go-release-progress.md`. Distinguish the integrated documentation revision from the last shipped release.
3. Review any unfinished edits and pending checks before selecting a new task. If a release was interrupted, resume its existing branch at the first unfinished action. If integration already succeeded, check the tag and cleanup before repeating a step. Preserve any branch that has advanced.
4. During the implementation series, follow the [first unfinished official entry](go-release-index.md). Compare its base and target with the official history, inspect the full source difference and use the linked annual plan. Continue independent work on this version while waiting for a runner. Resolve failed checks before advancing.
5. When asked to pause, stop new work and save the current branch, base, tip, latest verified revision, unfinished changes, pending job links and next action. Preserve local work if a commit is inappropriate. On resumption, reconcile the saved record with Git and CI.

The optional project-local record `target/gown-progress.json` holds transient details such as a pending job, report time or branch tip. Git, published tags, CI and this tracked record are sufficient to reconstruct the release state when that local file is absent. Never store credentials or personal environment details in the tracked record.

## Record for each release

Start a dated entry at implementation time. Keep prior evidence accessible after branch cleanup. Save the tested SHA and final job links in the annotated tag or a subsequent documentation checkpoint so recording results does not change the tested release revision.

| Field | What to record |
|---|---|
| Identity and scope | Exact release ID and index position, official notes, Go base and target commits, Gown branch, starting commit and current tip. Identify maintenance and integration commits separately. |
| Changes | Operation, Go path and symbol, added or changed test, Gown destination, retain/create/update/remove decision, ownership or ABI adaptation, notices and migration examples. |
| Coverage | Inherited cases, new and removed operations, later features to exclude, expected results, first error location, outcome at O0 and O2 and remaining gaps. Track package, runtime, tool and language coverage separately. |
| Verification | Last verified commit, run and per-host job links, native results, Unix regression, sanitizer and fuzz results, clean installs, archive qualification and outstanding checks. Include the first failing case and its fix. |
| Publication | Verified remote `main`, annotated release tag and its dereferenced commit, confirmation that both matching branches are gone and any separately authorized distribution evidence. |
| Handoff | Next exact release ID or first unresolved task, work already saved, uncommitted changes, any explicit pause or limit, blockers and the last report time. Start the next release immediately when the current one is complete and within scope. |
