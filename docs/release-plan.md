# Gown release plan from 0.1.0 to 1.0.0

**Gown 1.0.0 lets a developer install Gown on Windows, Linux or macOS, build and test a multi-package application, and run concurrent programs with documented ownership rules.** See [compatibility after 1.0.0](#compatibility-after-100) for the impact of following historical Go versions.

**After this plan.** The [1.0.0 release](#final-distribution) completes the original 26 milestones. Once the owner starts the [Go release workflow](go-language-plan.md#release-workflow), follow each [official Go release](go-release-index.md) with the same number and functionality. Complete its three-host GitHub Actions checks, integration, tag and branch cleanup before immediately moving to the next entry.

### Language direction

Start with Go code for the relevant feature. Adapt it to Gown's Rust-style ownership and borrowing and [C/C++-style low-level control](go-reuse.md#systems-programming). The acceptance criteria below apply to Gown programs. Go source compatibility is outside the goal.

## Starting point

**0.1.0** is the baseline for the [workspace](../Cargo.toml). The [seven-phase desktop goal](roadmap.md#current-release) is complete. At [4255ce9](https://github.com/tsmvision/gown/actions/runs/52839886924), Windows, Ubuntu and macOS passed the same 387 Rust tests, eight native examples and six rejected programs. Ubuntu and macOS also passed the full regression suite, 75 AddressSanitizer cases and 512 compiler mutations each. The [25 original API cases](roadmap.md#api-case-priorities) remain a separate regression suite.

At the 0.1.0 baseline the compiler checked detached calls. Borrowed locals failed with `E207` and independent calls failed with `E303`. HTTP and SQL run against offline fixtures. Local packages use source mappings. The [language specification](language.md) defines what works today.

## Verified milestones

The [v0.1.0 tag](https://github.com/tsmvision/gown/tree/v0.1.0) points to the desktop baseline at `4255ce9`. The [v0.2.0 tag](https://github.com/tsmvision/gown/tree/v0.2.0) uses the later [verified 0.2.0 revision](https://github.com/tsmvision/gown/actions/runs/52849038718) at `1f37106`, including the parser fix and initial owner transfers. The feature evidence below records when each behavior first passed. Through 1.0.0 the public version matches the Cargo workspace.

| Tag | Verified revision | Desktop checks |
|---|---|---|
| [v0.3.0](https://github.com/tsmvision/gown/tree/v0.3.0) | `9220678` | [401 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52850854539) |
| [v0.4.0](https://github.com/tsmvision/gown/tree/v0.4.0) | `1c87fc2` | [401 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52853035574) |
| [v0.5.0](https://github.com/tsmvision/gown/tree/v0.5.0) | `5261fca` | [404 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52853113488) |
| [v0.6.0](https://github.com/tsmvision/gown/tree/v0.6.0) | `37162f2` | [414 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52857247153) |
| [v0.7.0](https://github.com/tsmvision/gown/tree/v0.7.0) | `b1340c8` | [417 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52862426693) |
| [v0.8.0](https://github.com/tsmvision/gown/tree/v0.8.0) | `ce75496` | [425 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52865140210) |
| [v0.9.0](https://github.com/tsmvision/gown/tree/v0.9.0) | `47d94ed` | [428 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52871124572) |
| [v0.10.0](https://github.com/tsmvision/gown/tree/v0.10.0) | `09ebca4` | [432 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52872369732) |
| [v0.11.0](https://github.com/tsmvision/gown/tree/v0.11.0) | `9e3ba12` | [436 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52876987810) |
| [v0.12.0](https://github.com/tsmvision/gown/tree/v0.12.0) | `a9f8afd` | [439 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52878672217) |
| [v0.13.0](https://github.com/tsmvision/gown/tree/v0.13.0) | `ff2f115` | [443 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52879812888) |
| [v0.14.0](https://github.com/tsmvision/gown/tree/v0.14.0) | `b9b3a57` | [447 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52882213656) |
| [v0.15.0](https://github.com/tsmvision/gown/tree/v0.15.0) | `9711ace` | [450 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52884789579) |
| [v0.16.0](https://github.com/tsmvision/gown/tree/v0.16.0) | `b5f9734` | [453 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52886255435) |
| [v0.17.0](https://github.com/tsmvision/gown/tree/v0.17.0) | `5fe8892` | [456 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52888222601) |
| [v0.18.0](https://github.com/tsmvision/gown/tree/v0.18.0) | `044a5e6` | [459 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52889334700) |
| [v0.19.0](https://github.com/tsmvision/gown/tree/v0.19.0) | `9c494c3` | [462 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52891088343) |
| [v0.20.0](https://github.com/tsmvision/gown/tree/v0.20.0) | `7794346` | [465 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52896699218) |
| [v0.21.0](https://github.com/tsmvision/gown/tree/v0.21.0) | `c213a35` | [469 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52899160654) |
| [v0.22.0](https://github.com/tsmvision/gown/tree/v0.22.0) | `795b092` | [469 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52900797317) |
| [v0.23.0](https://github.com/tsmvision/gown/tree/v0.23.0) | `4cc9020` | [470 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52903181141) |
| [v1.0.0-alpha.1](https://github.com/tsmvision/gown/tree/v1.0.0-alpha.1) | `3951a8a` | [472 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52904498675) |
| [v1.0.0-beta.1](https://github.com/tsmvision/gown/tree/v1.0.0-beta.1) | `6692bca` | [472 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52906358549) |
| [v1.0.0-rc.1](https://github.com/tsmvision/gown/tree/v1.0.0-rc.1) | `c9329f5` | [472 compiler tests per host](https://github.com/tsmvision/gown/actions/runs/52907985718) |
| [v1.0.0](https://github.com/tsmvision/gown/tree/v1.0.0) | `ca03753` | [Desktop, installation and archive checks](https://github.com/tsmvision/gown/actions/runs/52911036923) and [publication](https://github.com/tsmvision/gown/actions/runs/52913377884) |

For 0.4.0 and 0.5.0 the first macOS jobs were canceled while queued. The retries passed at the original SHAs.

### 0.2.0 native workers

The [scalar queue](../examples/channels.gown) passed on [04bd8b5](https://github.com/tsmvision/gown/actions/runs/52845628884). At [6932b04](https://github.com/tsmvision/gown/actions/runs/52846682143) the [worker](../examples/worker.gown) printed `42` at capacities zero, one and eight. [Windows](https://github.com/tsmvision/gown/actions/runs/52846682143/job/163593687610), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52846682143/job/163593688029) and [macOS](https://github.com/tsmvision/gown/actions/runs/52846682143/job/163593688160) passed 393 compiler tests, ten native examples, nine rejected programs, eight producer trials and two dynamic close traps. Ubuntu and macOS each passed 79 sanitizer cases and 512 mutations with seed 713.

The first error in [channel-direction.gown](../tests/fail/channel-direction.gown) is `4:5 E102` at the send. In [channel-closed.gown](../tests/fail/channel-closed.gown) it is `7:5 E208` after closure through an alias. [WriterEscape](../tests/fail/writer-escape.gown) retains `9:5 E207`. The [additional checks](https://github.com/tsmvision/gown/actions/runs/52847054455) cover nil operations, startup failures and release counts. The Ubuntu probe counted six releases for six allocations in the worker example and eleven for eleven in the producer case at O0 and O2.

**Migration and cost.** Write `x < -1` with whitespace because `<-` now forms a token. A valid `go` call can execute on another thread. Use a channel to observe a result before returning from `main`. Each launch uses a native thread, blocked operations yield and queue storage scales with capacity. This milestone supports scalar messages and named workers in `std`. It has no task groups, cancellation or lightweight scheduler.

### 0.3.0 transfer tests

At [1f37106](https://github.com/tsmvision/gown/actions/runs/52849038718) the [byte transfer](../examples/channel-transfer.gown) printed `65` and then `0`. [Windows](https://github.com/tsmvision/gown/actions/runs/52849038718/job/163601729992), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52849038718/job/163601730395) and [macOS](https://github.com/tsmvision/gown/actions/runs/52849038718/job/163601730392) passed 397 compiler tests, eleven native examples and eleven rejected programs. Both Unix hosts passed 81 sanitizer cases and 512 mutations with seed 713. They verified the earlier worker probes and all owned-message counts at O0 and O2. A round trip allocated and released two queues, a task packet and one byte buffer. [Abandoned and discarded values](../tests/pass/channel-payloads.gown) used fifteen allocations and fifteen releases.

A sender reusing a buffer gets [`7:10 E204`](../tests/fail/channel-moved.gown), with a note on the send. A live view produces [`7:8 E201`](../tests/fail/channel-loan.gown). A named view sent as an owner now gets `E205` at the transfer. The [macOS log](https://github.com/tsmvision/gown/actions/runs/52848446515/job/163599771140) identified a parser stack overflow in the nested package-call test. Splitting expression parsing preserved the original limit. The original input and a variant inside twenty blocks passed on both Rust toolchains. The older 0.2.0 version-only run had a canceled macOS job. Its SHA has no three-host pass.

**Migration and cost.** Queues hold descriptors directly. After a send use the received value, reinitialize the sender or clone explicitly before transfer. Previously unsupported owner arguments can now launch tasks. References, channel handles, file handles and records containing files remain unsupported payloads. A custom cleanup method runs once for an abandoned initialized record.

### 0.4.0 selection tests

At [d291a7a](https://github.com/tsmvision/gown/actions/runs/52850367605) [Windows](https://github.com/tsmvision/gown/actions/runs/52850367605/job/163606198638), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52850367605/job/163606198946) and [macOS](https://github.com/tsmvision/gown/actions/runs/52850367605/job/163606199243) passed 400 Rust tests, 12 run/build pairs, 13 rejected programs and eight selection trials. Each Unix host passed 84 sanitizer cases and 512 mutations with seed 713. At O0 and O2 the [worker probe](../tests/pass/select-workers.gown) released six of six allocations and the [owner probe](../tests/pass/select-owners.gown) released seven of seven. The [follow-up case](../tests/fail/select-closed.gown) rejects a guaranteed closed send with `E208` at 10:11 and identifies the close on line 6.

**Migration and cost.** A named owner used in a send clause moves only if its case wins. A call in a send expression runs before choosing a case. Each selecting function reserves space for its largest selection. All channel operations in such a module share one lock. Waiters yield and retry. Ready case order is unspecified.

### 0.5.0 cancellation tests

The [0.5.0 revision f373f32](https://github.com/tsmvision/gown/actions/runs/52853908849) includes deferred calls. [Windows](https://github.com/tsmvision/gown/actions/runs/52853908849/job/163618164481), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52853908849/job/163618165063) and [macOS](https://github.com/tsmvision/gown/actions/runs/52853908849/job/163618164895) passed 407 Rust tests, 14 run/build pairs, 18 rejected programs and four timer trials. Each Unix host passed 87 sanitizer cases and 512 mutations with seed 713. The canceled producer released 5/5 allocations, deadline cases 6/6 and the [controlled clock](../tests/clock.gown) 10/10 at O0 and O2. [Reusing a moved argument](../tests/fail/cancel-move.gown) fails with `E204` on line 12. [Closing a signal](../tests/fail/cancel-close.gown) fails with `E102` on line 8.

**Migration and cost.** Root contexts require no allocation. Derived contexts and one-shot timers use one allocation each. Shared handles retain the state. A canceled worker still owns its inputs. The current duration alias measures nanoseconds. Windows uses millisecond clock ticks. Waiting uses native thread yields.

### 0.6.0 completion tests

At `37162f2`, [Windows](https://github.com/tsmvision/gown/actions/runs/52857247153/job/163629540567), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52857247153/job/163629540874) and [macOS](https://github.com/tsmvision/gown/actions/runs/52857247153/job/163629541089) passed 414 compiler tests, 16 run/build pairs and 23 rejections across four commands. Both Unix hosts passed 91 sanitizer cases and 512 mutations. At O0 and O2 the canceled pool released 11/11 allocations and [completion after cleanup](../tests/group.gown) released 6/6. The [generic worker](../tests/pass/group-generic.gown) exercises distinct specializations of deferred calls. Capturing a [borrowed writer](../tests/fail/group-writer.gown) fails on line 11 with `E207`. Reuse of a [captured owner](../tests/fail/capture-owner.gown) fails on line 8 with `E204`.

**Migration and cost.** A worker captures scalars by value, shares channel handles and takes ownership of captured buffers. Waiting does not restore a moved owner. Outer defers store evaluated arguments. Each dynamic registration needs storage until return. Conditional borrowed arguments remain restricted. Workers still use native threads at this revision.

### 0.7.0 scheduler tests

At `b1340c8`, [Windows](https://github.com/tsmvision/gown/actions/runs/52862426693/job/163647085166), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52862426693/job/163647084811) and [macOS](https://github.com/tsmvision/gown/actions/runs/52862426693/job/163647085189) each passed 417 compiler tests, 16 native examples and 23 rejections. Each ran 10,000 Go relay tasks and a separate 10,000-task parking test on two ordinary workers. The [measurements](scheduler.md#release-measurements) compare both modes on the same runner. Both Unix hosts passed 91 sanitizer cases and 512 mutations.

**Migration and cost.** Native builds with worker launches now use a bounded pool by default. Use `--tasks native` to compare against the previous implementation. A pooled task uses a guarded 256 KiB stack. [CPU-bound loops need explicit suspension points](scheduler.md#host-boundaries). Worker capture still moves owners. Reusing them fails with `E204`. External declarations cannot take the scheduler's reserved names. Sequential builds start no workers.

### 0.8.0 integer tests

At `ce75496`, [Windows](https://github.com/tsmvision/gown/actions/runs/52865140210/job/163656336508), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52865140210/job/163656336035) and [macOS](https://github.com/tsmvision/gown/actions/runs/52865140210/job/163663713328) passed 425 compiler tests, 19 native examples, 27 rejections and five dynamic integer traps. Both Unix jobs compared [packet contents](../examples/packets.gown) and [widths](../examples/widths.gown) at O0 and O2, passed the existing 4,640-word comparison and completed 91 sanitizer cases and 512 mutations.

**Migration and cost.** Integer type names are now reserved. Use `byte` or `uint8` for standalone octets. Buffer reads retain their `int` result. Integer conversions can add a range check before a narrowing or sign change. A [known negative shift](../tests/fail/negative-shift.gown) fails with `E108`. A [short packet](../tests/fail/packet-short.gown) fails with `E104`. Byte order reads and writes use no heap. An append can grow its owned buffer.

### 0.9.0 floating-point tests

At `47d94ed`, [Windows](https://github.com/tsmvision/gown/actions/runs/52871124572/job/163676568176), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52871124572/job/163676567686) and [macOS](https://github.com/tsmvision/gown/actions/runs/52871124572/job/163676568186) passed 428 compiler tests, 23 native build and run pairs, 29 rejections and nine dynamic conversion and shift traps. Keep the [20 parsing](../tests/pass/go-decimals.gown) and [90 formatting](../tests/pass/go-formats.gown) cases from Go. The [power sweep](../tests/decimal_powers.py) checked all 2,375 positive binary powers at O0 and O2 on both Unix hosts. Each also passed 97 address sanitizer cases and 512 mutations.

**Migration and cost.** The two new numeric names are reserved. An invalid conversion can now fail at compile time or run a range guard before native conversion. A [borrowed substring](../tests/pass/float-owner.gown) takes one temporary allocation to parse. Shortest formatting uses the upstream [scaling table](../library/strconv/upstream/pow10tab.go) and one owned result buffer. Parsing and explicit precision still use the host's decimal functions.

### 0.10.0 owner collection tests

At `09ebca4`, [Windows](https://github.com/tsmvision/gown/actions/runs/52872369732/job/163687918874), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52872369732/job/163687919884) and [macOS](https://github.com/tsmvision/gown/actions/runs/52872369732/job/163687916784) passed 432 compiler tests, 29 native build and run pairs and 33 rejection cases across four commands. Ubuntu and macOS passed 103 address sanitizer cases and 512 mutations each. At O0 and O2 the [memory checks](../tests/memory.py) released 834 allocations for growth, 43 for records, ten for nested records, eight for clones and three for replacement. The failed replacement kept the old bytes until the trap.

**Migration and cost.** Initialize each array slot before reading it. A move leaves a vacant slot that must be filled before a whole-array read. Slices begin empty or with a complete literal. [Taking one element](../tests/pass/go-clone.gown) shifts the tail linearly. A deep clone allocates independent payloads. [Growth](../tests/pass/owner-growth.gown) follows Go's capacity formula without allocator size-class rounding.

### 0.11.0 dynamic map tests

At `9e3ba12`, [Windows](https://github.com/tsmvision/gown/actions/runs/52876987810/job/163696128215), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52876987810/job/163696128560) and [macOS](https://github.com/tsmvision/gown/actions/runs/52876987810/job/163696128890) passed 436 compiler tests, 35 native build and run pairs and 39 rejection cases across four commands. Ubuntu and macOS passed 109 address sanitizer cases and 512 mutations each. At O0 and O2 the [memory tests](../tests/memory.py) balanced 68 allocations in the [collision case](../tests/pass/map-growth.gown), six each for key copies and scalar keys, and eight for owning records. Expansion failure reached the expected trap.

**Migration and cost.** A string key moves on a write. To keep it, use `strings.Clone` explicitly. [Range keys](../compiler/gownc/tests/range.rs) are borrowed and cannot transfer into storage. The [grouped implementation](runtime.md#dynamic-maps) compares eight control bytes at once and confirms full equality. Lookup can visit every group. Maps using only literal count operations retain the original layout.

### 0.12.0 generic record tests

At `a9f8afd`, [Windows](https://github.com/tsmvision/gown/actions/runs/52878672217/job/163701738942), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52878672217/job/163701738365) and [macOS](https://github.com/tsmvision/gown/actions/runs/52878672217/job/163701738744) passed 439 compiler tests, 38 native build and run pairs and 46 rejection cases across four commands. Ubuntu and macOS passed 112 address sanitizer cases and 512 mutations each. At O0 and O2 the [memory tests](../tests/memory.py) balanced all 16 allocations for [two queue types](../examples/queue.gown) and all 11 each for [nested clones](../examples/generic-records.gown) and [queue rotations](../tests/pass/go-queue.gown).

**Migration and cost.** Each declared type argument gets its own checked layout and methods. The compiler checks even unused variants. Constrain the domain to the operations the method supports. An owned buffer moves through the [queue](../examples/local/demo/queue.gown) without cloning.

### 0.13.0 borrowed interface tests

At `ff2f115`, [Windows](https://github.com/tsmvision/gown/actions/runs/52879812888/job/163705491396), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52879812888/job/163705491177) and [macOS](https://github.com/tsmvision/gown/actions/runs/52879812888/job/163705491756) passed 443 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. At O0 and O2 the [memory tests](../tests/memory.py) counted one allocation for a [borrowed label](../examples/interfaces.gown) and three each for the [stream example](../examples/streams.gown) and the [copy loop](../tests/pass/go-copy-buffer.gown). Each allocation was released once.

**Migration and cost.** The existing exclusive `io.Reader` parameter remains valid. New declarations mark methods that mutate the receiver with `mut`. A conversion uses a local table with a receiver and one pointer per method. A call through this table loads the target indirectly.

### 0.14.0 local module tests

At `b9b3a57`, [Windows](https://github.com/tsmvision/gown/actions/runs/52882213656/job/163713452613), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52882213656/job/163713452279) and [macOS](https://github.com/tsmvision/gown/actions/runs/52882213656/job/163713452663) passed 447 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [module suite](../tests/modules.py) also ran two native build and run pairs from clean paths on each host. Both inputs produced identical IR. Windows rejected 21 bad projects and Unix hosts rejected 22, including a source symlink.

**Migration and cost.** An explicit file remains a single input. A directory selects all eligible package sources, with one parse per file and a shared declaration pass. A `gown.mod` next to the entry enables module lookup. Exact pins require the corresponding local sources.

### 0.15.0 formatter and runner verification

At `9711ace`, [Windows](https://github.com/tsmvision/gown/actions/runs/52884789579/job/163722101396), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52884789579/job/163722101249) and [macOS](https://github.com/tsmvision/gown/actions/runs/52884789579/job/163722101032) passed 450 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [tool tests](../tests/tooling.py) confirmed unchanged output and IR, repeat formatting, worker and collection tests, exact selection, first failure coordinates and timeout recovery.

**Migration and cost.** Package directories skip test files in normal builds. The test runner compiles and links each selected case separately to isolate test state and enforce per-case time limits.

### 0.16.0 file output verification

At `b5f9734`, [Windows](https://github.com/tsmvision/gown/actions/runs/52886255435/job/163727063451), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52886255435/job/163727063440) and [macOS](https://github.com/tsmvision/gown/actions/runs/52886255435/job/163727063057) passed 453 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [stream tests](../tests/streams.py) verified exact binary, UTF-8 and empty file copies, portable path handling, seven additional rejection cases, errors from opening, writing and closing files and three closes per trial at O0 and O2.

**Migration and cost.** Existing readers keep their signatures. Writers borrow byte slices. A copy owns 32 KiB of scratch space unless the caller supplies a buffer.

### 0.17.0 structured JSON verification

At `5fe8892`, [Windows](https://github.com/tsmvision/gown/actions/runs/52888222601/job/163733572820), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52888222601/job/163733572416) and [macOS](https://github.com/tsmvision/gown/actions/runs/52888222601/job/163733572796) passed 456 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [structured data tests](../tests/structured.py) confirmed nested conversion across packages, typed failures, deterministic maps, fixed arrays and eleven additional rejections. Unix hosts verified allocation balance and rollback on 164 truncated input prefixes at O0 and O2.

**Migration and cost.** Required fields are opt-in. Codecs are generated per requested shape. Map encoding sorts indexes into temporary key copies.

### 0.18.0 TCP streams verification

At `044a5e6`, [Windows](https://github.com/tsmvision/gown/actions/runs/52889334700/job/163737235335), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52889334700/job/163737235385) and [macOS](https://github.com/tsmvision/gown/actions/runs/52889334700/job/163737235026) passed 459 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [TCP checks](../tests/tcp.py) passed 18 loopback trials on each host. Native tasks and a single pooled worker exchanged framed bytes and 131089-byte streams, observed cancellation, deadline expiration and EOF and rejected nine ownership violations. The counted short-write test closed three distinct sockets at both O0 and O2.

**Migration and cost.** Existing stream implementations keep their signatures. TCP adds one native adapter to socket programs. Pooled tasks poll on wake and native tasks wait up to two milliseconds per readiness check.

### 0.19.0 HTTP services verification

At `9c494c3`, [Windows](https://github.com/tsmvision/gown/actions/runs/52891088343/job/163742992111), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52891088343/job/163742992051) and [macOS](https://github.com/tsmvision/gown/actions/runs/52891088343/job/163742991701) passed 462 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [service checks](../tests/service.py) passed 12 loopback trials and five additional rejection cases. A recorder and a network client returned identical status, type and body. Two partial requests drained after shutdown. The instrumented service finished 11 tasks, closed 22 sockets and returned to zero live Gown allocations at O0 and O2.

**Migration and cost.** Register all routes before transferring the router to a server. The [bounded GET subset](language.md#http-services) adds up to 16 active connection tasks. Offline recorder programs keep their socket-free linkage.

### 0.20.0 native library boundaries verification

At `7794346`, [Windows](https://github.com/tsmvision/gown/actions/runs/52896699218/job/163761478203), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52896699218/job/163761477860) and [macOS](https://github.com/tsmvision/gown/actions/runs/52896699218/job/163761478201) passed 465 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [native caller](../examples/native/caller.c) used generated declarations and checked offsets 0, 8 and 16, two synchronous callbacks and one allocation paired with one release at O0 and O2. The same header parsed as C++17. Four invalid programs produced matching diagnostics including header generation.

**Migration and cost.** Regenerate headers when the graph changes. The generated prototypes add no runtime layer. C and C++ keyword conflicts in exported and imported symbol names now fail early.

### 0.21.0 diagnostics and documentation verification

At `c213a35`, [Windows](https://github.com/tsmvision/gown/actions/runs/52899160654/job/163769453624), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52899160654/job/163769453839) and [macOS](https://github.com/tsmvision/gown/actions/runs/52899160654/job/163769453300) passed 469 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [developer checks](../tests/desktop.py) confirmed six matching machine-readable reports on UTF-8 and CRLF input, public API filtering and a native call mapped back to the third line of caller.gown on every host.

**Migration and cost.** Text diagnostics remain the default. Debug line tables include entry-package paths and use O0. The normal release path stays at O2.

### 0.22.0 robustness and performance verification

At `795b092`, [Windows](https://github.com/tsmvision/gown/actions/runs/52900797317/job/163774822569), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52900797317/job/163774822980) and [macOS](https://github.com/tsmvision/gown/actions/runs/52900797317/job/163774822899) passed 469 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [combined workload](testing.md#release-workload) verified all 4096 rendezvous, a 200000-element conversion, 64 HTTP requests, 64 cancellations and three allocation failure stages. All worker tasks exited and all successful trials balanced allocations and releases.

**Migration and cost.** No program change is needed. Each host compared the tagged 0.21.0 baseline and candidate built by its own toolchain. Medians exclude one warmup. Values include the instrumentation. They describe this input only.

| Host | Build | CPU (µs) | Peak bytes | Allocations | Executable bytes |
|---|---|---:|---:|---:|---:|
| windows | baseline | 140625 | 9543680 | 1170 | 206848 |
| windows | candidate | 140625 | 9515008 | 1170 | 206848 |
| ubuntu | baseline | 55634 | 28004352 | 1170 | 71752 |
| ubuntu | candidate | 54268 | 28004352 | 1170 | 71752 |
| macos | baseline | 95784 | 6438912 | 1174 | 89640 |
| macos | candidate | 95779 | 6438912 | 1174 | 89640 |

### 0.23.0 installable toolchain verification

At `4cc9020`, [Windows](https://github.com/tsmvision/gown/actions/runs/52903181141/job/163782623740), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52903181141/job/163782623589) and [macOS](https://github.com/tsmvision/gown/actions/runs/52903181141/job/163782623871) passed 470 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. Three independent runners verified the exact toolchain archives, version stamps, formatting, native tests, builds and rollback with no source checkout. The compiler and its programs require no Python. The [initial installation check](https://github.com/tsmvision/gown/actions/runs/52902014054) caught a missing array example. Packaging now checks every local manual link before archiving the staged tree.

**Migration and cost.** Keep each archive in a separate directory. A version mismatch stops the compiler before it changes output.

| Fresh installation | Archive | SHA-256 |
|---|---|---|
| [Windows](https://github.com/tsmvision/gown/actions/runs/52903181141/job/163786311302) | gown-0.23.0-windows-amd64.tar.gz | `d2925e30e8764bf50451678d178062159cfa2361adf08bf4a848a415ecde522d` |
| [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52903181141/job/163786311337) | gown-0.23.0-linux-amd64.tar.gz | `8cb2053d17c998000ecfdae669154cc3ec59da98c18c847fa2bd32c8470963ec` |
| [macOS](https://github.com/tsmvision/gown/actions/runs/52903181141/job/163786311335) | gown-0.23.0-darwin-arm64.tar.gz | `fe9b005e2302c5276ed784bc479452cdc57c222725bd1c3b4433cc3b1aac01ea` |

### 1.0.0-alpha.1 feature freeze verification

At `3951a8a`, [Windows](https://github.com/tsmvision/gown/actions/runs/52904498675/job/163786939086), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52904498675/job/163786939145) and [macOS](https://github.com/tsmvision/gown/actions/runs/52904498675/job/163786938828) passed 472 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. The [compatibility matrix](compatibility.md) covers 69 grammar productions and 22 diagnostic identifiers. Each of 45 working examples produced IR and its rejection agreed across checking and emission. No source changes are required.

| Fresh installation | Archive | SHA-256 |
|---|---|---|
| [Windows](https://github.com/tsmvision/gown/actions/runs/52904498675/job/163792370200) | gown-1.0.0-alpha.1-windows-amd64.tar.gz | `ddf1d00c0cb40be2be2670bc4acdb119c1c6bc5083bcfc480577be1042ea9d30` |
| [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52904498675/job/163792370332) | gown-1.0.0-alpha.1-linux-amd64.tar.gz | `e0496f408998a140b44490183a6cef091a5c652dc49694e8809f78de92c73181` |
| [macOS](https://github.com/tsmvision/gown/actions/runs/52904498675/job/163792370351) | gown-1.0.0-alpha.1-darwin-arm64.tar.gz | `80a9e5656a572f30897e4b50f3dd6d10f10a0d35fd6d6b868f01043b90fabb17` |

### 1.0.0-beta.1 public interface freeze verification

At `6692bca`, [Windows](https://github.com/tsmvision/gown/actions/runs/52906358549/job/163793011811), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52906358549/job/163793011947) and [macOS](https://github.com/tsmvision/gown/actions/runs/52906358549/job/163793011397) passed 472 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. Five [earlier consumers](migration.md#earlier-consumers) matched the published source digests. On each fresh host the installed compiler built the generic library, worker pool, converter, HTTP service and C bridge without any source edits.

| Fresh installation | Archive | SHA-256 |
|---|---|---|
| [Windows](https://github.com/tsmvision/gown/actions/runs/52906358549/job/163797179521) | gown-1.0.0-beta.1-windows-amd64.tar.gz | `ef028edb8e5f7f6181b2a25c1a35d272fcb7bdb69b7fc3afe129561290eab205` |
| [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52906358549/job/163797179483) | gown-1.0.0-beta.1-linux-amd64.tar.gz | `da92cf233da3e8337048a1087c6d6c19eaff5c872d32b940b6e3a57f1e1e3240` |
| [macOS](https://github.com/tsmvision/gown/actions/runs/52906358549/job/163797179522) | gown-1.0.0-beta.1-darwin-arm64.tar.gz | `ab623c42b121197453e80552c9f88c6f9eaa79c7acae39a5073fa05a945fa366` |

### 1.0.0-rc.1 candidate qualification verification

At `c9329f5`, [Windows](https://github.com/tsmvision/gown/actions/runs/52907985718/job/163798318016), [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52907985718/job/163798317745) and [macOS](https://github.com/tsmvision/gown/actions/runs/52907985718/job/163798318010) passed 472 compiler tests, 41 native build and run pairs and 54 rejection cases across four commands. Ubuntu and macOS passed 115 address sanitizer cases and 512 mutations each. All three clean hosts rejected a truncated upgrade before extraction. Five historical consumers passed with zero edits. The distribution job matched three checksums to the same tested revision and retained the original archives.

| Fresh installation | Archive | SHA-256 |
|---|---|---|
| [Windows](https://github.com/tsmvision/gown/actions/runs/52907985718/job/163802900527) | gown-1.0.0-rc.1-windows-amd64.tar.gz | `35168aee13c63bf724e2a26a82fc649b581c954a927391b3b518e300d1129569` |
| [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52907985718/job/163802900530) | gown-1.0.0-rc.1-linux-amd64.tar.gz | `9904784f80245e2bbe48861a807a843b8e8ff4c5c5a03b485dce8c32544e15bc` |
| [macOS](https://github.com/tsmvision/gown/actions/runs/52907985718/job/163802900554) | gown-1.0.0-rc.1-darwin-arm64.tar.gz | `5eb6f4f7e6772488cd806594a3bc5c3c431cf0dbbecf121855450d4d2a56233b` |

## Release sequence

The active plan allocates **22 development releases, three prereleases and one stable release** after 0.1.0. The first group delivers useful concurrency before optimizing scheduling. The second establishes the type and ownership rules needed by reusable libraries. Projects and test tools follow before live networking. The last group tests what developers will actually install.

| Targets | Developer outcome | Evidence to carry forward | Lead [roles](../AGENTS.md#choosing-a-role) |
|---|---|---|---|
| [0.2.0–0.7.0](#concurrency) | Run a cancellable worker pool | A transfer and shutdown test that runs on both schedulers | Frontend, memory, runtime |
| [0.8.0–0.13.0](#types-and-collections) | Process binary and numeric data in reusable collections | One package with owned elements, generic methods and borrowed interfaces | Types, memory, LLVM |
| [0.14.0–0.17.0](#projects-and-data) | Build and test an offline file conversion tool | A multi-file project with deterministic dependencies and error handling | Architecture, frontend, runtime |
| [0.18.0–0.20.0](#networking-and-native-integration) | Serve requests and call a native library | A loopback service and a separate two-way C example | Platforms, runtime, LLVM |
| [0.21.0–0.23.0](#developer-and-release-tools) | Diagnose failures, measure resource use and install a release | Native archives tested on clean hosts | Architecture, QA, platforms |
| [1.0.0-alpha.1–1.0.0](#stabilization) | Upgrade an application under a stated compatibility policy | Frozen contracts, migration results, candidate checks and published support boundaries | Architecture, QA, all affected roles |

Each version has one main result. Work in small verified changes within that version. Architecture coordinates shared contracts. QA derives expected results from those contracts. Where a release changes ownership, memory review precedes LLVM optimization. The sequence sets dependencies and scope, with dates left open. Patch releases address regressions in an existing version.

## Concurrency

### 0.2.0 Scalar channels

Introduce `go f(args)` for named functions, `chan T`, `chan<- T`, `<-chan T`, `make`, sends, receives, `v, ok := <-ch`, `close`, `len`, `cap` and `for v := range ch`. Start with `int`, `uint32` and `bool`. Build a portable implementation with native threads behind an optional runtime in the `std` profile. Keep the task interface independent of the thread implementation.

1. Parse `<-` and preserve its location. Check direction, element type, capacity and profile before generating IR. Keep [existing task diagnostics](../compiler/gownc/tests/tasks.rs) for escaping borrows and unavailable runtime support.
2. Implement a capacity-one `chan int` with send, close and two receives. Expect `42, true` followed by `0, false`. Reject a send through a receive-only parameter at the arrow. This is the first implementation unit.
3. Add unbuffered rendezvous, worker launch and channel iteration. Run the [worker example](concurrency.md#first-program) with capacities zero, one and eight. Check ordered delivery from one sender and termination after draining.

Reject negative constant capacities, incompatible sends, closing a receive-only channel and a provable second close. Test a close discovered only at runtime in a separate process. A synchronous replacement for `go` would block the unbuffered example and must fail the test.

### 0.3.0 Owned messages

Extend sends and task arguments to owned strings, `[]byte`, `[]int` and records whose fields can all transfer safely. Track the owner through a pending send, a queue slot, a receiver and an unused result. Keep ordinary channel handles shareable. Apply the [transfer rules](concurrency.md#ownership-transfer) recursively.

Send a buffer to a worker, modify one byte there and receive the buffer back. Verify one backing allocation and one release, including when a queued message is abandoned. Reject sender reuse at the next use with a note on the move. Reject a live borrowed view at transfer and a local reference that escapes through a field. Keep [MoveReuse](../tests/contracts/go-api.json) and [WriterEscape](../tests/fail/writer-escape.gown) as regression cases.

### 0.4.0 Select

Add send and receive clauses, two-result receives, `default`, `break` and nil-channel behavior in `select`. Lower the [selection rules](concurrency.md#selection) into distinct control-flow paths. Commit one communication and remove every losing registration before releasing temporary storage.

Force each branch of a two-input merge. Cover a full output queue, a closed input, a disabled input and two simultaneously ready cases. Verify one delivery per selection and one evaluation of each send expression. Reject duplicate defaults, invalid directions and use of a possibly moved buffer after the branches rejoin.

### 0.5.0 Cancellation and deadlines

Build on selection and the inert [context value](language.md#single-row-sql-queries). Implement `time.Duration`, `time.Time`, `time.After`, `context.WithCancel`, `context.WithTimeout`, `Done` and `Err`. Include empty-struct signals and callable cancellation handles. Let a blocked producer select between sending and cancellation.

Use a controllable clock. Cancel before registration, during a wait and after delivery. Verify repeated cancellation is safe, descendants observe cancellation and unused timers release their registrations. A cancellation request alone must never permit reuse of a worker's resources.

### 0.6.0 Task completion and cleanup

Add `go func() { ... }()`, `sync.WaitGroup.Go`, `Wait` and general `defer` for checked calls, including `defer cancel()`. Start captures with copied scalars, shared handles and moved owners. Evaluate deferred arguments at registration and execute calls in reverse order on normal and early exits. Preserve the existing [cleanup reservations](memory-model.md#cleanup-paths).

Run a worker pool, cancel it and verify that `Wait` returns after all worker cleanup. Reject a captured request writer even when the caller immediately waits. Reject reuse of an owner moved into a closure or reserved for deferred cleanup. Exercise both a direct call reporting a close error and a deferred call that discards its result.

### 0.7.0 Lightweight tasks

Replace one native thread per task with an M:N scheduler, where many tasks share a bounded set of worker threads. Park tasks waiting on channels and timers. Keep blocking calls from exhausting the workers. Define [safe suspension points, stack lifetimes, thread-local state and platform transitions](scheduler.md) before changing the backend.

Replay the 0.2–0.6 cases with one and several workers. As a proposed stress test, park 10,000 tasks on two workers and wake them in batches. Record thread counts, peak memory, wake latency and throughput against the native-thread implementation at a common load. Fail on lost wakeups, duplicate completions or a parked task occupying a worker. Sequential programs must still start without a scheduler.

## Types and collections

### 0.8.0 Integer widths and binary data

Add standalone `byte` and `uint8`, signed 8-, 16- and 32-bit integers, `uint16`, `uint64`, bitwise operators and shifts. Specify literal ranges, widening, checked narrowing and interaction with existing [byte indexing](language.md#strings-and-host-files). Keep current `int` and `uint32` programs working.

Read and write packets at unaligned offsets in both byte orders. Compare exact bytes and boundary values at O0 and O2. Reject an out-of-range constant and a negative constant shift. Guard invalid dynamic conversions and test shift counts at and beyond the type width.

### 0.9.0 Floating-point numbers

Add `float32` and `float64`, decimal and exponent literals, conversions, comparisons and decimal parsing and formatting. Define rounding, signed zero, infinities and NaN behavior before permitting optimizations. Keep integer-only operations restricted to integers.

Round-trip a table of finite values through text. Compare edge cases at both optimization levels. Reject bitwise operations on floats and invalid constant conversions. Exercise runtime checks for out-of-range float-to-integer conversion.

### 0.10.0 Collections of owners

Generalize arrays, slices and nested records beyond the current fixed layouts. Support records containing strings and buffers. Define initialization, whole-element moves, borrowed iteration, replacement and cleanup during growth. Require an explicit operation for a deep copy.

Append records through several reallocations, replace an element and exit early. Count exactly one release per initialized owner. Reject growth during a live element borrow, reading an uninitialized element and implicit copying of a move-only field. Inject allocation failure before committing a replacement.

### 0.11.0 Dynamic maps

Extend [literal-key maps](runtime.md#literal-key-maps) to [runtime strings](runtime.md#dynamic-maps), scalar keys and owned values from 0.10. Lookup borrows a string key. Insertion takes an owned key or an explicit copy. Define iteration, replacement, deletion and `maps.Take` for moving out a value.

Count names read from a file, then group byte buffers by name. Check membership and values independently of iteration order. Exercise collisions, growth and replacement. Reject mutation while an entry is borrowed and reuse of a key moved into the map.

### 0.12.0 Generic types and methods

Extend scalar generic functions to parameterized records and methods on those records. Use constraints to distinguish copying, comparison and ownership transfer. Carry method permissions, field layouts and cleanup through [imported type metadata](architecture.md#packages-and-profiles).

Build a `Queue[T]` package and use it with both integers and owned buffers. Reuse a specialization imported twice. Reject incompatible type arguments, comparing an unconstrained element and retaining a borrowed element across queue growth.

### 0.13.0 User-defined interfaces

Generalize the [reader contract](runtime.md#resources-and-errors) into small user-defined interfaces with implicit method matching. Start with borrowed receivers. Check shared and exclusive permissions, result lifetimes and method signatures across packages. Use `io.Reader` and `io.Writer` as the first public examples.

Pass two independent stream implementations through one consumer, including a short read with an error. Verify dispatch introduces no hidden clone. Reject a missing method, a mutable call through a read-only interface and an interface escaping its receiver.

## Projects and data

### 0.14.0 Packages and local modules

Add multi-file packages and a local `gown.mod` manifest with exact dependency versions. Preserve [explicit package mappings](../CONTRIBUTING.md#local-source-packages), define precedence and retain offline resolution. Specify which declarations are exported and how package-level initialization is ordered.

Build the same graph from two clean checkouts in different paths. Compare selected inputs and observable output. Reject duplicate declarations, cycles, paths escaping the declared package root and conflicting versions before linking.

### 0.15.0 Formatting and tests

Add `gown fmt` and `gown test` for files and packages. Preserve comments and semicolon-sensitive line breaks. Define test discovery, a small `testing` package, selection by name, per-test diagnostics and process exit status. Run the earlier worker and collection examples as ordinary user tests.

Format a multi-file project twice. The second pass must produce no diff. Compile and run before and after formatting. A malformed file must remain unchanged. A failing assertion must report its test and location and return a nonzero status. A blocked test must time out with a useful diagnostic.

### 0.16.0 File output and streams

Extend the current read-only file API with `os.Create`, `os.WriteFile`, writer methods, `io.Copy` and portable path operations. Define partial writes, error propagation, explicit close results and automatic cleanup through the interfaces from 0.13.

Copy binary and UTF-8 fixtures through short reads and writes, including an empty file and a path containing spaces. Compare complete bytes. Inject open, write and close failures, count closes and reject use of a transferred or closed handle.

### 0.17.0 Structured data and errors

Extend [flat JSON decoding](runtime.md#error-values-and-json-decoding) to nested records, arrays and string-key maps. Add `json.Marshal`, typed error inspection with `errors.As` and formatting for contextual failures. Define how decoded fields own their storage and how to roll back partial construction.

Build a multi-package command that validates and converts a file. Round-trip supported data, distinguish a missing field from an invalid value and report the failing path. Reject an immutable decode destination. Verify truncated input leaves the previous destination intact and frees temporary owners.

## Networking and native integration

### 0.18.0 TCP streams

Add `net.Listen`, `Accept`, `net.Dial`, reads, writes, deadlines and close for TCP. A connection has one owner and may move to a worker. Define how outstanding I/O retains its buffers until completion. Integrate readiness or completion notifications with the 0.7 scheduler and the 0.13 stream interfaces on each desktop host.

Use an ephemeral loopback port and exchange length-prefixed messages. Exercise partial reads, short writes, peer disconnects, deadlines and cancellation during I/O. Require exact payloads, bounded completion and one close per socket. Reject use after connection transfer and buffer mutation while an operation still holds a borrow.

### 0.19.0 HTTP services

Connect the [offline HTTP router](runtime.md#offline-http-dispatch) to a bounded HTTP/1.1 server and client over 0.18 TCP. Start with request parsing, response writing, explicit size and time limits, request cancellation and graceful shutdown. Reuse the [Register handler](../examples/http.gown) and expose `http.Server.Serve` and `Shutdown`.

Run the same route through the recorder and a real loopback client. Compare status, content type and body. Send concurrent requests, cancel one and drain the rest during shutdown. Check malformed and oversized requests, leaked tasks and unclosed sockets. Keep `WriterEscape` a compile-time failure. Publish the tested protocol subset and limits with the results.

### 0.20.0 Native library boundaries

Define the supported [C interface](platform-abi.md#release-hosts) for all three desktop hosts. Generate headers for supported declarations. Specify integer widths, record layout, symbol names, allocator pairing and the lifetime of borrowed parameters and callbacks. Use the existing pointer-based record interface as the baseline.

Compile a C caller and a Gown caller from the same declarations. Compare field offsets, results and release counts with native C at O0 and O2. Reject Gown code that retains a borrowed callback or uses an unsupported layout before linking. Document the corresponding lifetime obligations for C callers. Keep by-value aggregate passing experimental until each host has matching evidence.

## Developer and release tools

### 0.21.0 Diagnostics and documentation

Add structured diagnostics for editors and CI, source locations for native debugging and `gown doc` for exported declarations. Preserve stable diagnostic identifiers, primary spans, related ownership locations and suggested repairs. Include parameter permissions and borrowed result origins in generated documentation.

Use a multi-file move error to compare terminal and machine-readable results, including UTF-8 and CRLF inputs. Trace a native call back to its Gown source line. Check that private declarations stay private and malformed source never yields a successful build.

### 0.22.0 Robustness and performance

Combine earlier per-feature tests into long-running workloads. Exercise the worker pool, a large file conversion and the loopback service with forced allocation failures, cancellation and shutdown. Extend [compiler fuzzing](testing.md) and record reproducible scheduling traces. Compare CPU time, memory, allocation counts and executable size on matched inputs.

Require zero unexplained crashes, hangs, double releases, leaked tasks or diagnostic disagreements in the release corpus. Reduce each failure to a regression test. Record changes against the last verified baseline with tool versions and repeated samples. The [long-term performance comparison](roadmap.md#proof-of-concept-criteria) remains a research target.

### 0.23.0 Installable toolchain

Produce a versioned archive for each supported host, including the CLI, bundled packages, runtime, notices and offline manual. Document the supported OS and CPU combinations, required Clang and linker versions and the package search rules. Record checksums and the source revision for each archive.

Install under a fresh hosted job's workspace without checking out the compiler sources. From a path with spaces, run `gown --version`, format and test a project, build a native executable and run it separately. A missing linker or incompatible package set must yield an actionable error without damaging an existing install. Exercise side-by-side install and rollback.

## Stabilization

A prerelease starts only after the preceding evidence is available. Keep implementation fixes traceable to a failing case. If a candidate fails, fix the cause, issue the next numbered candidate and repeat the affected tests plus the full hosted suite.

| Target | Work | Exit condition |
|---|---|---|
| **1.0.0-alpha.1** | Freeze the feature list. Review the grammar, ownership model, standard APIs, CLI, package format and hosts. Classify every remaining draft feature as supported, experimental or deferred. | Every supported construct has a specification, a valid example and a failure case where applicable. The compiler and both manuals agree. Unsupported examples carry a clear label. |
| **1.0.0-beta.1** | Freeze the public interfaces. Publish a migration guide covering changed syntax, ownership checks, package paths and build options since 0.1.0. Exercise independent consumer projects from earlier releases. | Build the worker pool, generic library, file converter, HTTP service and C bridge from installed tools on every host. Record each required source edit and a regression test for it. |
| **1.0.0-rc.1** | Build the proposed release archives from a single revision. Run the complete compatibility, memory, concurrency, installation, upgrade and rollback checks. Restrict subsequent candidates to fixes for release blockers. | All required jobs pass on the candidate SHA. No unresolved safety, wrong-code, data-loss, compatibility or installation blocker remains. Test the rollback procedure for a rejected candidate. |
| **1.0.0** | Finalize version metadata, repeat the release checks on the final SHA, and verify the exact archives intended for distribution. Publish the support matrix, compatibility policy, migration guide, release notes, checksums and known limitations with the release. | A clean installation on each supported host builds and runs the reference applications. Archived results identify the source, tools and artifacts. The 1.x compatibility tests become mandatory for subsequent releases. |

### Final distribution

The [Gown 1.0.0 release](https://github.com/tsmvision/gown/releases/tag/v1.0.0) carries the installation archives, SHA-256 files and [machine-readable verification report](https://github.com/tsmvision/gown/releases/download/v1.0.0/evidence.json). The report identifies the source commit, the Actions run and the toolchain for each platform. Check the [support matrix](compatibility.md), [migration guide](migration.md), [installation and rollback](install.md) and [release notes](release-notes.md) alongside that report. The release workflow requires the final tag and main to match the source in all three checked archives.

### Compatibility after 1.0.0

The 1.0 contract covers documented source behavior, ownership and cleanup rules, public package signatures, stable CLI flags, exit status, machine-readable diagnostics and the supported C boundary on each named target. Rebuilding may be necessary. Compiler internals, MIR, emitted IR, exact diagnostic wording, scheduler order and experimental APIs remain outside the contract.

The [published 1.0.0 contract](https://github.com/tsmvision/gown/blob/v1.0.0/docs/compatibility.md) promised compatible 1.x upgrades. Matching [each historical Go release](go-language-plan.md#version-policy) can conflict with that promise. For example, Gown 1.0.0 already has generic declarations, whereas Go first introduced them in 1.18. A Gown 1.1 compiler exposing them would exceed the Go 1.1 feature set.

Preserve the 1.0.0 tag, downloads and compatibility cases. For later releases use the exact Go feature set as the acceptance target. Run earlier Gown programs to identify affected users, retain compatible behavior where possible and document each incompatibility with a migration example. Identify unsafe programs separately. Do not advertise an unchanged upgrade path where the compiler rejects previously supported features.

## Release evidence

From 0.6.0, follow the [release branch procedure](../CONTRIBUTING.md#release-branches). Complete all acceptance checks on the final branch tip before merging into `main`. Recheck the result if integration changes its SHA.

Through 1.0.0, the branches used `release/<version>` and annotated tags used `v<version>`. After 1.0.0, copy the [official Go release ID](go-language-plan.md#version-policy) verbatim for the annotated tag. The first branch is `release/go1.0.1` and its tag is `go1.0.1`.

Confirm that the workspace and lockfile versions match and the commit is on `main`. Verify all required jobs on that exact revision. Check the local and remote tag first. Reuse a match and report a conflict without moving the existing tag. Push only the named tag and verify its dereferenced commit with `git ls-remote --tags origin`. A new commit requires its own checks. Once the tag is confirmed and the tested commit is on remote `main`, [remove the matching local and remote release branch](../CONTRIBUTING.md#release-branches). Preserve any later commits. Record the tag and job links so evidence remains accessible after deletion.

- Track these versions separately from the [seven completed phases](roadmap.md#seven-phases). For each change record the target version, accepted and rejected examples, first diagnostic location, tested SHA, hosted job links, resource counts and remaining limits. Keep new tests separate from the original 25 [API cases](roadmap.md#api-case-priorities).
- Require the same first source error across `check`, `emit-llvm`, `build` and `run`. Check both the cause and the relevant earlier use. Failed compilation must produce no IR or executable and preserve existing output files.
- Use [GitHub Actions](testing.md#desktop-acceptance) for Windows, Ubuntu and macOS on the same SHA. Extend the shared suite with each release's native examples. Run `make verify`, `make sanitize` and `make fuzz` on Ubuntu and macOS. Compare behavior at O0 and O2, including cleanup counts. Use bounded waits and record the schedule or seed for concurrency failures.
- Update the language specification, diagnostic guide and English Markdown and HTML manuals when features ship. Document costs, known limits and breaking changes in every 0.x release. Keep a failure open until its reproducer passes on the fixed revision.

## Scope boundaries

Keep the release focused on native desktop programs. Hardware boards, interrupts, GPU kernels, direct C++ interoperation, remote dependency downloads, live database drivers and a production TLS stack are outside the 1.0 criteria. The HTTP milestone exercises loopback. The language keeps explicit ownership, automatic cleanup and Go-style concurrency throughout, with no mandatory GC or `async`/`await` syntax.
