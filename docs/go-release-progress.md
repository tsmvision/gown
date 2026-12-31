# Gown release progress and resumption

Read this page on startup and after a pause. Check the repository and the latest owner instruction before choosing the next action. Update this page with each implementation checkpoint so resumption works from a fresh checkout.

## Current checkpoint

| Item | Last recorded state |
|---|---|
| Published Gown release | [`v1.0.0`](https://github.com/tsmvision/gown/releases/tag/v1.0.0) at [`ca03753`](https://github.com/tsmvision/gown/commit/ca03753518510f85020ad01f94372dd147bbca83). All 26 milestones are complete. Preserve this tag and its assets. |
| Release evidence | [Desktop checks](https://github.com/tsmvision/gown/actions/runs/52911036923), [publication](https://github.com/tsmvision/gown/actions/runs/52913377884) and [distribution record](release-plan.md#final-distribution). |
| Work after 1.0.0 | Active since 2026-12-31 at the owner's request. [Release rules](go-language-plan.md#release-workflow), [296 exact release IDs](go-release-index.md) and [individual implementation plans](go-implementation-plan.md) are documented. Continue through the official sequence until the owner pauses or changes scope. |
| Later releases verified | **0 of 296** as of the 2026-12-31 upstream review. The finished 26 milestones are counted separately. Tests of planning documents do not verify a port. |
| Active implementation | `release/go1.0.1` (1 of 296) from [verified main](https://github.com/tsmvision/gown/commit/c0878787a5be7bf248df9462c89793705df9f2eb). [Establish the inherited baseline](go-implementation-plan.md#establish-the-go1-baseline), then apply the [first patch](go-releases/2012.md#go101). |
| First Go comparison | [`go1`](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d) to [`go1.0.1`](https://github.com/golang/go/tree/2fffba7fe19690e038314d17a117d6b87979c89f). The first focus is closure escape analysis and lifetime diagnostics. |
| First open checks | Verify map results, MIME headers, PEM handling and ASN.1 length validation. Continue with SQL argument conversion, the remaining [patch cases](go1-baseline.md#first-patch-review), inherited API gaps and migrations for later features. |

## go1.0.1 work log

### 2026-12-31 · Release identity

The starting commit [c087878](https://github.com/tsmvision/gown/commit/c0878787a5be7bf248df9462c89793705df9f2eb) integrates the 296 plans. [Run 84](https://github.com/tsmvision/gown/actions/runs/53031713845) verified this documentation revision. All eight jobs passed. The planning branch was removed after verification. The existing `v1.0.0` tag remains at `ca03753`.

| Host | Native and package | Clean installation |
|---|---|---|
| Windows | [Passed](https://github.com/tsmvision/gown/actions/runs/53031713845/job/164209552348) | [Passed](https://github.com/tsmvision/gown/actions/runs/53031713845/job/164213519413) |
| Ubuntu | [Passed](https://github.com/tsmvision/gown/actions/runs/53031713845/job/164209552390) | [Passed](https://github.com/tsmvision/gown/actions/runs/53031713845/job/164213519560) |
| macOS | [Passed](https://github.com/tsmvision/gown/actions/runs/53031713845/job/164209552428) | [Passed](https://github.com/tsmvision/gown/actions/runs/53031713845/job/164213519455) |

The [first patch](go-releases/2012.md#go101) is in progress on `release/go1.0.1`. The commit containing this entry introduces [VERSION](../VERSION) from the Go tag, the [version command](go-reuse.md#release-identity-in-go101) and exact CI, package and manual IDs. Test `gown version` for `gown version go1.0.1`. Reject `gown version extra` and inconsistent library stamps. The Cargo manifests and local package format remain unchanged. See [release checks](testing.md#desktop-acceptance) for the required hosted evidence.

Use `git log -1 --format=%H -- docs/go-release-progress.md` for the latest recorded tip and `git rev-parse HEAD` for the working tip. Confirm the corresponding [run](https://github.com/tsmvision/gown/actions/workflows/desktop.yml?query=branch%3Arelease%2Fgo1.0.1) before crediting any new result. Next, compare the inherited Go 1 operations and review all 74 changed paths. Keep this release open until the [baseline and patch criteria](go-implementation-plan.md#establish-the-go1-baseline) pass.

### 2026-12-31 · Initial inventory and JSON keys

- [37b20ff](https://github.com/tsmvision/gown/commit/37b20ff26a4ee53375a49fd40dfe31716708bda5) passed [run 85](https://github.com/tsmvision/gown/actions/runs/53033832062), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164220981790). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164216526090) and [installation](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164220641845) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164216525957) and [installation](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164220641858) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164216525368) and [installation](https://github.com/tsmvision/gown/actions/runs/53033832062/job/164220641871) passed. Both Unix desktop jobs include the full regression, sanitizer and fuzz runs. This verifies the release ID change.
- [Baseline review](go1-baseline.md) records all 127 package paths, the four additional registered imports and 74 changed paths. Regenerate the per-declaration inventory with `python3 -B scripts/go1_inventory.py`. Package presence and the 24,534 API rows carry no completion credit.
- [JSON field keys](go-reuse.md#json-field-names-in-go101) now use the upstream punctuation rule and Unicode 6.0.0 tables. The offline comparison checks all 452 ranges. Require [hosted round trips and diagnostics](testing.md#go-101-field-names) on this commit. Verify the original field value and exact path after a failed decode.
- Next, adapt [escape analysis](go-releases/2012.md#go101) to nested worker captures. Keep the [inherited work](go1-baseline.md#inherited-package-review), migration tests and remaining patch cases open. Resume from the latest working revision on this branch.

### 2026-12-31 · Nested task captures

- [33e7f8e](https://github.com/tsmvision/gown/commit/33e7f8ebfcdd389ac1ed7c2cda0810aa5851204b) passed [run 86](https://github.com/tsmvision/gown/actions/runs/53034634685), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164223652956). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164219156232) and [installation](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164223461544) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164219156268) and [installation](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164223461497) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164219155982) and [installation](https://github.com/tsmvision/gown/actions/runs/53034634685/job/164223461512) passed. This covers the inventory and JSON revision.
- [Capture flow](go-reuse.md#nested-capture-flow-in-go101) now propagates free names to their original bindings. [Runtime and rejection tests](testing.md#go-101-nested-workers) check a moved byte buffer, a copied scalar and a retained channel. Require the same E204, E205 and E207 failures from the checker and emitter. A nested callback argument is still unsupported.
- Verify this commit on all three hosts. Review the [remaining changes](go1-baseline.md#first-patch-review), starting with the HTML and query escaping cases. Keep earlier gaps visible until the complete release is accepted.

### 2026-12-31 · Hourly report update

The owner added completion estimates to the existing progress report. A reminder for this conversation is active for each New York hour. The [report format](roadmap.md#hourly-report) also applies when the main task is still running. Check the local delivery record before repeating a report. A preview leaves the schedule unchanged. Preserve the time and forecasts on pause and refresh the estimate on resume.

The first post-1.0.0 version has no measured completion rate. Its initial planning scenario assumes one to three active development days per previously absent package path and another month for compiler, tool and integration work. Using the [109 paths](go1-baseline.md#reproduce-the-inventory) gives a provisional May to December 2027 range with low confidence under continuous work. Package sizes vary widely. Replace this scenario with measured throughput as groups of operations pass. It is an estimate for `go1.0.1` only.

### 2026-12-31 · HTML and query components

- [Nested workers](https://github.com/tsmvision/gown/commit/ee743de0b6cc5adeb43f8b03606f1fa6a494c4a0) passed the Windows desktop job. [Ubuntu](https://github.com/tsmvision/gown/actions/runs/53035343819/job/164221498124) reported six allocations and releases instead of five for [closure.gown](../examples/closure.gown) at O0. The parser counted an unconditional worker defer as a nested registration. Save the entry depth for each literal and restore its parent's depth on return. [IR tests](../compiler/gownc/tests/closures.rs) require zero queue entries for unconditional defers and one for a conditional defer. Retain the five-allocation expectation. Verify the fix and all other jobs on the next push.
- [2701b2e](https://github.com/tsmvision/gown/commit/2701b2e65b9b79866ea33c4d89e0fac63cdcf7ea) records the reporting change. This push includes the [HTML and URL implementations](go-reuse.md#html-and-query-escaping-in-go101) with the [upstream cases](testing.md#go-101-html-and-query-escaping). The [baseline](go1-baseline.md) keeps its original counts. The two newly registered package names still have missing operations.
- Verify the pushed SHA on Windows, Ubuntu and macOS. Resolve the first failing case before claiming a pass. Continue with the ASCII85 zero-block and partial-input cases. Keep the full release open.

### 2026-12-31 · Hosted regressions

[macOS on run 87](https://github.com/tsmvision/gown/actions/runs/53035343819/job/164221498435) reproduced the same extra allocation as Ubuntu. The [entry-depth fix](https://github.com/tsmvision/gown/commit/3e6106b) and HTML and URL cases reached the shared suite on [7abf343](https://github.com/tsmvision/gown/commit/7abf343a29cc6c29b5e861529090afe5ac8a6e98). [Ubuntu on run 88](https://github.com/tsmvision/gown/actions/runs/53036351223/job/164224849547) passed the native step but rejected a temporary slice under Rust 1.68 with E0716 in `sema/packages.rs`. Use a constant byte type for the private conversion signatures. Keep the minimum compiler and allocation checks in place. Recheck both issues and all platform jobs on the fixed revision.

### 2026-12-31 · ASCII85 buffers

- [a566eb2](https://github.com/tsmvision/gown/commit/a566eb2448a55758f83e71eba7ac0a5e016dc122) passed the common native step on all three systems in [run 89](https://github.com/tsmvision/gown/actions/runs/53036705890). [Windows](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164226013117) passed. At the start of the ASCII85 checkpoint, the full Ubuntu and macOS jobs were still in progress. Confirm the closure allocation test, installations and archive qualification.
- Adapted [three buffer operations](go-reuse.md#ascii85-in-go101) and the [native examples](testing.md#go-101-ascii85). Advance past every zero block. Require one byte of output per preceding block plus four additional bytes per proven nonzero block and five bytes for the final scratch space. Preserve dynamic checks when compression depends on unknown bytes.
- Check the next push on each host. Keep the stream wrappers and typed errors open. Compare the Go Base64 decoder's two final padding branches and their offsets before adapting the next change.

### 2026-12-31 · Base64 and typed input errors

- The 16:00 New York report recorded `go1.0.1` as release 1 of 296 at 20%, with 0 complete in this series and the original 26 complete. ASCII85 checks were due around 16:10–16:25. The provisional May–December 2027 estimate for this release was unchanged. Keep the [next report](roadmap.md#hourly-report) on the hour.
- [a566eb2](https://github.com/tsmvision/gown/commit/a566eb2448a55758f83e71eba7ac0a5e016dc122) passed [run 89](https://github.com/tsmvision/gown/actions/runs/53036705890), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164230089909). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164226013117) and [installation](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164229939481) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164226012841) and [installation](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164229939386) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164226013115) and [installation](https://github.com/tsmvision/gown/actions/runs/53036705890/job/164229939413) passed. This covers the Rust 1.68 build, escaping fixtures and the unchanged worker allocation check.
- [2810e4d](https://github.com/tsmvision/gown/commit/2810e4dcdcd2071a7bcad9657b1d2976705d01f9) started [run 90](https://github.com/tsmvision/gown/actions/runs/53037449876) with the first ASCII85 implementation. Windows and Ubuntu passed and macOS reached full verification before the next checkpoint.
- Added [Base64 buffer and string operations](go-reuse.md#base64-in-go101), typed offsets in both decoders and [static write checks](testing.md#go-101-base64). The compiler preserves the two alphabets, verifies the output bound for valid groups and checks every destination loan. Review this revision across native, runtime, memory, installation and archive tests before marking it verified.
- Reproduce the [package tag case](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/tag_test.go) with a local fixture. Keep package checkout choices separate from exact Gown release IDs. Remaining language, API, runtime and command gaps keep the release open.

### 2026-12-31 · Return forwarding

- [2810e4d](https://github.com/tsmvision/gown/commit/2810e4dcdcd2071a7bcad9657b1d2976705d01f9) passed [run 90](https://github.com/tsmvision/gown/actions/runs/53037449876), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164233288653). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164228506369) and [installation](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164233139023) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164228506009) and [installation](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164233138956) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164228506286) and [installation](https://github.com/tsmvision/gown/actions/runs/53037449876/job/164233139004) passed. The 16:00 estimate for this ASCII85 revision was met by 16:11 New York time.
- [b5f9a32](https://github.com/tsmvision/gown/commit/b5f9a3289ad09a692b09afcfff9e6ba4c454578f) failed on all three hosts in [run 91](https://github.com/tsmvision/gown/actions/runs/53038683266). The first [Ubuntu failure](https://github.com/tsmvision/gown/actions/runs/53038683266/job/164232508340) was `E103` at `base64.gown:106`. The checker counted one expression in `return decode(dst, src, 43, 47)` even though the single call supplies both results.
- Adapted the [Go 1 result-list rule](go-reuse.md#forwarding-multiple-results-in-go101) and kept the original Base64 wrappers. Verify [forwarded owners](testing.md#go-101-return-forwarding), byte offsets and all platform and distribution checks on the next SHA. Continue with the offline package selection case.

### 2026-12-31 · Offline package selection

- [24f8fd6](https://github.com/tsmvision/gown/commit/24f8fd63d728f8861f346dd095d8ee15e0ffff1f) reached all three common native checks on [run 92](https://github.com/tsmvision/gown/actions/runs/53039140391). Windows passed, with additional Ubuntu, macOS, installation and archive checks outstanding at this checkpoint. The [macOS](https://github.com/tsmvision/gown/actions/runs/53038683266/job/164232507869) and [Windows](https://github.com/tsmvision/gown/actions/runs/53038683266/job/164232508116) logs for run 91 confirm the same original E103 location as Ubuntu.
- Added [offline repository selection](go-reuse.md#repository-snapshots-in-go101) to the unpinned package lookup path. It checks the actual spelling of the checkout and preserves explicit sources and versions. The [module tests](testing.md#go-101-repository-selection) cover selection, missing tags and invalid import paths without network or Git changes.
- Verify this push on all three systems. Compare the two path cleaning contracts with the Go 1.0.1 comments, including Windows volumes and roots. The earlier implementation covers slash paths only.

### 2026-12-31 · Host paths

- [Run 92](https://github.com/tsmvision/gown/actions/runs/53039140391) passed Windows and Ubuntu. [55c9fab](https://github.com/tsmvision/gown/commit/55c9fabb64960456a90bab7c5e19f1e95e906ed4) passed the common native step on all three hosts in [run 93](https://github.com/tsmvision/gown/actions/runs/53039635317). At this checkpoint the macOS regression, installation and archive results were still outstanding.
- [Ported the Go host path rules](go-reuse.md#host-paths-in-go101) while keeping the existing slash cleaner. The [host fixture](testing.md#go-101-host-paths) checks separator bytes, roots, UNC boundaries and relative paths. Test both success and a live extension loan before marking this unit verified.
- Review the first failing job on each pushed SHA. Continue with the 65-byte signed binary example in the tagged formatter. Keep open the remaining parts of the filepath package, including filesystem operations and variadic joins.

### 2026-12-31 · Typed variadic arguments

- [24f8fd6](https://github.com/tsmvision/gown/commit/24f8fd63d728f8861f346dd095d8ee15e0ffff1f) passed [run 92](https://github.com/tsmvision/gown/actions/runs/53039140391), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164239150452). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164234004524) and [installation](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164239000712) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164234003956) and [installation](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164239000736) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164234004338) and [installation](https://github.com/tsmvision/gown/actions/runs/53039140391/job/164239000697) passed. This confirms the forwarding and Base64 changes.
- [Run 93](https://github.com/tsmvision/gown/actions/runs/53039635317) passed all desktop jobs and the Windows and Ubuntu installs. macOS installation and qualification remain pending. [Run 94](https://github.com/tsmvision/gown/actions/runs/53040369845) passed Windows and Ubuntu desktop jobs. Confirm the other jobs before marking those revisions verified.
- Ported [variadic calls](go-reuse.md#variadic-calls-in-go101) for integer and byte slices. Verify the [example and diagnostics](testing.md#go-101-variadic-calls) on all three hosts. Keep broader element types and methods open. Next adapt the signed integer formatter from the pinned patch and check the 65-byte minimum in base two.

### 2026-12-31 · Variadic task captures

- [Run 95](https://github.com/tsmvision/gown/actions/runs/53041397064) failed during the compiler build on [Ubuntu](https://github.com/tsmvision/gown/actions/runs/53041397064/job/164241488405) and [Windows](https://github.com/tsmvision/gown/actions/runs/53041397064/job/164241488016). The free-variable walk omitted the new expansion expression.
- Visit the operand when [collecting captures](../compiler/gownc/src/sema/tasks.rs). The [worker regression](../compiler/gownc/tests/variadic.rs) sends the slice length over a channel and rejects reading the moved slice in the parent with `E204`. Recheck all hosts and keep the formatter as the next library task.

### 2026-12-31 · Signed integer formatting

- [55c9fab](https://github.com/tsmvision/gown/commit/55c9fabb64960456a90bab7c5e19f1e95e906ed4) passed [run 93](https://github.com/tsmvision/gown/actions/runs/53039635317), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164242438364). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164235651173) and [installation](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164240266718) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164235651095) and [installation](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164240266673) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164235650715) and [installation](https://github.com/tsmvision/gown/actions/runs/53039635317/job/164240266646) passed. This covers offline package selection.
- [7c55eae](https://github.com/tsmvision/gown/commit/7c55eaedc24f39cbb5cb258a920d0f1d2f0ad1bc) passed [run 94](https://github.com/tsmvision/gown/actions/runs/53040369845), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164242098934). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164238076426) and [installation](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164241944383) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164238076778) and [installation](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164241944446) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164238076750) and [installation](https://github.com/tsmvision/gown/actions/runs/53040369845/job/164241944380) passed. This covers the lexical path operations.
- [Run 95](https://github.com/tsmvision/gown/actions/runs/53041397064) also failed to build on macOS. The [capture fix](https://github.com/tsmvision/gown/actions/runs/53041589781) passed Windows and Ubuntu. Confirm macOS, installation and archive qualification.
- [Signed integer formatting](go-reuse.md#signed-integer-formatting-in-go101) now includes the upstream 65-byte scratch array and a borrowed format string. Check the [66 output cases](testing.md#go-101-integer-formatting), including the full signed binary output. Review the remaining formatter gaps separately. Next inspect the tagged MIME media type parser and its invalid-input contract.

### 2026-12-31 · MIME headers

- [9ba9f0f](https://github.com/tsmvision/gown/commit/9ba9f0f7f10e7e5e522efd8d4d85ba3b9ee43b3d) passed [run 96](https://github.com/tsmvision/gown/actions/runs/53041589781), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164247787834). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164242095863) and [installation](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164247623261) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164242096125) and [installation](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164247623212) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164242096363) and [installation](https://github.com/tsmvision/gown/actions/runs/53041589781/job/164247623271) passed. This covers variadic arguments and capture of the expanded slice by a worker.
- [Run 97](https://github.com/tsmvision/gown/actions/runs/53042845053) passed all three native steps. Confirm the remaining Unix regression jobs, installation and qualification for signed integer formatting.
- Ported the [MIME scanner, parser and formatter](go-reuse.md#mime-headers-in-go101). Verify all [header cases and error messages](testing.md#go-101-mime-headers), including failure after a valid parameter. Then review the upstream PEM line reader against inputs ending with spaces, tabs, CRLF or no line break.

### 2026-12-31 · Map result lists

- [Run 98](https://github.com/tsmvision/gown/actions/runs/53043408156) reached the MIME regression on [Ubuntu](https://github.com/tsmvision/gown/actions/runs/53043408156/job/164248091253). The parser reported `E002` at the first type of `(string, map[string]string, error)`. It had treated the map keyword as another result name followed by an array type.
- Recognize `map` as a type in this lookahead, alongside `chan`. The [result suite](../compiler/gownc/tests/results.rs) checks first and later map results and a grouped named declaration. Verify the MIME implementation after this fix and continue with PEM.

### 2026-12-31 · PEM blocks

- [6c77755](https://github.com/tsmvision/gown/commit/6c777556b8492ac8b4d3b516c9cc0c1469d9d229) passed [run 97](https://github.com/tsmvision/gown/actions/runs/53042845053), including [archive qualification](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164249428946). Windows [desktop](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164246225808) and [installation](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164249298816) passed. Ubuntu [desktop](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164246226106) and [installation](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164249298881) passed. macOS [desktop](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164246226101) and [installation](https://github.com/tsmvision/gown/actions/runs/53042845053/job/164249298750) passed. This verifies signed integer formatting.
- [Run 99](https://github.com/tsmvision/gown/actions/runs/53043634277) passed the Windows and Ubuntu native steps after the map result correction. Check the other steps on the same revision.
- Adapted [PEM line handling and block I/O](go-reuse.md#pem-blocks-in-go101). Keep the owned block fields and the input offset explicit. Verify the [native cases and rejections](testing.md#go-101-pem-blocks) before recording success. Compare the tagged ASN.1 length parser and its overflow and leading-zero tests next.

### 2026-12-31 · ASN.1 integer lengths

- [Run 99](https://github.com/tsmvision/gown/actions/runs/53043634277) passed both Windows and Ubuntu desktops. Check macOS and all installs. [Run 100](https://github.com/tsmvision/gown/actions/runs/53044037475) passed the Ubuntu native step on the PEM change. Confirm the other hosted results.
- The [ASN.1 port](go-reuse.md#asn1-lengths-in-go101) includes tag and length validation and the signed integer codec. Check all 15 upstream cases in the package test and the [host fixture](testing.md#go-101-integer-lengths). Track the latest result and examine the Exec argument conversion fix in database/sql.

### 2026-12-31 · Standalone PEM example

- [Run 100 on Ubuntu](https://github.com/tsmvision/gown/actions/runs/53044037475/job/164250182504) passed the native programs and then failed the manual compilation step. The PEM excerpt lacked its package, import and input, resulting in `E002`. It was also present in the ASN.1 checkpoint.
- Use the same complete program in both English manuals. [Project checks](../scripts/check-project.py) now flag incomplete program headers in the three documents compiled by [the smoke suite](../tests/smoke.py). Continue compiling every example on the runners. Recheck PEM and ASN.1 on the corrected commit before treating either as verified.

## Standing instructions

- Work from the Gown root. Keep source checkouts, caches and temporary results inside the project. Use Git commands for Git metadata. Leave project agent configuration and global settings unchanged. Preserve unrelated files and staging.
- Use English for project documents, the [Markdown manual](gown-one-page.md) and the [single-page HTML manual](gown-one-page.html). Update both manuals when syntax changes. Report progress to the owner in Korean.
- Follow the [exact Go format and sequence](go-language-plan.md#version-policy). The official identifier, including `go`, the dots and all digits, is the Gown release ID and annotated Git tag. Work on `release/<Go release ID>`. Include every completed patch. Never invent a release, move a published tag or substitute a later feature.
- Read the matching release notes, then compare both pinned Go trees, tests and API records. [Reuse upstream implementations](go-reuse.md) and earlier ports. Create, modify or remove only the required behavior. Explain independent code and retain provenance and notices.
- Preserve Go-style declarations, calls, packages, error handling, tasks and channels. Gown retains Rust-style ownership, borrowing, deterministic cleanup and C/C++-style native access. Go source compatibility is outside scope. Never rely on hidden clones or garbage collection. Report proven safety violations during compilation and emit no IR or executable.
- Use [GitHub Actions](testing.md#desktop-acceptance) for Windows, Linux (Ubuntu) and macOS. Reuse results only for the matching revision and required jobs. Keep routine local macOS, OrbStack and physical-board work outside this queue.
- During active work, proceed across tasks and releases without waiting for another instruction between them. Commit and push reviewed checkpoints to [tsmvision/gown](https://github.com/tsmvision/gown). Follow the user's pause and scope limits. The owner lifted the former 1.0.0 limit when starting this series.

## Resume in order

1. Check the last delivered hourly report and the next local deadline. Follow the [hourly reporting rules](roadmap.md#hourly-report) at minute zero in New York even during editing, builds and CI. Show the exact release ID, ordinal / total, a ten-cell percentage bar, current work and separate expected completion windows for the task and the full release. Give confidence and the basis for each forecast. Report overall completion and Windows, Ubuntu and macOS evidence separately. A progress preview leaves the next deadline unchanged.
2. Check the branch, worktree, index, remote heads and relevant annotated tag targets. Retrieve the latest documentation checkpoint with `git log -1 -- docs/go-release-progress.md`. Distinguish the integrated documentation revision from the last shipped release.
3. Review any unfinished edits and pending checks before selecting a new task. If a release was interrupted, resume its existing branch at the first unfinished action. If integration already succeeded, check the tag and cleanup before repeating a step. Preserve any branch that has advanced.
4. During the implementation series, follow the [first unfinished official entry](go-release-index.md). Compare its base and target with the official history, inspect the full source difference and use the linked annual plan. Continue independent work on this version while waiting for a runner. Resolve failed checks before advancing.
5. On `stop` or `pause`, stop new work and save the current branch, base, tip, latest verified revision, unfinished changes, pending job links and next action. Preserve local work if a commit is inappropriate. Record the last delivered hourly update, next deadline, both completion estimates, pending edits and the exact test to run next. On `resume`, reconcile the saved record with Git and CI and immediately continue the first open action.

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
