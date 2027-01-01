# Gown progress and resumption

[Work list](go-implementation-plan.md) · [Stable-source policy](go-language-plan.md) · [Reporting](roadmap.md#hourly-report) · [Prior work log](go1-port-log.md)

## Documentation completed

The change of direction is documented and checked. The plan was pushed at [11a9435](https://github.com/tsmvision/gown/commit/11a9435fb2296d468ee04a6dbc5280ece7fcf1fe) and the [support comparison](compatibility.md#supported-behavior-in-go1275) at [8132a31](https://github.com/tsmvision/gown/commit/8132a31ebf8500d21e123dd5626baab7433552ff). [Ubuntu verified the source and work list](https://github.com/tsmvision/gown/actions/runs/53075863399/job/164353977109). The first completion update was part of routine progress. A separate notification was sent at 21:35 New York on 2026-12-31.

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
| Stage | 8 of 8. Native integration and release. Six demonstrations are complete. |
| Current item | 32 of 32. Verify release evidence and qualify the final distribution before publication. |
| Accepted items | 24 of 32 (75%). Verified items 01, 02, 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24. The latest accepted revision is `96487f6`. |
| First open checks | Verify the corrected distribution on the current branch. Check source, all installations, archives and final publication before cleanup. |
| Last report | 2026-12-31 23:00 New York. Next report at 00:00 on 2027-01-01 New York. |
| Release estimate | 00:25–01:25 on 2027-01-01 New York, low confidence. Includes the remaining verification rounds, macOS queues and publication. |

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
- The [comparison](compatibility.md#supported-behavior-in-go1275) covers 12 behavior pairs. Each positive program is in the desktop run and build suite. Each negative case has a tested source line and diagnostic. The [upstream API inventory](https://github.com/golang/go/blob/go1.27.5/api/go1.27.txt) has 317 rows covering 24 distinct packages. Verify every package's disposition separately from Gown runtime coverage.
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

### 2026-12-31 · Item 10 · Checked offsets at the C boundary

- [35519f9](https://github.com/tsmvision/gown/commit/35519f9ee32b0fa803bf936e5d259f7ec6e5513e) passed [run 184](https://github.com/tsmvision/gown/actions/runs/53076254153), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164362631902). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164355206407) and [installation](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164362495055) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164355205942) and [installation](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164362495040) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164355206293) and [installation](https://github.com/tsmvision/gown/actions/runs/53076254153/job/164362495019) passed.
- Run 184 verifies item 05. The [corrected diagnostic coverage](https://github.com/tsmvision/gown/actions/runs/53078623335) is being tested separately from this change.
- Adapt [Go conversion and Add](go-reuse.md#checked-address-conversion) by retaining the base slot and checking a literal byte offset before projecting an element. No address integer, unchecked conversion or escape is available. Reset imported C symbols for each package. Check each raw argument against a synchronous C signature and retain it for ordinary alias analysis.
- The [native checks](testing.md#native-pointer-checks) use a generated C header, a three-word array and one callback in each build. Test offsets 0, 4 and 8 at both optimization levels. Reject null storage, a misplaced byte, a past-end address and retention. In Rust also test incompatible signatures, shared writes, deferral, repeated addresses and a large displacement. The caller must uphold the [foreign contract](platform-abi.md#checked-element-addresses).

### 2026-12-31 · 22:00 New York hourly report

- Stage 3 of 8, item 11 of 32 at 40%. Nested record layout and static queries are implemented locally. The C probe and hosted verification remain. Expected completion 22:28–22:55 New York, low confidence based on recent hosted runs and queue delays. Six of 32 items (19%) accepted through 910bbe9. Active release/go1.27.5 at 7543264. Overall release estimate pending further comparable stages.
- [06428b2](https://github.com/tsmvision/gown/actions/runs/53077405658) · desktop windows-2025 success, desktop macos-26 in_progress, desktop ubuntu-24.04 success.
- [3cb26ec](https://github.com/tsmvision/gown/actions/runs/53077782196) · desktop windows-2025 success, desktop macos-26 in_progress, desktop ubuntu-24.04 success.
- [70f5794](https://github.com/tsmvision/gown/actions/runs/53078623335) · desktop windows-2025 in_progress, desktop macos-26 in_progress, desktop ubuntu-24.04 in_progress.
- [7543264](https://github.com/tsmvision/gown/actions/runs/53078915645) · desktop macos-26 in_progress, desktop windows-2025 in_progress, desktop ubuntu-24.04 in_progress.

### 2026-12-31 · Item 11 · Nested native records and layout queries

- [910bbe9](https://github.com/tsmvision/gown/commit/910bbe9ef29c5cee6097a873acfdf0d03dd8c08c) passed [run 185](https://github.com/tsmvision/gown/actions/runs/53076625264), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164364642752). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164356403657) and [installation](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164364341466) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164356404030) and [installation](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164364341476) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164356404075) and [installation](https://github.com/tsmvision/gown/actions/runs/53076625264/job/164364341440) passed.
- The 22:00 notification initially linked to run 186 for the sixth item. The correction identifies run 185. The reported SHA and accepted total were unchanged. The [offset and C bridge run](https://github.com/tsmvision/gown/actions/runs/53078915645) passed Windows desktop checks.
- Adapt [Go field placement and trailing padding](go-reuse.md#native-field-offsets) to naturally aligned integer records. A native child must be declared earlier. Queries read type metadata only. Preserve child definitions and member order in generated C and LLVM, and size message slots for the padded record.
- Use the [native layout cases](testing.md#native-layout-checks) to verify the generated header, actual field mutation and seven layout values at both optimization levels. Reject private children and custom alignment at their declarations. Arbitrary packing, recursive layouts and nested native JSON decoding remain unsupported.

### 2026-12-31 · Item 12 · Consuming buffer growth and failure cleanup

- [06428b2](https://github.com/tsmvision/gown/commit/06428b2220f94a2ae9ac75e2c3409036137cfc45) passed [run 186](https://github.com/tsmvision/gown/actions/runs/53077405658), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164366643858). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164358919108) and [installation](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164366474698) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164358919526) and [installation](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164366474737) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164358919464) and [installation](https://github.com/tsmvision/gown/actions/runs/53077405658/job/164366474677) passed.
- Run 186 fully verifies item 07. The [cleanup run](https://github.com/tsmvision/gown/actions/runs/53077782196) passed all three desktop checks. Installations were running. In [run 191](https://github.com/tsmvision/gown/actions/runs/53079620238) Ubuntu completed the nested layout program and C probe.
- Retain the [Go zero-size and allocation-size checks](go-reuse.md#allocation-and-failed-growth). The buffer append failure path now releases its consumed allocation through the same provider before trapping. It leaves unrelated owners alone. A faulty provider that frees old storage on resize failure violates the interface.
- Use the [third demonstration](testing.md#native-memory-demonstration) to check the same native program on success and three allocation failures at both optimization levels. The provider observes original bytes before freeing them. The two word-order probes check zero, one, three or seven bytes. The literal map merge releases its failed destination buffer. E301 rejects an ownership transfer to a C function and E302 rejects core allocation.

### 2026-12-31 · Item 08 verified and native sanitizer correction

- [3cb26ec](https://github.com/tsmvision/gown/commit/3cb26ec88e2e5965edc9a6f9e7613550d707c610) passed [run 187](https://github.com/tsmvision/gown/actions/runs/53077782196), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164367206912). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164360127878) and [installation](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164367092666) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164360128127) and [installation](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164367092656) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164360128087) and [installation](https://github.com/tsmvision/gown/actions/runs/53077782196/job/164367092673) passed.
- The second demonstration passed. Both optimization levels reported six acquisitions and six releases and the expected order on normal and early returns. A separate notification at 22:07 New York reported 8 of 32 complete.
- The [Ubuntu job in run 189](https://github.com/tsmvision/gown/actions/runs/53078623335/job/164362799285) and [run 190](https://github.com/tsmvision/gown/actions/runs/53078915645/job/164363731157) reached the sanitizer suite after passing the diagnostic coverage test. A scalar-only local word produced no instrumented access. The three affected fixtures now traverse caller-provided storage. Keep the mandatory check for an actual AddressSanitizer report call in each module. Credit items 09–12 only on a fully successful revision.

### 2026-12-31 · Item 13 · Scanner and statement boundaries

- Windows passed on runs 189 and 190. Both Ubuntu and macOS failed the sanitizer check on those revisions. The borrowed-address correction is on [3742bc1](https://github.com/tsmvision/gown/commit/3742bc1b0d5db82828584448c3e039b49537baad).
- Adapt [the pinned scanner rules](go-reuse.md#decimal-digits-and-statement-boundaries) and register `scanner_test.go` as a source companion. Source identity, the new decimal production, the synchronized manuals and the support matrix passed local checks.
- Run [the scanner demonstration](testing.md#scanner-and-parser-checks) with the new line-ending, separator and borrow cases on all three hosts. Check failure locations before accepting the item.

### 2026-12-31 · Item 14 · Promoted keys and owner transfers

- The pinned [implementation and tests](go-reuse.md#promoted-keys-in-struct-literals) use a single name for a promoted key. An embedded type supplies the path. Preserve explicit named-field scope and package privacy.
- The frontend records embedding, the type checker checks the shallowest paths and overlapping storage, and MIR keeps the lexical evaluation order. LLVM stores embedded scalars inline and skips them during owner cleanup. Check the [execution order and rejections](testing.md#promoted-keys-and-move-order) before acceptance.
- [Run 191 on Ubuntu](https://github.com/tsmvision/gown/actions/runs/53079620238/job/164365982566) reached the same missing sanitizer coverage in `raw-word.gown`. Keep the original check enabled in the cumulative runs.

### 2026-12-31 · Item 15 · Method type arguments

- Use [the pinned method cases](go-reuse.md#generic-methods-on-concrete-records) to specialize per receiver. The [demonstration](testing.md#generic-method-dispatch) combines an embedded initializer and explicit, inferred and forwarded calls on a borrowed receiver. Only the receiver can gain an implicit exclusive borrow.
- [Run 191 on macOS](https://github.com/tsmvision/gown/actions/runs/53079620238/job/164365982889) and [run 192](https://github.com/tsmvision/gown/actions/runs/53080038895) stopped at the old sanitizer case. The corrected [run 193](https://github.com/tsmvision/gown/actions/runs/53080296077) passed Ubuntu and Windows. Wait for macOS, installation and distribution evidence before accepting items 09–12.
- [Run 194](https://github.com/tsmvision/gown/actions/runs/53080895649) passed the Windows desktop. [Run 195](https://github.com/tsmvision/gown/actions/runs/53081513670) is checking promoted keys. Local source and manual checks passed.

### 2026-12-31 · Item 15 · Receiver test correction

- All hosts in [run 196](https://github.com/tsmvision/gown/actions/runs/53082026259) diagnosed the unknown type `mutBox` in the negative fixture. Separate `mut` from `Box`. Keep `E203` as the required error on the call, check its reference to line 8 and compile an exclusive receiver as the positive control.
- Ubuntu and Windows passed the desktop checks on [run 194](https://github.com/tsmvision/gown/actions/runs/53080895649). Native and scanner acceptance still needs the remaining hosted evidence.

### 2026-12-31 · Items 09–12 verified and item 16 · Bound method values

- [3742bc1](https://github.com/tsmvision/gown/commit/3742bc1b0d5db82828584448c3e039b49537baad) passed [run 193](https://github.com/tsmvision/gown/actions/runs/53080296077), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164375845937). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164368210402) and [installation](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164375732408) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164368210108) and [installation](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164375732365) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164368210458) and [installation](https://github.com/tsmvision/gown/actions/runs/53080296077/job/164375732417) passed.
- At 22:32 New York the third demonstration was reported separately. The native C provider confirmed the successful result and balanced releases across three allocation failures at both optimization levels. All three desktop and installation jobs plus archive qualification passed at the corrected revision.
- The [fourth demonstration](testing.md#bound-method-demonstration) joins a borrowed receiver, callback forwarding, a projected interface and post-call mutation with the promoted key and generic method cases. Check wrong permissions, escaped loans and moves before counting the stage.
- [Run 197](https://github.com/tsmvision/gown/actions/runs/53082220775) passed on the Windows desktop after the input correction. Keep the remaining hosts and installation results pending.

### 2026-12-31 · Item 13 verified and item 17 · Channel ownership

- [cf9511f](https://github.com/tsmvision/gown/commit/cf9511fc480b9503dd5b881eeb156e518d7bdf48) passed [run 194](https://github.com/tsmvision/gown/actions/runs/53080895649), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164377281619). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164370136814) and [installation](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164377175292) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164370136530) and [installation](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164377175226) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164370136820) and [installation](https://github.com/tsmvision/gown/actions/runs/53080895649/job/164377175279) passed.
- The [pinned channel paths](go-reuse.md#channel-handoff-and-queued-ownership) require distinct observations. The new buffered program queues its message before launching the receiver. The existing zero-capacity program requires a rendezvous.
- Preserve the source note on `E205` for an explicitly dereferenced loan. The [channel allocation checks](testing.md#channel-allocation-checks) require the original byte to be released exactly once after the receiver changes it. Verify counts independently at each optimization level and worker count.

### 2026-12-31 · Item 18 · Select and cancellation

- Replayed the [pinned test design](go-reuse.md#selection-cancellation-and-cleanup) with a byte owner per evaluation. Require three winning sends, the seven losing values and all twelve releases across both optimization levels and worker counts. Preserve `E204` after a conditional move and `E205` for an escaping loan even on a disabled case.
- The [cancellation test](testing.md#selection-under-load) observes wait registration before closing the gate. It counts each task by identity and waits for reclamation before starting the next round. The [channel run](https://github.com/tsmvision/gown/actions/runs/53083224524) is checking the external allocator on all hosts.

### 2026-12-31 · Item 14 verified and item 19 · Nested group captures

- [5812bc9](https://github.com/tsmvision/gown/commit/5812bc92870050ea3d41bcb9307bf15cd62dab6c) passed [run 195](https://github.com/tsmvision/gown/actions/runs/53081513670), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164379423944). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164372110436) and [installation](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164379321796) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164372110402) and [installation](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164379321715) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164372110070) and [installation](https://github.com/tsmvision/gown/actions/runs/53081513670/job/164379321705) passed.
- The [capture walker](go-reuse.md#nested-worker-captures) now enters a literal supplied to a nested group launch. Preserve lexical depth at the parser and trace a use in the innermost task back to its first enclosing move. Check direct interface and bound-method capture failures on all hosts.
- Use the [joined program](testing.md#joined-worker-ownership) to check ownership, output order and the original byte at its final release. Compare with the [preceding select run](https://github.com/tsmvision/gown/actions/runs/53083499057).

### 2026-12-31 · Item 16 · Hosted lint correction

- [Run 198](https://github.com/tsmvision/gown/actions/runs/53082868236) passed Windows. Ubuntu Clippy rejected the redundant unit expression in the successful receiver arm at `sema/methods.rs:42`. Use an empty arm for both accepted receiver families. The field exclusion and receiver permissions are unchanged.
- Runs 199 through 201 also contain that expression. Require a new cumulative desktop, install and archive result before accepting the affected work.

### 2026-12-31 · Item 20 · Socket progress and task shutdown

- Compared the pinned scheduler with Gown and kept the existing per-worker queues. [The new probe](testing.md#socket-progress-and-task-shutdown) observes a real socket suspension before starting the relay. Each round requires two stack releases, including when the read fails.
- [Run 197](https://github.com/tsmvision/gown/actions/runs/53082220775) passed all three desktop jobs for item 15. Check installation and archive qualification separately.

### 2026-12-31 · Item 21 · Unicode 17, valid scalars and lossless byte views

- [32d245f](https://github.com/tsmvision/gown/commit/32d245f21110554a615e0947dddbcc68b811773c) passed [run 197](https://github.com/tsmvision/gown/actions/runs/53082220775), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164381153537). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164374418059) and [installation](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164380859955) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164374417877) and [installation](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164380859971) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164374418055) and [installation](https://github.com/tsmvision/gown/actions/runs/53082220775/job/164380859954) passed.
- Compared 1,892 category triples, 336 case ranges and 94 special folds against the pinned Go 1.27.5 tables. The [generation check](go-reuse.md#unicode-17-and-utf-8-in-go1275) validates Unicode 17.0.0 and all 25 spaces. Text, bytes, MIME, PEM and compile-time bounds now agree about U+180E.
- [Boundary tests](../tests/pass/go-utf8.gown) decode every string and byte suffix, reject surrogate and out-of-range prefixes and preserve arbitrary input with [ReadBytes](../tests/pass/go-buffer-text.gown). The archived inventory reads its frozen revision.

### 2026-12-31 · Item 22 · Relocating owner collections

- Reviewed the existing Go 1.27.5 `nextslicecap` adaptation against [the pinned routine](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/slice.go#L326-L355). The [new desktop probe](testing.md#relocation-and-single-ownership) forces every growth to relocate. It checks four moves in the generic example and compares two larger workloads.
- The compiler tests compare the loan and first move notes with both validation paths. Runs 198 and 199 failed on the earlier redundant expression. Ubuntu in run 200 reported the same lint before the fix in [run 202](https://github.com/tsmvision/gown/actions/runs/53084159473).

### 2026-12-31 · Item 21 · Latin-1 and Georgian reference correction

- [Run 204](https://github.com/tsmvision/gown/actions/runs/53085008250) reported stale expectations on Ubuntu and macOS. Go 1.27.5 classifies § and ¶ as punctuation, ª and º as uncased letters and lowercases U+1C90 to U+10D0. Check the combined letter bits from `graphic.go` and compare all 256 Latin-1 expectations with the upstream property array in the source job.
- The runtime tables already matched Go. Updated the independent example and its static check. Run 205 predates this correction.

### 2026-12-31 · 23:00 New York hourly report

- Stage 6 of 8, item 23 of 32 at 20%. Accepted 15 of 32 (47%). The current low-confidence estimate is 23:27–23:59 New York. The earlier plan is complete at 26 of 26. Last fully verified revision `32d245f`. All three desktop jobs for `70eb4d2` are running. Installation and archive checks are pending. The release estimate still needs comparable results.
- [12c1157](https://github.com/tsmvision/gown/actions/runs/53083884557) · desktop windows-2025 success, desktop macos-26 in_progress, desktop ubuntu-24.04 failure.
- [0a64e4f](https://github.com/tsmvision/gown/actions/runs/53084159473) · desktop ubuntu-24.04 in_progress, desktop macos-26 in_progress, desktop windows-2025 success.
- [cb1ce09](https://github.com/tsmvision/gown/actions/runs/53084332392) · desktop windows-2025 success, desktop ubuntu-24.04 in_progress, desktop macos-26 in_progress.
- [fbd20fd](https://github.com/tsmvision/gown/actions/runs/53085296486) · desktop windows-2025 in_progress, desktop macos-26 failure, desktop ubuntu-24.04 in_progress.
- [70eb4d2](https://github.com/tsmvision/gown/actions/runs/53085396758) · desktop windows-2025 in_progress, desktop macos-26 in_progress, desktop ubuntu-24.04 in_progress.

### 2026-12-31 · Item 23 · Whole-stream reads and bounded copies

- Ported the current `ReadAll` chunk strategy and the final-count rules for `CopyN`, `ReadAtLeast` and `ReadFull`. [Tests](testing.md#whole-stream-reads-and-exact-lengths) distinguish an exact transfer from premature EOF and other causes. Changed both manuals together.
- The corrected Unicode and collection checks are in [run 206](https://github.com/tsmvision/gown/actions/runs/53085396758). Runs 204 and 205 used the earlier Latin-1 and Georgian expectations on all hosts.

### 2026-12-31 · Item 24 · File, path and time integration

- [The new desktop demonstration](testing.md#file-and-collection-demonstration) takes a binary header and payload through a borrowed collection view and a native file writer. It checks a missing permission, a two-byte header, an expired pre-read deadline and two successful truncating copies at both optimization levels.
- [Run 206](https://github.com/tsmvision/gown/actions/runs/53085396758) passed Windows with forced relocation and corrected Unicode 17 masks. Ubuntu and macOS are still pending. The earlier failures through 201 had the receiver lint removed in 202.

### 2026-12-31 · Fourth demonstration, items 16–19 and item 25

- [0a64e4f](https://github.com/tsmvision/gown/commit/0a64e4f7d227a398dc1071572f67619ec0a03457) passed [run 202](https://github.com/tsmvision/gown/actions/runs/53084159473), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164387585609). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164380547514) and [installation](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164387461848) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164380547151) and [installation](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164387461851) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164380547327) and [installation](https://github.com/tsmvision/gown/actions/runs/53084159473/job/164387461905) passed.
- The fourth demonstration passed. A method with its own type parameter on a nested initializer reported 42, 43, 44, 45, 46 and 3. A bound method forwarded as a callback reported 40, 42, 42 and 43. Invalid constraints, lifetime escapes and conflicting receiver loans failed before output. A separate notification at 23:08 New York reported 19 of 32 accepted.
- The same revision verifies the one-byte channel owners, discarded select values, 256 awakened tasks and nested worker captures in items 17–19. The socket probe is separate.
- Item 25 compares 140 signed and unsigned endpoint conversions and preserves the four parse causes across wrapping. The [formatter and parser](go-reuse.md#integer-conversion-in-go1275) reuse the pinned source. Both manuals describe the change from the former unsigned overflow result.

### 2026-12-31 · Fifth demonstration and item 26 · JSON and MIME boundaries

- [cb1ce09](https://github.com/tsmvision/gown/commit/cb1ce09ec7b48b1f10de777972b787454c95800d) passed [run 203](https://github.com/tsmvision/gown/actions/runs/53084332392), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164388244584). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164381102936) and [installation](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164388100155) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164381103188) and [installation](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164388100100) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164381103222) and [installation](https://github.com/tsmvision/gown/actions/runs/53084332392/job/164388100156) passed.
- The fifth demonstration passed. On one and three workers at both optimization levels the socket probe reported 42, 0 and -1, with two retired stacks per round. The channel probes released four of four owners, the select probe released twelve of twelve, and the borrowed send failed with E205 on line 4. A separate notification at 23:10 New York reported 20 of 32 accepted.
- Compared Go 1.27.4 (`7b28810`) to the selected tree. The [data regression cases](testing.md#data-boundary-regressions) cover all nine new disposition examples and the two repeated-error inputs under a counting allocator. The Unicode, stream and native file checks have passed Windows on their respective commits.

### 2026-12-31 · Item 27 · HTTP lifetimes and truncated bodies

- The transport distinguishes premature EOF from successful completion. The loopback peer drains the request, sends two of five promised bytes and either finishes or closes. Check the owned result and all 42 closes with 20 workers, cancellation and zero live allocations at O0 and O2.
- An escaping request now identifies the HTTP request by name at the task launch. Check E207, the binding and capture notes, the remedy and absence of output on four commands.
- The pinned Go comparison now includes the transport tests, transfer parser, request and response sources. The 82 source identities, manual check and static release checks passed. Hosted results remain pending.

### 2026-12-31 · Item 28 · Pinned applications after installation

- Adapted the pinned Go import stack to show the first closing edge and full dependency path in E101. The active stack already contains each edge, so successful resolution does no extra traversal.
- The packaged shop test serves a quote over loopback using the pinned supplier. Compare IR and output across two clean paths, test a missing requirement and a dependency cycle on five commands, verify failed builds preserve the previous binary and recover identical IR after repair.
- Static checks passed. Run 206 passed all desktops and two installations. Each review still requires its full set of jobs.

### 2026-12-31 · Item 29 · C and C++ through one generated header

- The C++17 caller checks exact packet fields, negative and positive 64-bit values, adjacent records, the unsigned array, both callback directions and one paired release. Both desktop and clean installation suites run C11 and C++17 at O0 and O2.
- The desktop rejection set now includes raw address escape on five commands. Verified 83 source identities including the header generator in cmd/cgo/out.go and checked all document links. Hosted execution remains open.

### 2026-12-31 · Item 30 · Phase counters and workload reports

- [70eb4d2](https://github.com/tsmvision/gown/commit/70eb4d2642d05e63a86827257d67812b0e8efe7f) passed [run 206](https://github.com/tsmvision/gown/actions/runs/53085396758), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164393409107). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164384485823) and [installation](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164391327862) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164384486152) and [installation](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164391327828) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164384486086) and [installation](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164391327993) passed.
- Observed the [three desktop measurements](testing.md#initial-observations-on-the-three-hosts) and Unix sanitizer results at 70eb4d2. All trials balanced allocation and release counts. Record the candidate’s higher allocation count and the coarse Windows CPU readings for follow-up.
- The archive manifest retains eight samples and environment data. Archive qualification recomputes medians and rejects mismatched builds, counters and output digests. Ten modified workload reports failed as expected. Await the new phase measurements before accepting item 30.

### 2026-12-31 · Items 23–24 verified and item 31 · Distribution candidate

- [b6b6db9](https://github.com/tsmvision/gown/commit/b6b6db9b4fe24513de9dee74c25ef7667d43467b) passed [run 207](https://github.com/tsmvision/gown/actions/runs/53085803916), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164394900717). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164385753564) and [installation](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164393318686) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164385753897) and [installation](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164393318724) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164385753841) and [installation](https://github.com/tsmvision/gown/actions/runs/53085803916/job/164393318728) passed.
- [96487f6](https://github.com/tsmvision/gown/commit/96487f6bd500fa4d9c1db0655dc6d7a8e1b21f80) passed [run 208](https://github.com/tsmvision/gown/actions/runs/53086033799), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164394972078). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164386497229) and [installation](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164393597897) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164386497271) and [installation](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164393597876) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164386496967) and [installation](https://github.com/tsmvision/gown/actions/runs/53086033799/job/164393597943) passed.
- At 23:30 New York a separate sixth demonstration reported 24/32 (75%). The 4,356-byte copy preserved the input with both buffering strategies. The failure tests checked error identity, close counts and balanced memory.
- The [matrix](compatibility.md#supported-behavior-in-go1275) now covers 20 positive and negative desktop pairs. The two manuals and [migration checks](migration.md#from-gown-100-to-go1275) identify go1.27.5. A local archive layout check followed links in 41 Markdown documents.
- The [publisher](../scripts/release.py) accepts only the matching annotated tag on main and uses the same verified distribution. Tests rejected an old version, branches, foreign repository, lightweight or nested tags and wrong targets. Publication still awaits final qualification and remote verification.

### 2026-12-31 · Final qualification · Follow up on workload measurements

- The [candidate at 3fdf624](https://github.com/tsmvision/gown/actions/runs/53088943269) includes the publication guard and frozen interface. The remote main is still c087878 and the new Gown tag is unused.
- The [Windows measurements](https://github.com/tsmvision/gown/actions/runs/53088264972/job/164393614164) isolated 64 extra allocations to 64 HTTP successes. The handler now uses a static shared string for the fixed reason phrase. The existing loopback tests compare exact replies and resource counts. Check the new measurement independently of the earlier candidate.

### 2026-12-31 · Item 32 · Verify the full distribution before tagging

- Review identified a missing evidence.json write in the notes refactor at 3fdf624 and in its successor 52ae88a. Neither candidate can qualify. The corrected preparation step saves the evidence before comparing it with the three archives. The independent fixture calls both the real preparation and verification paths.
- The [release fixture](../tests/release_archive.py) accepted three synthetic targets and seven assets, then rejected a stale run, notes, checksums, missing compiler and changed shared files. The fixture never executes the placeholder binaries. The qualifying native checks still run in GitHub Actions.
- The upstream distribution tool reads the version from [cmd/dist/build.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/dist/build.go#L370-L398). The Gown report identifies its own commit and the exact upstream source tree independently. Remote main and the release tag remain unchanged.

## Resume in order

1. Read the latest owner instruction, this checkpoint and `target/gown-progress.json` if present. Check the last delivered New York hour and next deadline. The latest local record and conversation prevent duplicate reports.
2. Inspect `git status -sb`, `git diff`, `git diff --cached`, `git branch -vv` and `git ls-remote --heads origin`. Compare `HEAD`, the fork point, remote branch, `main` and last fully verified SHA. Preserve untracked and staged user files.
3. Recheck each pending [Actions run](https://github.com/tsmvision/gown/actions/workflows/desktop.yml) on the exact SHA. An earlier success remains evidence for its own work only. Fix the first failure and resume at the first incomplete item. Work on independent tests or documentation while jobs run.
4. On `stop` or `pause`, stop further implementation and record the time, last delivered and next report, stage, item, completed checkpoints, base, local and remote tips, changed files, pending changes, commands, outcomes, failing test, jobs, limitations and the first next action here and in the local record. Push reviewed work to the active branch. Preserve unfinished changes and stop reporting. On `resume`, reconcile Git and hosted results, refresh the forecast and continue immediately.

## Record for each release

For each item record the source commit and path, changed Gown locations, implementation difference, reproducer and expected outcome, diagnostic and location, output protection, artifact ownership, local checks and host results. Include SHA-specific links to Windows, Ubuntu, macOS, installation and archive qualification. Document any remaining blocker. Keep earlier attempts and corrections distinct. Record a tag and branch cleanup only after remote verification.
