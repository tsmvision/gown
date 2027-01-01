# Working on Gown

Start at the repository root. Read the [current checkpoint](docs/go-release-progress.md), [work list](docs/go-implementation-plan.md), [language specification](docs/language.md), [compiler architecture](docs/architecture.md), [testing guide](docs/testing.md) and [project context](CONTEXT.md). The former release index, annual plans, earlier port log and `docs/history/` are historical evidence only.

## Current release scope

Target native Windows, Linux and macOS execution. Follow the [desktop acceptance criteria](docs/roadmap.md#current-release). Count a host only after the shared checks pass there. Keep board work, hardware interrupts and embedded experiments outside the active queue and progress estimate. Existing cross-target checks remain available for changes that affect those targets.

Use [GitHub Actions](.github/workflows/desktop.yml) by default for Windows, Ubuntu and macOS. Reuse successful results for the exact commit. Avoid starting local macOS tests or an OrbStack container for routine checks. If a runner is unavailable, record the pending job and continue independent work.

## Continuous roadmap work

Build Gown from the [current stable Go source](docs/go-language-plan.md). The owner replaced the historical release queue on 2026-12-31. The active target is `go1.27.5`. Work through [32 items in eight stages](docs/go-implementation-plan.md) in order. Use the tagged implementation, tests and release notes. Retain the Rust compiler, checked MIR, LLVM backend, Go-style concurrency and Gown memory model. Keep native access explicit. Version numbers identify the source baseline. The published [1.0.0 plan](docs/release-plan.md) is complete.

Check the [release result](docs/go-release-progress.md#release-result) when resuming. A verified publication and matching branch cleanup complete item 32. Keep the published tag immutable. Record a demonstration after every four items and continue. A review does not require approval. On `stop` or `pause`, save the [full handoff](docs/go-release-progress.md#resume-in-order), including uncommitted work, jobs and the next exact action. On `resume`, reconcile Git and CI and continue immediately.

A specific user request sets the immediate priority. Resume the active roadmap after that request unless the user limits the scope or asks to pause. A successful check, commit, push or clean working tree is a checkpoint. Start the next actionable item immediately in the same run. Do not wait for a new message or a scheduled check between items. Continue across as many items as the run permits.

Answer questions promptly and continue. When the owner requests a completion message, send a separate visible notification with the result, progress bars and evidence as soon as verification finishes. Record delivery in the tracked log. Keep milestone notifications independent of routine commentary and hourly reports.

Use the [hourly report](docs/roadmap.md#hourly-report) in Korean at each New York hour during active work, including edits, pushes and verification. Check delivery history and the next deadline on startup and resume. Check the time before and after long commands and before publishing. Limit waits to the next deadline. Immediately report a missed hour. Show the exact source ID, stage / 8, item / 32, current item and overall percentages with bars, task ETA and confidence, release outlook, branch, SHA and results by host. Keep a release estimate pending if comparable data are missing. Do not duplicate a delivered hour.

Follow the [release workflow](CONTRIBUTING.md#release-branches). Use `release/go1.27.5` and the [source manifest](upstream/go1.27.5/source.json). The former `release/go1.0.1` is a preserved unmerged checkpoint. Never advance through historical tags. After all work and required checks pass on the final revision, fast-forward `main`, confirm remote `main`, create its exact annotated tag and verify it remotely. Delete only the completed branch while both tips match the tagged commit. Preserve any newer work. Record the base, current tip and last verified revision separately.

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
- Keep working files, source mirrors and validation artifacts inside the repository. Follow the [environment setup](CONTRIBUTING.md). Let Git manage its own metadata. Leave `.codex`, external originals, global settings and unrelated files unchanged. Follow the [owner requirements](CONTEXT.md#owner-requirements-and-checks) for progress and documentation completion messages.
