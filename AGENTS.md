# Working on Gown

Start at the repository root. Read the relevant parts of the [language specification](docs/language.md), [compiler architecture](docs/architecture.md) and [testing guide](docs/testing.md). The [project context](CONTEXT.md) records the user's goals. The material in `docs/history/` preserves earlier proposals and comparisons. Treat it as historical evidence only.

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
4. **Verify and hand off.** Report a minimal reproducer, changed files, commands, results and remaining limits. The architect integrates shared interfaces and runs `make verify`. Report `make platform` separately for target changes.

An example request for a memory check review follows.

> Coordinate the review in the main conversation. Ask gown_types to inspect argument lowering, gown_memory to examine conflicts and gown_qa to find missing cases in parallel. Use tests/fail/argument.gown as the reproducer. Leave files unchanged and combine findings with source locations.

## Design constraints

- Preserve the declaration and call conventions familiar to Go developers. Use the function signature to determine borrowing, regardless of package names such as `json`.
- Keep ownership failures visible. Avoid implicit clones and garbage collection. Preserve `#![forbid(unsafe_code)]` in Rust. Low-level Gown syntax has a separate design process.
- Route `check` and `emit_llvm` through the same validation. Confirm that rejected inputs produce neither IR nor executables.
- Derive expected results from the specification. Count Gown executions separately from future design cases, handwritten LLVM experiments and Go comparisons.
- Keep working files and validation artifacts within the project. Follow the [environment setup](CONTRIBUTING.md). Leave external originals and global settings unchanged.
