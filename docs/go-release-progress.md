# Gown progress and resumption

[Work list](go-implementation-plan.md) · [Stable-source policy](go-language-plan.md) · [Reporting](roadmap.md#hourly-report) · [Prior work log](go1-port-log.md)

## Documentation completed

The change of direction is documented and checked. The plan was pushed at [11a9435](https://github.com/tsmvision/gown/commit/11a9435fb2296d468ee04a6dbc5280ece7fcf1fe) and the [support comparison](compatibility.md#current-development-comparison) at [8132a31](https://github.com/tsmvision/gown/commit/8132a31ebf8500d21e123dd5626baab7433552ff). [Ubuntu verified the source and work list](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164353977109). The first completion update was part of routine progress. A separate notification was sent at 21:35 New York on 2026-12-31.

```text
Owner requirements     ██████████  10/10
Work items specified   ██████████  32/32
Review points defined  ██████████    8/8
```

These bars cover [documentation](../CONTEXT.md#owner-requirements-and-checks). See the current checkpoint for implementation and hosted acceptance.

## Current checkpoint

| Field | Value |
|---|---|
| Target | `go1.27.5` from [golang/go](https://github.com/golang/go/tree/f5502b774a978526436e7e00b1ddcdd37467d183). Development is active. |
| Branch | `release/go1.27.5` from [2d4b48d](https://github.com/tsmvision/gown/commit/2d4b48d77d5abc4c3d1e72e6242424c1cfb90b31). Remote `main` at transition was [c087878](https://github.com/tsmvision/gown/commit/c0878787a5be7bf248df9462c89793705df9f2eb). |
| Published | [Gown v1.0.0](release-plan.md#final-distribution) at [ca03753](https://github.com/tsmvision/gown/commit/ca03753518510f85020ad01f94372dd147bbca83). All 26 original milestones are complete. |
| Stage | 3 of 8. Low-level programming. Memory safety checks are still running. |
| Current item | 09 of 32. Limit raw access to a scoped operation on live integer storage. |
| Accepted items | 4 of 32 (13%). Verified items 01, 02, 03, 04. The latest accepted revision is `8132a31`. |
| First open checks | Repeat the full suite for item 09 with matching diagnostic tables. Continue the item 10 implementation for typed C access. |
| Last report at transition | 21:00 New York on 2026-12-31. The old denominator was retired after this report. The next report is due at 22:00 New York. |
| Release estimate | Pending comparable results for the new scope. Use actual run times for current work. |

The [work list](go-implementation-plan.md) has four items per stage. A review after items 04, 08, 12, 16, 20, 24, 28 and 32 records a demonstration, failures and remaining limits. Preserve each checkpoint and continue. Never use a historical release as the next item.

## Work log

### 2026-12-31 · Transition to the current stable Go source

- The owner selected a direct port of current Go source for a native Gown language with Rust-style ownership and borrowing. Preserve familiar Go calls, packages, channels and errors. Provide explicit C/C++-style memory, layout and ABI control. Reuse the existing Gown compiler and accumulated tests.
- The old `release/go1.0.1` branch is preserved at the fork point. No release was merged or tagged from it. [Run 177](https://github.com/tsmvision/gown/actions/runs/53072297565/job/164342357047) and [run 178](https://github.com/tsmvision/gown/actions/runs/53072711830/job/164343729693) caught the same missing offline link. The branch base contains the correction. Later results from that branch remain historical.
- [a94ad9e](https://github.com/tsmvision/gown/commit/a94ad9ee1afab8a8e4e99b9d3185c7ffc2951e11) passed [run 176](https://github.com/tsmvision/gown/actions/runs/53071841309), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164347849805). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164340909840) and [installation](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164347716318) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164340909701) and [installation](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164347716324) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164340909548) and [installation](https://github.com/tsmvision/gown/actions/runs/53071841309/job/164347716332) passed.
- [e32ef09](https://github.com/tsmvision/gown/commit/e32ef09c675bd1d31b3c54ef7d13a7d6a39a4b10) passed [run 175](https://github.com/tsmvision/gown/actions/runs/53071312111), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164346981191). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164339224903) and [installation](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164346869065) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164339224606) and [installation](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164346869124) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164339225007) and [installation](https://github.com/tsmvision/gown/actions/runs/53071312111/job/164346869066) passed.
- [861f1fb](https://github.com/tsmvision/gown/commit/861f1fb983d2d71ca3184447c975ac68db650863) passed [run 172](https://github.com/tsmvision/gown/actions/runs/53070381510), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164345020488). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164336235536) and [installation](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164342749243) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164336235305) and [installation](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164342749325) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164336235696) and [installation](https://github.com/tsmvision/gown/actions/runs/53070381510/job/164342749333) passed.

### 2026-12-31 · Item 01

- The [official patch history](https://go.dev/doc/devel/release#go1.27.0) and the fetched tag agree. The [manifest](../upstream/go1.27.5/source.json) covers 66 files, 32 work items and eight review points. Verify the commit, tree, first line of `VERSION`, license and patent grant with [the source checker](../scripts/go_source.py). All 18 invalid plan, source and version mutations in [the negative suite](../tests/source_plan.py) failed as intended.
- Tag selection, version information and plan structure are verifiable without running a Gown program. Native behavior and packaging need fresh evidence on the new branch. A matching Go tag is a source reference and carries no implementation credit.

- The [owner requirements](../CONTEXT.md#owner-requirements-and-checks) cover source reuse, language and safety, verification, reporting, Git and resumption. The English guides and both manuals use the current source ID. The [hourly report](roadmap.md#hourly-report) now uses accepted work items. The old package-count forecast has been withdrawn.

### 2026-12-31 · Item 02 · Published consumer and version checks

- [11a9435](https://github.com/tsmvision/gown/commit/11a9435fb2296d468ee04a6dbc5280ece7fcf1fe) reached the remote branch. The [Ubuntu source check](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164350794820) passed on the official tag. The planning completion message recorded ten requirements, 32 work items and eight review points. Native and installation results remain independent.
- The [consumer manifest](../tests/contracts/consumers.json) pins the exact published transfer and moved-sender sources from [v1.0.0](https://github.com/tsmvision/gown/tree/ca03753518510f85020ad01f94372dd147bbca83). Both files match the original after LF normalization. Expected output is 65 then 0. Expect E204 on the invalid read at 7:10 and the move on line 6. Require identical diagnostics and no output from all four [installed CLI commands](testing.md#installed-consumers).
- Compare [Go version reporting](go-reuse.md#current-source-identity) with Gown's CLI and installation identity. The archive now includes the Go source manifest. The [metadata test](../tests/release_archive.py) accepted a valid manifest and rejected a stale library stamp and a changed source commit with valid checksums. The CI reuse test also requires successful upstream verification. Keep the 0.21.0 rollback compiler and the five earlier consumers.
- Publication remains locked to the previously published version. Items 31 and 32 cover the [publisher prerequisites](go-language-plan.md#release-tooling-prerequisites) and final tag. No new release is authorized by a test archive.

### 2026-12-31 · Item 03 · Final bytes, EOF and endpoint loans

- [08ba846](https://github.com/tsmvision/gown/commit/08ba846107391e7b1234b9e0a30361445c017a28) started [run 181](https://github.com/tsmvision/gown/actions/runs/53075238073). The source digests for all six consumer tags matched their original Git trees locally. Fresh installations await hosted evidence.
- The earlier multi-reader could call a reader again after it returned a final byte and EOF. Compare [the pinned Go source and tests](go-reuse.md#multireader-in-go1275). Return the last byte and EOF together, suppress intermediate EOF with data, and advance exactly once. A wrapped EOF stays an error. [The native fixture](../tests/pass/go-multi.gown) detects repeated reads using counters, covers empty and nested inputs, invalid counts, failed reads and short writes.
- Retain every borrowed endpoint until the final use. [The compiler tests](../compiler/gownc/tests/io_streams.rs) reject mutation of either input between reads and accept it after the final use. The [shared negative case](../tests/fail/multi-source.gown) expects E201 on line 9 with no emitted IR or executable. Manuals, source verification, negative tests and the archive metadata test passed locally. Native results are pending.

### 2026-12-31 · Item 04 · Support comparison and first review

- [c873dd6](https://github.com/tsmvision/gown/commit/c873dd6c40be0345039b70e1aa8fd4ca7608e25d) started [run 182](https://github.com/tsmvision/gown/actions/runs/53075518188). Check that the bounded reader fixture prints `ok` and the conflicting loan fails at line 9. The Windows desktop job on [run 180](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164350794619) passed. It covers only the first item.
- The [comparison](compatibility.md#current-development-comparison) covers 12 behavior pairs. Each positive program is in the desktop run and build suite. Each negative case has a tested source line and diagnostic. The [upstream API inventory](https://github.com/golang/go/blob/go1.27.5/api/go1.27.txt) has 317 rows covering 24 distinct packages. Verify every package's disposition separately from Gown runtime coverage.
- The [matrix checker](../tests/support_matrix.py) accepted the supported and adapted cases, then rejected seven altered inputs. An import or a file absent from the desktop suite cannot establish support. Pending demonstrations include installed channel output, the E204 location and final-byte behavior on each host. No percentage is inferred from the API count.

### 2026-12-31 · Item 05 · Initialization on paths

- The support matrix reached the remote at [8132a31](https://github.com/tsmvision/gown/commit/8132a31ebf8500d21e123dd5626baab7433552ff). Its [Ubuntu source and matrix step](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164353977109) passed. The complete job matrix is still open.
- Compared [assignment processing](go-reuse.md#assignment-and-initialization) with Gown's control-flow checks. The earlier compiler always ran E204 before E209 and only reported the declaration of a vacant element. A separate trace on a failed read can now identify a move that reaches the read. Return and definite replacement terminate that path.
- The [positive fixture](../tests/pass/owner-paths.gown) exercises both arms, early return and zero, one and two iterations. [The failing fixture](../tests/fail/owner-path.gown) needs E209 on line 12, a move on line 9 and the declaration on line 6. Check the [two error orders](../compiler/gownc/tests/owners.rs), no IR or executable and optimized cleanup before accepting.

### 2026-12-31 · Item 06 · Lending field through nested views

- [35519f9](https://github.com/tsmvision/gown/commit/35519f9ee32b0fa803bf936e5d259f7ec6e5513e) started [run 184](https://github.com/tsmvision/gown/actions/runs/53076254153) for item 05.
- Compared the [pinned selector and slice rules](go-reuse.md#selector-and-slice-origins). Resolving a child view previously discarded the record field along with the relative index. Retain the field for overlap checks, continue treating two slices of a single standalone buffer conservatively and keep runtime bounds separate.
- Expected desktop output is 3, 2, 42 and 1 for the [valid case](../tests/pass/field-view.gown). Require [E201 on line 17](../tests/fail/field-view-conflict.gown) with the loan start and final read on lines 16 and 18. The [compiler tests](../compiler/gownc/tests/subranges.rs) also cover append and whole-record replacement. Both manuals now describe the rule.

### 2026-12-31 · Item 07 · Borrowed result origins

- [2d4b48d](https://github.com/tsmvision/gown/commit/2d4b48d77d5abc4c3d1e72e6242424c1cfb90b31) passed [run 179](https://github.com/tsmvision/gown/actions/runs/53073121262), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164357830051). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164345013774) and [installation](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164352097324) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164345014026) and [installation](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164352097363) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164345013981) and [installation](https://github.com/tsmvision/gown/actions/runs/53073121262/job/164352097383) passed. This verifies the earlier branch at the fork point. It adds no credit to the new work list.
- The [field-view run](https://github.com/tsmvision/gown/actions/runs/53076625264) passed Windows desktop checks. Ubuntu and macOS were still running at this checkpoint.
- Adapt [call result flow](go-reuse.md#borrowed-result-flow) to require one surviving borrowed input. Return a buffer field without copying it, follow the owner through interface dispatch and a subslice, and prevent a field offset from being mistaken for a buffer offset. A whole-record argument stays protected until the last use.
- The [new tests](testing.md#borrowed-result-tests) cover both element types, caller-before-declaration diagnostics, writes during a loan, and an escape through a local receiver. Compare checking and emission, then verify the CLI leaves no artifact. Keep both manuals synchronized.

### 2026-12-31 · Item 08 · Cleanup order and memory safety review

- [11a9435](https://github.com/tsmvision/gown/commit/11a9435fb2296d468ee04a6dbc5280ece7fcf1fe) passed [run 180](https://github.com/tsmvision/gown/actions/runs/53074894148), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164359702561). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164350794619) and [installation](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164357742454) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164350794820) and [installation](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164357742442) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164350794936) and [installation](https://github.com/tsmvision/gown/actions/runs/53074894148/job/164357742488) passed.
- The first item now has complete hosted evidence. [06428b2](https://github.com/tsmvision/gown/actions/runs/53077405658) started the new borrowed-result cases. Checks on later items remain separate.
- Use [Go's distinction between outer and repeated registrations](go-reuse.md#deferred-cleanup-order) and Gown's existing reverse replay. Explicit fallible cleanup ends ownership even on failure. E204 now names this cause and the first cleanup. E206 explains reversed cleanup and inspection registrations. [New cases](diagnostics.md#repeated-or-misordered-cleanup) must produce neither IR nor executables.
- Follow the [second demonstration](testing.md#memory-safety-demonstration) on this revision. Two calls must release two owner collections and four buffers. Compare the full order and release totals at both optimization levels. A trap still terminates without unwinding. Verify on the hosted jobs before crediting this review.

### 2026-12-31 · Items 02–04 verified and item 09 · Scoped raw access

- [08ba846](https://github.com/tsmvision/gown/commit/08ba846107391e7b1234b9e0a30361445c017a28) passed [run 181](https://github.com/tsmvision/gown/actions/runs/53075238073), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164360180221). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164351904892) and [installation](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164359957226) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164351904805) and [installation](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164359957219) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164351904529) and [installation](https://github.com/tsmvision/gown/actions/runs/53075238073/job/164359957212) passed.
- [c873dd6](https://github.com/tsmvision/gown/commit/c873dd6c40be0345039b70e1aa8fd4ca7608e25d) passed [run 182](https://github.com/tsmvision/gown/actions/runs/53075518188), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164360057515). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164352845086) and [installation](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164359625645) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164352844797) and [installation](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164359625616) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164352845106) and [installation](https://github.com/tsmvision/gown/actions/runs/53075518188/job/164359625618) passed.
- [8132a31](https://github.com/tsmvision/gown/commit/8132a31ebf8500d21e123dd5626baab7433552ff) passed [run 183](https://github.com/tsmvision/gown/actions/runs/53075863399), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164361042841). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164353977379) and [installation](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164360926155) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164353977109) and [installation](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164360926187) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164353977328) and [installation](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164360926159) passed.
- At 21:48 New York a separate notification reported 4 of 32 accepted. The [first demonstration](compatibility.md#reproduce-the-first-stage) passed on 8132a31, including the Gown 1.0.0 consumer, the final-byte reader behavior and the source comparison. The comparison covers a bounded set of programs and API declarations.
- Adapt the [Go pointer contract](go-reuse.md#raw-access-to-integer-storage) to retain the live integer owner, exact width and access mode. The parser resets permission for every function literal. [Scoped lowering](architecture.md#scoped-pointer-lowering) reuses checked MIR. Ordinary conflicts still fail with E201. Stored raw addresses, arbitrary addresses and unscoped dereferences are outside this operation.
- Run [raw-word and both rejection cases](testing.md#scoped-raw-access-checks) with the desktop suites. Check the core profile and formatting in the Rust suite. Verify the documentation, manual output, source pin, archive metadata and support matrix before pushing.

### 2026-12-31 · Item 09 · Diagnostic coverage correction

- [Run 188](https://github.com/tsmvision/gown/actions/runs/53078315458) stopped on Windows, Ubuntu and macOS at the diagnostic coverage assertion. The compiler added E304. The manual error index and executable compatibility rows omitted the new code. No acceptance credit was given.
- Added the new block and raw-address productions to both grammars, paired the working program with the unscoped rejection and extended the preflight checker to compare all three code lists. In-memory removal of E304 from each user-facing list makes the preflight fail. The corrected lists agree.

## Resume in order

1. Read the latest owner instruction, this checkpoint and `target/gown-progress.json` if present. Check the last delivered New York hour and next deadline. The latest local record and conversation prevent duplicate reports.
2. Inspect `git status -sb`, `git diff`, `git diff --cached`, `git branch -vv` and `git ls-remote --heads origin`. Compare `HEAD`, the fork point, remote branch, `main` and last fully verified SHA. Preserve untracked and staged user files.
3. Recheck each pending [Actions run](https://github.com/tsmvision/gown/actions/workflows/desktop.yml) on the exact SHA. An earlier success remains evidence for its own work only. Fix the first failure and resume at the first incomplete item. Work on independent tests or documentation while jobs run.
4. On `stop` or `pause`, stop further implementation and record the time, last delivered and next report, stage, item, completed checkpoints, base, local and remote tips, changed files, pending changes, commands, outcomes, failing test, jobs, limitations and the first next action here and in the local record. Push reviewed work to the active branch. Preserve unfinished changes and stop reporting. On `resume`, reconcile Git and hosted results, refresh the forecast and continue immediately.

## Record for each release

For each item record the source commit and path, changed Gown locations, implementation difference, reproducer and expected outcome, diagnostic and location, output protection, artifact ownership, local checks and host results. Include SHA-specific links to Windows, Ubuntu, macOS, installation and archive qualification. Document any remaining blocker. Keep earlier attempts and corrections distinct. Record a tag and branch cleanup only after remote verification.
