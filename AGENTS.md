# Working on Gown

Start at the repository root. Read the relevant parts of the [language specification](docs/language.md), [compiler architecture](docs/architecture.md) and [testing guide](docs/testing.md). The [project context](CONTEXT.md) records the user's goals. On startup or resumption, check the [tracked release record](docs/go-release-progress.md) against the worktree, remote and hosted jobs. Open the [implementation plan](docs/go-implementation-plan.md) and the selected release's entry in the [index](docs/go-release-index.md) before working on a later release. The material in `docs/history/` preserves earlier proposals and comparisons. Treat it as historical evidence only.

## Current release scope

Target native Windows, Linux and macOS execution. Follow the [desktop acceptance criteria](docs/roadmap.md#current-release). Count a host only after the shared checks pass there. Keep board work, hardware interrupts and embedded experiments outside the active queue and progress estimate. Existing cross-target checks remain available for changes that affect those targets.

Use [GitHub Actions](.github/workflows/desktop.yml) by default for Windows, Ubuntu and macOS. Reuse successful results for the exact commit. Avoid starting local macOS tests or an OrbStack container for routine checks. If a runner is unavailable, record the pending job and continue independent work.

## Continuous roadmap work

The [original release plan](docs/release-plan.md) is complete through **1.0.0**. Keep routine Git checks active. The owner started the [Go release series](docs/go-language-plan.md#release-workflow) on 2026-12-31. Continue without further approval. On `stop` or `pause`, stop implementation and save the [handoff](docs/go-release-progress.md#resume-in-order), including unfinished changes, test results, outstanding jobs and the exact next action. On `resume`, reconcile that record with Git and CI and continue immediately.

Follow the [official Go releases](docs/go-release-index.md) in publication order. Copy the [official Go release ID](docs/go-language-plan.md#version-policy) byte for byte for the release name and annotated tag. Preserve the lowercase `go` prefix and all numeric components, including any final `.0`. Match each release's feature set exactly. Read the release notes and diff the pinned Go sources and tests. [Adapt the changes](docs/go-language-plan.md#adapting-a-source-change) to Gown and retain working code. After completing a release, immediately start the next official release in the same run. No separate approval is needed between releases. Respect the owner's scope, pauses and stopping point.

A specific user request sets the immediate priority. Resume the active roadmap after that request unless the user limits the scope or asks to pause. A successful check, commit, push or clean working tree is a checkpoint. Start the next actionable item immediately in the same run. Do not wait for a new message or a scheduled check between items. Continue across as many items as the run permits.

Answer direct questions as they arrive. Hourly updates are active. Check the last delivered report and next deadline on startup and after resuming. Check the time before and after long commands and before publishing. Limit waits to the time left until the next report. Send the [progress update](docs/roadmap.md#how-to-continue) on the hour during active work, even while checks are running or progress is unchanged. Report in Korean at every New York hour. Show the exact release ID, ordinal / total, a ten-cell progress bar with the current percentage, current task and expected completion windows for both the task and release. Distinguish inherited Go 1 gaps from changes in the active tag. State the confidence and the reason for any change. Keep the task forecast current. If full-release data are insufficient, say why the release date is pending. Keep overall completion and hosted results by revision separate. Follow the [report format](docs/roadmap.md#hourly-report). An on-demand preview leaves the next hourly deadline unchanged. If a deadline has passed, report the gap immediately. Resume the current task after reporting.

Follow the [release branch workflow](CONTRIBUTING.md#release-branches). Create or resume `release/<Go release ID>` before editing a release. For example, `release/go1.1` produces the tag `go1.1`. Push checkpoints and fixes there. Require [GitHub Actions](.github/workflows/desktop.yml) to pass on Windows, Linux (Ubuntu) and macOS for the final SHA. For the current series, fast-forward `main` to the tested revision, confirm remote `main` and tag that commit. Follow the [maintenance procedure](docs/go-language-plan.md#maintenance-on-an-older-series) for an older series. Verify the remote tag, then remove the completed release branch from the remote and locally while both tips still match the tagged commit. Preserve the tag and any newer work. Confirm cleanup before advancing. Keep the active branch, base, current tip and last verified revision distinct when saving or reporting progress. Preserve the [release evidence and next action](docs/go-release-progress.md#record-for-each-release) in the repository so a new session can resume without chat history.

For each unit, implement the behavior, test acceptance and rejection, update the relevant English documentation and record the next step in the [roadmap](docs/roadmap.md). Keep the Markdown and HTML manuals synchronized when syntax changes. For authorized publishing, review the explicit file list, run `git diff --cached --check`, commit, push and confirm the remote SHA. Leave concurrent edits and user staging untouched.

Follow the [hosted checks](docs/testing.md#desktop-acceptance) for the pushed SHA and run any additional target checks the change requires. Mark the change verified only after the required checks pass. For every accepted release, follow the [version tag procedure](docs/release-plan.md#release-evidence) and confirm the remote tag. Investigate failures, fix the cause and rerun the affected checks. If an item requires unavailable hardware or another external prerequisite, record the evidence and continue independent work. If nothing can proceed safely, preserve the work and report the specific blocker. If the execution environment interrupts a run, resume from the last verified checkpoint and review any remaining changes.

## Choosing a role

Each name matches a [project agent definition](.codex/agents/). A single contributor can use the same review criteria and division of responsibilities.

| Role | Definition | Primary files | Deliverable |
|---|---|---|---|
| 1. Architecture | [gown_architect](.codex/agents/gown_architect.toml) | `compiler/gownc/src/lib.rs`, `mir/`, `cmd/gown/`, shared specifications and build files | Public contracts, integration results and unsupported cases |
| 2. Frontend | [gown_frontend](.codex/agents/gown_frontend.toml) | `compiler/gownc/src/frontend/` | Tokens, AST and first syntax error location |
| 3. Type system | [gown_types](.codex/agents/gown_types.toml) | `compiler/gownc/src/sema/` | Name and signature checks, argument modes and typed MIR |
| 4. Memory safety | [gown_memory](.codex/agents/gown_memory.toml) | `compiler/gownc/src/borrowck/`, [memory model](docs/memory-model.md) | Access paths, lifetimes, acceptance and rejection criteria, cleanup obligations |
| 5. LLVM | [gown_llvm](.codex/agents/gown_llvm.toml) | `compiler/gownc/src/llvm/` | Checked MIR to LLVM IR, comparison across optimization levels |
| 6. QA and performance | [gown_qa](.codex/agents/gown_qa.toml) | `compiler/gownc/tests/`, shared cases in `tests/`, `scripts/check-project.py` | Independent expectations, minimal reproducers, measurements and environment |
| 7. Platforms and ABI | [gown_platform](.codex/agents/gown_platform.toml) | `tests/platform/`, [platform design](docs/platform-abi.md) | Evidence for external calls, linking and target behavior |
| 8. Runtime and libraries | [gown_runtime](.codex/agents/gown_runtime.toml) | [Runtime design](docs/runtime.md), [Go-style APIs](docs/go-api.md) and future packages | Public signatures, ownership, error and allocation contracts |

Use the [Codex project agent format](https://developers.openai.com/codex/subagents/#custom-agents). Each TOML file defines `name`, `description` and `developer_instructions`. Leave model and permission settings to the environment. File responsibilities coordinate edits without changing file access.

## Working together

1. **Define the scope.** Write the smallest example and expected outcome. For a design case, include the ID from `tests/contracts/go-api.json`.
2. **Agree on interfaces.** Coordinate changes to shared types, AST, MIR and diagnostics with both producers and consumers. Assign one editor per shared file. Preserve other contributors' work.
3. **Choose relevant roles.** When the user requests parallel work, follow the [phase assignments](docs/roadmap.md). The main conversation usually takes role 1 with up to three specialists. In that arrangement, avoid launching a second architect. The architect definition can also support an independent design review.
4. **Verify and continue.** Report a minimal reproducer, changed files, commands, results and remaining limits. The architect integrates shared interfaces and checks the hosted `make verify`, `make sanitize` and `make fuzz` results on Ubuntu and macOS. Report the three [desktop results](docs/testing.md#desktop-acceptance) by host. Report optional `make platform` experiments separately. A role report hands evidence back to the lead, who continues the [roadmap](docs/roadmap.md#next-implementation-unit) in the same run.

An example request for a memory check review follows.

> Coordinate the review in the main conversation. Ask gown_types to inspect argument lowering, gown_memory to examine conflicts and gown_qa to find missing cases in parallel. Use tests/fail/argument.gown as the reproducer. Leave files unchanged and combine findings with source locations.

## Design constraints

- Start from [existing Go implementations and tests](docs/go-reuse.md). Adapt the pinned code for Rust-style ownership and borrowing and C/C++-style low-level programming. Go source compatibility is outside the goal. Keep one Gown language and safety model. Record provenance, applicable notices, differences and evidence. Respect Gown ownership, validation and host boundaries.

- Preserve the declaration and call conventions familiar to Go developers. Use the function signature to determine borrowing, regardless of package names such as `json`.
- Keep ownership failures visible. Avoid implicit clones and garbage collection. Preserve `#![forbid(unsafe_code)]` in Rust. Low-level Gown syntax has a separate design process.
- Route `check` and `emit_llvm` through the same validation. Confirm that rejected inputs produce neither IR nor executables.
- Derive expected results from the specification. Count Gown executions separately from future design cases, handwritten LLVM experiments and Go comparisons.
- Keep working files and validation artifacts within the project. Follow the [environment setup](CONTRIBUTING.md). Leave external originals and global settings unchanged.
