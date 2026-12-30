# Go release index for the proposed Gown language work

**Planning only.** Development is authorized through Gown 1.0.0. This index belongs to the [later language plan](go-language-plan.md). Its rows describe upstream releases. Gown release status is recorded in the [active plan](release-plan.md).

The [official release history](https://go.dev/doc/devel/release) supplies the dates and stable identifiers. The [Go repository](https://github.com/golang/go/tags) supplies the source revisions. The 2026-12-30 snapshot starts after [go1](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d). It contains **296 distinct subsequent releases** through **1.27.5**. The tagged but incomplete `go1.7.2` is absent from the sequence. The next patch compares with `go1.7.1`.

Read in date order. Simultaneous maintenance releases have separate rows. For each new series, the comparison starts at the previous series' initial release. For each patch, compare with the preceding confirmed release of that series. Source links use full commit IDs. The comparison links use the corresponding release tags.

The final column indicates where to begin. Initial releases link to the feature notes and [acceptance cases](go-language-plan.md#language-work-by-release). Patch entries identify candidate areas mentioned in release summaries. “Review diff” calls for checking the changes without assuming a language fix. These are starting points for review. Each row identifies source for adaptation to Gown. The numbers carry no promise that Go source compiles unchanged.

For every entry, find the relevant rule, [reuse applicable Go code and tests](go-reuse.md), document necessary differences, and check the resulting behavior against the Gown specification. Use the tagged source to compare shared behavior. When changes fall entirely outside the language scope, record that conclusion and rerun the preceding checks. Never invent a replacement feature or close a rule on the strength of a tag.

[2012](#2012) · [2013](#2013) · [2014](#2014) · [2015](#2015) · [2016](#2016) · [2017](#2017) · [2018](#2018) · [2019](#2019) · [2020](#2020) · [2021](#2021) · [2022](#2022) · [2023](#2023) · [2024](#2024) · [2025](#2025) · [2026](#2026)

## 2012

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2012-04-25 | **1.0.1** | [2fffba7fe196](https://github.com/golang/go/tree/2fffba7fe19690e038314d17a117d6b87979c89f) | [go1 → go1.0.1](https://github.com/golang/go/compare/go1..go1.0.1) | Escape analysis |
| 2012-06-13 | **1.0.2** | [cb6c6570b73a](https://github.com/golang/go/tree/cb6c6570b73a1c4d19cad94570ed277f7dae55ac) | [go1.0.1 → go1.0.2](https://github.com/golang/go/compare/go1.0.1..go1.0.2) | Map keys |
| 2012-09-21 | **1.0.3** | [30be9b431362](https://github.com/golang/go/tree/30be9b4313622c2077539e68826194cb1028c691) | [go1.0.2 → go1.0.3](https://github.com/golang/go/compare/go1.0.2..go1.0.3) | Review diff |

## 2013

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2013-05-13 | **1.1** | [205f850ceacf](https://github.com/golang/go/tree/205f850ceacfc39d1e9d76a9569416284594ce8c) | [go1 → go1.1](https://github.com/golang/go/compare/go1..go1.1) | [Release notes](https://go.dev/doc/go1.1) |
| 2013-06-13 | **1.1.1** | [d260448f6b6a](https://github.com/golang/go/tree/d260448f6b6ac10efe4ae7f6dfe944e72bc2a676) | [go1.1 → go1.1.1](https://github.com/golang/go/compare/go1.1..go1.1.1) | Compiler, Runtime |
| 2013-08-13 | **1.1.2** | [1d6d8fca241b](https://github.com/golang/go/tree/1d6d8fca241bb611af51e265c1b5a2e9ae904702) | [go1.1.1 → go1.1.2](https://github.com/golang/go/compare/go1.1.1..go1.1.2) | Compiler, Runtime |
| 2013-12-01 | **1.2** | [402d3590b54e](https://github.com/golang/go/tree/402d3590b54e4a0df9fb51ed14b2999e85ce0b76) | [go1.1 → go1.2](https://github.com/golang/go/compare/go1.1..go1.2) | [Release notes](https://go.dev/doc/go1.2) |

## 2014

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2014-03-02 | **1.2.1** | [9c9802fad57c](https://github.com/golang/go/tree/9c9802fad57c1bcb72ea98c5c55ea2652efc5772) | [go1.2 → go1.2.1](https://github.com/golang/go/compare/go1.2..go1.2.1) | Runtime |
| 2014-05-05 | **1.2.2** | [43d00b0942c1](https://github.com/golang/go/tree/43d00b0942c1c6f43993ac71e1eea48e62e22b8d) | [go1.2.1 → go1.2.2](https://github.com/golang/go/compare/go1.2.1..go1.2.2) | Review diff |
| 2014-06-18 | **1.3** | [1cdd48c8a276](https://github.com/golang/go/tree/1cdd48c8a276cef9e3e20b7350d13556b6c96a71) | [go1.2 → go1.3](https://github.com/golang/go/compare/go1.2..go1.3) | [Release notes](https://go.dev/doc/go1.3) |
| 2014-08-13 | **1.3.1** | [1657de2d6dbb](https://github.com/golang/go/tree/1657de2d6dbb020e15908668f209f3be7dcef151) | [go1.3 → go1.3.1](https://github.com/golang/go/compare/go1.3..go1.3.1) | Compiler, Runtime |
| 2014-09-25 | **1.3.2** | [f3c81ed82126](https://github.com/golang/go/tree/f3c81ed821268e2f2e2945b0816f495809bbdf21) | [go1.3.1 → go1.3.2](https://github.com/golang/go/compare/go1.3.1..go1.3.2) | Review diff |
| 2014-09-30 | **1.3.3** | [3dbc53ae6ad4](https://github.com/golang/go/tree/3dbc53ae6ad4e3b93f31d35d98b38f6dda25f4ee) | [go1.3.2 → go1.3.3](https://github.com/golang/go/compare/go1.3.2..go1.3.3) | Runtime |
| 2014-12-10 | **1.4** | [c303df658d43](https://github.com/golang/go/tree/c303df658d43b9f3e98e56e646f8e84a83495991) | [go1.3 → go1.4](https://github.com/golang/go/compare/go1.3..go1.4) | [Release notes](https://go.dev/doc/go1.4) |

## 2015

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2015-01-15 | **1.4.1** | [886b02d705ff](https://github.com/golang/go/tree/886b02d705ffb1be8b4974ac4c355d480a24e3ec) | [go1.4 → go1.4.1](https://github.com/golang/go/compare/go1.4..go1.4.1) | Runtime, Linker |
| 2015-02-17 | **1.4.2** | [883bc6ed0ea8](https://github.com/golang/go/tree/883bc6ed0ea815293fe6309d66f967ea60630e87) | [go1.4.1 → go1.4.2](https://github.com/golang/go/compare/go1.4.1..go1.4.2) | Compiler, Runtime, Linker |
| 2015-08-19 | **1.5** | [bb03defe933c](https://github.com/golang/go/tree/bb03defe933c89fee44be675d7aa0fbd893ced30) | [go1.4 → go1.5](https://github.com/golang/go/compare/go1.4..go1.5) | [Release notes](https://go.dev/doc/go1.5) |
| 2015-09-08 | **1.5.1** | [f2e4c8b5fb36](https://github.com/golang/go/tree/f2e4c8b5fb3660d793b2c545ef207153db0a34b1) | [go1.5 → go1.5.1](https://github.com/golang/go/compare/go1.5..go1.5.1) | Compiler, Runtime |
| 2015-09-22 | **1.4.3** | [50eb39bb23e8](https://github.com/golang/go/tree/50eb39bb23e8b03e823c38e844f0410d0b5325d2) | [go1.4.2 → go1.4.3](https://github.com/golang/go/compare/go1.4.2..go1.4.3) | Runtime |
| 2015-12-02 | **1.5.2** | [40cbf58f960a](https://github.com/golang/go/tree/40cbf58f960a8f5287d2c3a93b3ca6119df67e85) | [go1.5.1 → go1.5.2](https://github.com/golang/go/compare/go1.5.1..go1.5.2) | Compiler, Runtime, Linker |

## 2016

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2016-01-13 | **1.5.3** | [27d5c0ede5b4](https://github.com/golang/go/tree/27d5c0ede5b4411089f4bf52a41dd2f4eed36123) | [go1.5.2 → go1.5.3](https://github.com/golang/go/compare/go1.5.2..go1.5.3) | Review diff |
| 2016-02-17 | **1.6** | [7bc40ffb05d8](https://github.com/golang/go/tree/7bc40ffb05d8813bf9b41a331b45d37216f9e747) | [go1.5 → go1.6](https://github.com/golang/go/compare/go1.5..go1.6) | [Release notes](https://go.dev/doc/go1.6) |
| 2016-04-12 | **1.5.4** | [a1ef950a1551](https://github.com/golang/go/tree/a1ef950a15517bca223d079a6cf65948c3db9694) | [go1.5.3 → go1.5.4](https://github.com/golang/go/compare/go1.5.3..go1.5.4) | Review diff |
| 2016-04-12 | **1.6.1** | [f5cf5673590a](https://github.com/golang/go/tree/f5cf5673590a68c55b2330df9dfcdd6fac75b893) | [go1.6 → go1.6.1](https://github.com/golang/go/compare/go1.6..go1.6.1) | Review diff |
| 2016-04-20 | **1.6.2** | [57e459e02b4b](https://github.com/golang/go/tree/57e459e02b4b01567f92542f92cd9afde209e193) | [go1.6.1 → go1.6.2](https://github.com/golang/go/compare/go1.6.1..go1.6.2) | Compiler, Runtime |
| 2016-07-17 | **1.6.3** | [da6b9ec7bf17](https://github.com/golang/go/tree/da6b9ec7bf1722fa00196e1eadc10a29156b6b28) | [go1.6.2 → go1.6.3](https://github.com/golang/go/compare/go1.6.2..go1.6.3) | Review diff |
| 2016-08-15 | **1.7** | [0d8185886859](https://github.com/golang/go/tree/0d818588685976407c81c60d2fda289361cbc8ec) | [go1.6 → go1.7](https://github.com/golang/go/compare/go1.6..go1.7) | [Release notes](https://go.dev/doc/go1.7) |
| 2016-09-07 | **1.7.1** | [f75aafdf56dd](https://github.com/golang/go/tree/f75aafdf56dd90eab75cfeac8cf69358f73ba171) | [go1.7 → go1.7.1](https://github.com/golang/go/compare/go1.7..go1.7.1) | Compiler, Runtime |
| 2016-10-19 | **1.7.3** | [2f6557233c5a](https://github.com/golang/go/tree/2f6557233c5a5c311547144c34b4045640ff9f71) | [go1.7.1 → go1.7.3](https://github.com/golang/go/compare/go1.7.1..go1.7.3) | Compiler, Runtime |
| 2016-12-01 | **1.6.4** | [aa1e69f3fc21](https://github.com/golang/go/tree/aa1e69f3fc21795b6fab531a07008e0744ffe5bf) | [go1.6.3 → go1.6.4](https://github.com/golang/go/compare/go1.6.3..go1.6.4) | Review diff |
| 2016-12-01 | **1.7.4** | [6b36535cf382](https://github.com/golang/go/tree/6b36535cf382bce845dd2d272276e7ba350b0c6b) | [go1.7.3 → go1.7.4](https://github.com/golang/go/compare/go1.7.3..go1.7.4) | Review diff |

## 2017

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2017-01-26 | **1.7.5** | [753452fac6f6](https://github.com/golang/go/tree/753452fac6f6963b5a6e38a239b05362385a3842) | [go1.7.4 → go1.7.5](https://github.com/golang/go/compare/go1.7.4..go1.7.5) | Compiler, Runtime |
| 2017-02-16 | **1.8** | [cd6b6202dd15](https://github.com/golang/go/tree/cd6b6202dd1559b3ac63179b45f1833fcfbe7eca) | [go1.7 → go1.8](https://github.com/golang/go/compare/go1.7..go1.8) | [Release notes](https://go.dev/doc/go1.8) |
| 2017-04-07 | **1.8.1** | [a4c18f063b66](https://github.com/golang/go/tree/a4c18f063b6659079ca2848ca217a0587dabc001) | [go1.8 → go1.8.1](https://github.com/golang/go/compare/go1.8..go1.8.1) | Compiler, Runtime, Linker |
| 2017-05-23 | **1.7.6** | [2b7a7b710f09](https://github.com/golang/go/tree/2b7a7b710f096b1b7e6f2ab5e9e3ec003ad7cd12) | [go1.7.5 → go1.7.6](https://github.com/golang/go/compare/go1.7.5..go1.7.6) | Review diff |
| 2017-05-23 | **1.8.2** | [59870f9e1938](https://github.com/golang/go/tree/59870f9e19384c3155f603f799b61b401fa20cc9) | [go1.8.1 → go1.8.2](https://github.com/golang/go/compare/go1.8.1..go1.8.2) | Review diff |
| 2017-05-24 | **1.8.3** | [352996a38170](https://github.com/golang/go/tree/352996a381701cfa0c16e8de29cbde8f3922182f) | [go1.8.2 → go1.8.3](https://github.com/golang/go/compare/go1.8.2..go1.8.3) | Compiler, Runtime |
| 2017-08-24 | **1.9** | [c8aec4095e08](https://github.com/golang/go/tree/c8aec4095e089ff6ac50d18e97c3f46561f14f48) | [go1.8 → go1.9](https://github.com/golang/go/compare/go1.8..go1.9) | [Release notes](https://go.dev/doc/go1.9) |
| 2017-10-04 | **1.8.4** | [f5bcb9b8fe9d](https://github.com/golang/go/tree/f5bcb9b8fe9dd8949d4682b74be6ba72e5d554fb) | [go1.8.3 → go1.8.4](https://github.com/golang/go/compare/go1.8.3..go1.8.4) | Review diff |
| 2017-10-04 | **1.9.1** | [7f40c1214dd6](https://github.com/golang/go/tree/7f40c1214dd67cf171a347a5230da70bd8e10d32) | [go1.9 → go1.9.1](https://github.com/golang/go/compare/go1.9..go1.9.1) | Review diff |
| 2017-10-25 | **1.8.5** | [d4ccbd8833aa](https://github.com/golang/go/tree/d4ccbd8833aa45819e903abfc4337555f1832d3c) | [go1.8.4 → go1.8.5](https://github.com/golang/go/compare/go1.8.4..go1.8.5) | Compiler, Runtime, Linker |
| 2017-10-25 | **1.9.2** | [2ea7d3461bb4](https://github.com/golang/go/tree/2ea7d3461bb41d0ae12b56ee52d43314bcdb97f9) | [go1.9.1 → go1.9.2](https://github.com/golang/go/compare/go1.9.1..go1.9.2) | Compiler, Runtime, Linker |

## 2018

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2018-01-22 | **1.8.6** | [96c72e94687d](https://github.com/golang/go/tree/96c72e94687d1d78770a204f35993cb2cd3c91e4) | [go1.8.5 → go1.8.6](https://github.com/golang/go/compare/go1.8.5..go1.8.6) | Review diff |
| 2018-01-22 | **1.9.3** | [a563954b799c](https://github.com/golang/go/tree/a563954b799c6921fc3666b4723d38413f442145) | [go1.9.2 → go1.9.3](https://github.com/golang/go/compare/go1.9.2..go1.9.3) | Compiler, Runtime |
| 2018-02-07 | **1.8.7** | [357c91413693](https://github.com/golang/go/tree/357c9141369361101345f3048a6b2b3e149299d5) | [go1.8.6 → go1.8.7](https://github.com/golang/go/compare/go1.8.6..go1.8.7) | Review diff |
| 2018-02-07 | **1.9.4** | [6732fcc06df7](https://github.com/golang/go/tree/6732fcc06df713fc737cee5c5860bad87599bc6d) | [go1.9.3 → go1.9.4](https://github.com/golang/go/compare/go1.9.3..go1.9.4) | Review diff |
| 2018-02-16 | **1.10** | [bf86aec25972](https://github.com/golang/go/tree/bf86aec25972f3a100c3aa58a6abcbcc35bdea49) | [go1.9 → go1.10](https://github.com/golang/go/compare/go1.9..go1.10) | [Release notes](https://go.dev/doc/go1.10) |
| 2018-03-28 | **1.9.5** | [f69b0c627f94](https://github.com/golang/go/tree/f69b0c627f94b7dcaf4ec654df8e0ffa4bf46957) | [go1.9.4 → go1.9.5](https://github.com/golang/go/compare/go1.9.4..go1.9.5) | Compiler |
| 2018-03-28 | **1.10.1** | [ac7c0ee26dda](https://github.com/golang/go/tree/ac7c0ee26dda18076d5f6c151d8f920b43340ae3) | [go1.10 → go1.10.1](https://github.com/golang/go/compare/go1.10..go1.10.1) | Compiler, Runtime |
| 2018-05-01 | **1.9.6** | [20f58c6075ae](https://github.com/golang/go/tree/20f58c6075aef1bb7327ab0691ae095f9412ab5b) | [go1.9.5 → go1.9.6](https://github.com/golang/go/compare/go1.9.5..go1.9.6) | Compiler |
| 2018-05-01 | **1.10.2** | [71bdbf431b79](https://github.com/golang/go/tree/71bdbf431b79dff61944f22c25c7e085ccfc25d5) | [go1.10.1 → go1.10.2](https://github.com/golang/go/compare/go1.10.1..go1.10.2) | Compiler, Linker |
| 2018-06-05 | **1.9.7** | [7df09b4a03f9](https://github.com/golang/go/tree/7df09b4a03f9e53334672674ba7983d5e7128646) | [go1.9.6 → go1.9.7](https://github.com/golang/go/compare/go1.9.6..go1.9.7) | Review diff |
| 2018-06-05 | **1.10.3** | [fe8a0d12b141](https://github.com/golang/go/tree/fe8a0d12b14108cbe2408b417afcaab722b0727c) | [go1.10.2 → go1.10.3](https://github.com/golang/go/compare/go1.10.2..go1.10.3) | Review diff |
| 2018-08-24 | **1.10.4** | [2191fce26a7f](https://github.com/golang/go/tree/2191fce26a7fd1cd5b4975e7bd44ab44b1d9dd78) | [go1.10.3 → go1.10.4](https://github.com/golang/go/compare/go1.10.3..go1.10.4) | Linker |
| 2018-08-24 | **1.11** | [41e62b8c49d2](https://github.com/golang/go/tree/41e62b8c49d21659b48a95216e3062032285250f) | [go1.10 → go1.11](https://github.com/golang/go/compare/go1.10..go1.11) | [Release notes](https://go.dev/doc/go1.11) |
| 2018-10-01 | **1.11.1** | [26957168c4c0](https://github.com/golang/go/tree/26957168c4c0cdcc7ca4f0b19d0eb19474d224ac) | [go1.11 → go1.11.1](https://github.com/golang/go/compare/go1.11..go1.11.1) | Compiler, Types, Runtime |
| 2018-11-02 | **1.10.5** | [1ae739797ec7](https://github.com/golang/go/tree/1ae739797ec72acbd6d90b94a2366a31566205c2) | [go1.10.4 → go1.10.5](https://github.com/golang/go/compare/go1.10.4..go1.10.5) | Runtime, Linker |
| 2018-11-02 | **1.11.2** | [e8a95aeb7553](https://github.com/golang/go/tree/e8a95aeb75536496432bcace1fb2bbfa449bf0fa) | [go1.11.1 → go1.11.2](https://github.com/golang/go/compare/go1.11.1..go1.11.2) | Compiler, Types, Linker |
| 2018-12-12 | **1.10.6** | [25ca8f49c3fc](https://github.com/golang/go/tree/25ca8f49c3fc4a68daff7a23ab613e3453be5cda) | [go1.10.5 → go1.10.6](https://github.com/golang/go/compare/go1.10.5..go1.10.6) | Review diff |
| 2018-12-12 | **1.11.3** | [90c896448691](https://github.com/golang/go/tree/90c896448691b5edb0ab11110f37234f63cd28ed) | [go1.11.2 → go1.11.3](https://github.com/golang/go/compare/go1.11.2..go1.11.3) | Review diff |
| 2018-12-14 | **1.10.7** | [f5ff72d62301](https://github.com/golang/go/tree/f5ff72d62301c4e9d0a78167fab5914ca12919bd) | [go1.10.6 → go1.10.7](https://github.com/golang/go/compare/go1.10.6..go1.10.7) | Review diff |
| 2018-12-14 | **1.11.4** | [4601a4c1b1c0](https://github.com/golang/go/tree/4601a4c1b1c00fbe507508f0267ec5a9445bb7e5) | [go1.11.3 → go1.11.4](https://github.com/golang/go/compare/go1.11.3..go1.11.4) | Compiler, Types, Runtime, Linker |

## 2019

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2019-01-23 | **1.10.8** | [b0cb374daf64](https://github.com/golang/go/tree/b0cb374daf646454998bac7b393f3236a2ab6aca) | [go1.10.7 → go1.10.8](https://github.com/golang/go/compare/go1.10.7..go1.10.8) | Review diff |
| 2019-01-23 | **1.11.5** | [35bb62e60a77](https://github.com/golang/go/tree/35bb62e60a7779ff82c3067903b3306ff8666471) | [go1.11.4 → go1.11.5](https://github.com/golang/go/compare/go1.11.4..go1.11.5) | Review diff |
| 2019-02-25 | **1.12** | [05e77d41914d](https://github.com/golang/go/tree/05e77d41914d247a1e7caf37d7125ccaa5a53505) | [go1.11 → go1.12](https://github.com/golang/go/compare/go1.11..go1.12) | [Release notes](https://go.dev/doc/go1.12) |
| 2019-03-14 | **1.11.6** | [e18f2ca380f5](https://github.com/golang/go/tree/e18f2ca380f52bbf8cac039ccfdf445e9047c810) | [go1.11.5 → go1.11.6](https://github.com/golang/go/compare/go1.11.5..go1.11.6) | Compiler, Runtime, Linker |
| 2019-03-14 | **1.12.1** | [0380c9ad3884](https://github.com/golang/go/tree/0380c9ad38843d523d9c9804fe300cb7edd7cd3c) | [go1.12 → go1.12.1](https://github.com/golang/go/compare/go1.12..go1.12.1) | Compiler |
| 2019-04-05 | **1.11.7** | [2c5363d9c1cf](https://github.com/golang/go/tree/2c5363d9c1cf51457d6d2466a63e6576e80327f8) | [go1.11.6 → go1.11.7](https://github.com/golang/go/compare/go1.11.6..go1.11.7) | Runtime |
| 2019-04-05 | **1.12.2** | [ac02fdec7cd1](https://github.com/golang/go/tree/ac02fdec7cd16ea8d3de1fc33def9cfabec5170d) | [go1.12.1 → go1.12.2](https://github.com/golang/go/compare/go1.12.1..go1.12.2) | Compiler, Runtime |
| 2019-04-08 | **1.11.8** | [f8a63418e985](https://github.com/golang/go/tree/f8a63418e985d972c86d3da5bf90b7e81b72b468) | [go1.11.7 → go1.11.8](https://github.com/golang/go/compare/go1.11.7..go1.11.8) | Review diff |
| 2019-04-08 | **1.12.3** | [62ec3dd26032](https://github.com/golang/go/tree/62ec3dd260324d243491b271d53ccdfd4a1f14e3) | [go1.12.2 → go1.12.3](https://github.com/golang/go/compare/go1.12.2..go1.12.3) | Review diff |
| 2019-04-11 | **1.11.9** | [428e5f29a957](https://github.com/golang/go/tree/428e5f29a957b591d82e640b619b684aa25fba4e) | [go1.11.8 → go1.11.9](https://github.com/golang/go/compare/go1.11.8..go1.11.9) | Review diff |
| 2019-04-11 | **1.12.4** | [eda3401e807b](https://github.com/golang/go/tree/eda3401e807be8928eed48bb5fc85ffa8e62ddb4) | [go1.12.3 → go1.12.4](https://github.com/golang/go/compare/go1.12.3..go1.12.4) | Review diff |
| 2019-05-06 | **1.11.10** | [efa061d9f5d5](https://github.com/golang/go/tree/efa061d9f5d52846dfc3dda40eaf8eccfeeae8d2) | [go1.11.9 → go1.11.10](https://github.com/golang/go/compare/go1.11.9..go1.11.10) | Runtime, Linker |
| 2019-05-06 | **1.12.5** | [3a1b4e75f8b6](https://github.com/golang/go/tree/3a1b4e75f8b6c1b57db73bccf7ca871bf1a97ca9) | [go1.12.4 → go1.12.5](https://github.com/golang/go/compare/go1.12.4..go1.12.5) | Compiler, Runtime, Linker |
| 2019-06-11 | **1.11.11** | [541c49144d73](https://github.com/golang/go/tree/541c49144d73f2a03374517091835fa8a43eebe2) | [go1.11.10 → go1.11.11](https://github.com/golang/go/compare/go1.11.10..go1.11.11) | Review diff |
| 2019-06-11 | **1.12.6** | [4ce6a8e89668](https://github.com/golang/go/tree/4ce6a8e89668b87dce67e2f55802903d6eb9110a) | [go1.12.5 → go1.12.6](https://github.com/golang/go/compare/go1.12.5..go1.12.6) | Compiler, Linker |
| 2019-07-08 | **1.11.12** | [4128f163d6dc](https://github.com/golang/go/tree/4128f163d6dca1b8d703da8cf86ef679608856a0) | [go1.11.11 → go1.11.12](https://github.com/golang/go/compare/go1.11.11..go1.11.12) | Compiler, Linker |
| 2019-07-08 | **1.12.7** | [7f416b4f0486](https://github.com/golang/go/tree/7f416b4f048677d0784e6941516c0f1e6052b2d6) | [go1.12.6 → go1.12.7](https://github.com/golang/go/compare/go1.12.6..go1.12.7) | Compiler, Linker |
| 2019-08-13 | **1.11.13** | [b2967c0e5c52](https://github.com/golang/go/tree/b2967c0e5c5271bb4469e1f615fb85879ebd8a57) | [go1.11.12 → go1.11.13](https://github.com/golang/go/compare/go1.11.12..go1.11.13) | Review diff |
| 2019-08-13 | **1.12.8** | [306a74284eb2](https://github.com/golang/go/tree/306a74284eb261acb34ce7f70962f357906a2759) | [go1.12.7 → go1.12.8](https://github.com/golang/go/compare/go1.12.7..go1.12.8) | Review diff |
| 2019-08-15 | **1.12.9** | [06472b99cdf5](https://github.com/golang/go/tree/06472b99cdf59f00049f3cd8c9e05ba283cb2c56) | [go1.12.8 → go1.12.9](https://github.com/golang/go/compare/go1.12.8..go1.12.9) | Linker |
| 2019-09-03 | **1.13** | [cc8838d645b2](https://github.com/golang/go/tree/cc8838d645b2b7026c1f3aaceb011775c5ca3a08) | [go1.12 → go1.13](https://github.com/golang/go/compare/go1.12..go1.13) | [Release notes](https://go.dev/doc/go1.13) |
| 2019-09-25 | **1.12.10** | [6c15c7cce718](https://github.com/golang/go/tree/6c15c7cce718e1e9a47f4f0ab1bd70923b04557b) | [go1.12.9 → go1.12.10](https://github.com/golang/go/compare/go1.12.9..go1.12.10) | Review diff |
| 2019-09-25 | **1.13.1** | [b17fd8e49d24](https://github.com/golang/go/tree/b17fd8e49d24eb298c53de5cd0a8923f1e0270ba) | [go1.13 → go1.13.1](https://github.com/golang/go/compare/go1.13..go1.13.1) | Review diff |
| 2019-10-17 | **1.12.11** | [ef74bfc859c9](https://github.com/golang/go/tree/ef74bfc859c918aeab796c2fa18f4a5dde862343) | [go1.12.10 → go1.12.11](https://github.com/golang/go/compare/go1.12.10..go1.12.11) | Review diff |
| 2019-10-17 | **1.12.12** | [9e6d3ca2794c](https://github.com/golang/go/tree/9e6d3ca2794c04b3f65019ee90b6e406bcfc9286) | [go1.12.11 → go1.12.12](https://github.com/golang/go/compare/go1.12.11..go1.12.12) | Runtime |
| 2019-10-17 | **1.13.2** | [72766093e6bd](https://github.com/golang/go/tree/72766093e6bd092eb18df3759055625ba8436484) | [go1.13.1 → go1.13.2](https://github.com/golang/go/compare/go1.13.1..go1.13.2) | Compiler |
| 2019-10-17 | **1.13.3** | [e64356a4484d](https://github.com/golang/go/tree/e64356a4484deb5da57396a4cd80e26667b86b79) | [go1.13.2 → go1.13.3](https://github.com/golang/go/compare/go1.13.2..go1.13.3) | Runtime |
| 2019-10-31 | **1.12.13** | [a8528068d581](https://github.com/golang/go/tree/a8528068d581fcd110d0cb4f3c04ad77261abf6d) | [go1.12.12 → go1.12.13](https://github.com/golang/go/compare/go1.12.12..go1.12.13) | Review diff |
| 2019-10-31 | **1.13.4** | [3f995c3f3b43](https://github.com/golang/go/tree/3f995c3f3b43033013013e6c7ccc93a9b1411ca9) | [go1.13.3 → go1.13.4](https://github.com/golang/go/compare/go1.13.3..go1.13.4) | Review diff |
| 2019-12-04 | **1.12.14** | [8a720dabf102](https://github.com/golang/go/tree/8a720dabf102975ced5664b9cf668ac4ca080245) | [go1.12.13 → go1.12.14](https://github.com/golang/go/compare/go1.12.13..go1.12.14) | Runtime |
| 2019-12-04 | **1.13.5** | [9341fe073e6f](https://github.com/golang/go/tree/9341fe073e6f7742c9d61982084874560dac2014) | [go1.13.4 → go1.13.5](https://github.com/golang/go/compare/go1.13.4..go1.13.5) | Runtime, Linker |

## 2020

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2020-01-09 | **1.12.15** | [694e20f4e08a](https://github.com/golang/go/tree/694e20f4e08af7e7669c9652424d0df9b0b83f00) | [go1.12.14 → go1.12.15](https://github.com/golang/go/compare/go1.12.14..go1.12.15) | Runtime |
| 2020-01-09 | **1.13.6** | [14b79df428fd](https://github.com/golang/go/tree/14b79df428fdab83ebc813a72ab714d1e2c488d2) | [go1.13.5 → go1.13.6](https://github.com/golang/go/compare/go1.13.5..go1.13.6) | Runtime |
| 2020-01-28 | **1.12.16** | [deac3221fc4c](https://github.com/golang/go/tree/deac3221fc4cd365fb40d269dd56551e9d354356) | [go1.12.15 → go1.12.16](https://github.com/golang/go/compare/go1.12.15..go1.12.16) | Review diff |
| 2020-01-28 | **1.13.7** | [7d2473dc81c6](https://github.com/golang/go/tree/7d2473dc81c659fba3f3b83bc6e93ca5fe37a898) | [go1.13.6 → go1.13.7](https://github.com/golang/go/compare/go1.13.6..go1.13.7) | Review diff |
| 2020-02-12 | **1.12.17** | [46cb01619038](https://github.com/golang/go/tree/46cb016190389b7e37b21f04e5343a628ca1f662) | [go1.12.16 → go1.12.17](https://github.com/golang/go/compare/go1.12.16..go1.12.17) | Runtime |
| 2020-02-12 | **1.13.8** | [a7acf9af07bd](https://github.com/golang/go/tree/a7acf9af07bdc288129fa5756768b41f312d05f4) | [go1.13.7 → go1.13.8](https://github.com/golang/go/compare/go1.13.7..go1.13.8) | Runtime |
| 2020-02-25 | **1.14** | [20a838ab9417](https://github.com/golang/go/tree/20a838ab94178c55bc4dc23ddc332fce8545a493) | [go1.13 → go1.14](https://github.com/golang/go/compare/go1.13..go1.14) | [Release notes](https://go.dev/doc/go1.14) |
| 2020-03-19 | **1.13.9** | [33554bc6af72](https://github.com/golang/go/tree/33554bc6af72f13e5eb319fd5f5aa5c9a150a60c) | [go1.13.8 → go1.13.9](https://github.com/golang/go/compare/go1.13.8..go1.13.9) | Runtime |
| 2020-03-19 | **1.14.1** | [564c76a268b7](https://github.com/golang/go/tree/564c76a268b75f56d6f465b82fba7f6fb929fd70) | [go1.14 → go1.14.1](https://github.com/golang/go/compare/go1.14..go1.14.1) | Runtime |
| 2020-04-08 | **1.13.10** | [a57f07aac237](https://github.com/golang/go/tree/a57f07aac237d366630e85d080ef1ce0c34f0d09) | [go1.13.9 → go1.13.10](https://github.com/golang/go/compare/go1.13.9..go1.13.10) | Runtime |
| 2020-04-08 | **1.14.2** | [96745b980cfd](https://github.com/golang/go/tree/96745b980cfde139e8611772e2bc0c59a8e6cdf7) | [go1.14.1 → go1.14.2](https://github.com/golang/go/compare/go1.14.1..go1.14.2) | Runtime |
| 2020-05-14 | **1.13.11** | [237b6067c17a](https://github.com/golang/go/tree/237b6067c17ac3ef1e02632b77deefb5e9837cbb) | [go1.13.10 → go1.13.11](https://github.com/golang/go/compare/go1.13.10..go1.13.11) | Compiler |
| 2020-05-14 | **1.14.3** | [f296b7a6f045](https://github.com/golang/go/tree/f296b7a6f045325a230f77e9bda1470b1270f817) | [go1.14.2 → go1.14.3](https://github.com/golang/go/compare/go1.14.2..go1.14.3) | Compiler, Runtime |
| 2020-06-01 | **1.13.12** | [6be4a5eb4898](https://github.com/golang/go/tree/6be4a5eb4898c7b5e7557dda061cc09ba310698b) | [go1.13.11 → go1.13.12](https://github.com/golang/go/compare/go1.13.11..go1.13.12) | Types, Runtime |
| 2020-06-01 | **1.14.4** | [83b181c68bf3](https://github.com/golang/go/tree/83b181c68bf332ac7948f145f33d128377a09c42) | [go1.14.3 → go1.14.4](https://github.com/golang/go/compare/go1.14.3..go1.14.4) | Runtime |
| 2020-07-14 | **1.13.13** | [1f8859c22ccd](https://github.com/golang/go/tree/1f8859c22ccdeb969b252c8139bf4b1aae5c4909) | [go1.13.12 → go1.13.13](https://github.com/golang/go/compare/go1.13.12..go1.13.13) | Review diff |
| 2020-07-14 | **1.14.5** | [36fcde1676a0](https://github.com/golang/go/tree/36fcde1676a0d3863cb5f295eed6938cd782fcbb) | [go1.14.4 → go1.14.5](https://github.com/golang/go/compare/go1.14.4..go1.14.5) | Review diff |
| 2020-07-16 | **1.13.14** | [d3ba94164a1c](https://github.com/golang/go/tree/d3ba94164a1c404a01369fb54ddd4f5b94d91348) | [go1.13.13 → go1.13.14](https://github.com/golang/go/compare/go1.13.13..go1.13.14) | Compiler |
| 2020-07-16 | **1.14.6** | [edfd6f284860](https://github.com/golang/go/tree/edfd6f28486017dcb136cd3f3ec252706d4b326e) | [go1.14.5 → go1.14.6](https://github.com/golang/go/compare/go1.14.5..go1.14.6) | Compiler, Linker |
| 2020-08-06 | **1.13.15** | [e71b61180aa1](https://github.com/golang/go/tree/e71b61180aa19a60c23b3b7e3f6586726ebe4fd1) | [go1.13.14 → go1.13.15](https://github.com/golang/go/compare/go1.13.14..go1.13.15) | Review diff |
| 2020-08-06 | **1.14.7** | [d571a77846df](https://github.com/golang/go/tree/d571a77846dfee8efd076223a882915cd6cb52f4) | [go1.14.6 → go1.14.7](https://github.com/golang/go/compare/go1.14.6..go1.14.7) | Review diff |
| 2020-08-11 | **1.15** | [0fdc3801bfd4](https://github.com/golang/go/tree/0fdc3801bfd43d6f55e4ea5bf095e1ea55430339) | [go1.14 → go1.15](https://github.com/golang/go/compare/go1.14..go1.15) | [Release notes](https://go.dev/doc/go1.15) |
| 2020-09-01 | **1.14.8** | [c187a3d47c41](https://github.com/golang/go/tree/c187a3d47c41d54bd570905caad128ba947e3d03) | [go1.14.7 → go1.14.8](https://github.com/golang/go/compare/go1.14.7..go1.14.8) | Review diff |
| 2020-09-01 | **1.15.1** | [01af46f7cc41](https://github.com/golang/go/tree/01af46f7cc419da19f8a6a444da8f6022c016803) | [go1.15 → go1.15.1](https://github.com/golang/go/compare/go1.15..go1.15.1) | Review diff |
| 2020-09-09 | **1.14.9** | [26a85c3634b8](https://github.com/golang/go/tree/26a85c3634b8b5dc9cf8adb30664dac0ddc6acf0) | [go1.14.8 → go1.14.9](https://github.com/golang/go/compare/go1.14.8..go1.14.9) | Compiler, Runtime, Linker |
| 2020-09-09 | **1.15.2** | [9706f510a5e2](https://github.com/golang/go/tree/9706f510a5e2754595d716bd64be8375997311fb) | [go1.15.1 → go1.15.2](https://github.com/golang/go/compare/go1.15.1..go1.15.2) | Compiler, Runtime |
| 2020-10-14 | **1.14.10** | [b5a3989dac97](https://github.com/golang/go/tree/b5a3989dac97270b89cfce250cbb42695647d5cb) | [go1.14.9 → go1.14.10](https://github.com/golang/go/compare/go1.14.9..go1.14.10) | Compiler, Runtime |
| 2020-10-14 | **1.15.3** | [1984ee00048b](https://github.com/golang/go/tree/1984ee00048b63eacd2155cd6d74a2d13e998272) | [go1.15.2 → go1.15.3](https://github.com/golang/go/compare/go1.15.2..go1.15.3) | Compiler, Runtime |
| 2020-11-05 | **1.14.11** | [e82710b82595](https://github.com/golang/go/tree/e82710b825958f30b924fc6dba1fd0a63b517199) | [go1.14.10 → go1.14.11](https://github.com/golang/go/compare/go1.14.10..go1.14.11) | Runtime |
| 2020-11-05 | **1.15.4** | [0e953add9656](https://github.com/golang/go/tree/0e953add9656c32a788e06438cd7b533e968b7f8) | [go1.15.3 → go1.15.4](https://github.com/golang/go/compare/go1.15.3..go1.15.4) | Compiler, Runtime, Linker |
| 2020-11-12 | **1.14.12** | [bc9c580409b6](https://github.com/golang/go/tree/bc9c580409b61af6b29f0cbd9d45bec63dbe2ccb) | [go1.14.11 → go1.14.12](https://github.com/golang/go/compare/go1.14.11..go1.14.12) | Review diff |
| 2020-11-12 | **1.15.5** | [c53315d6cf1b](https://github.com/golang/go/tree/c53315d6cf1b4bfea6ff356b4a1524778c683bb9) | [go1.15.4 → go1.15.5](https://github.com/golang/go/compare/go1.15.4..go1.15.5) | Review diff |
| 2020-12-03 | **1.14.13** | [6eed7d361d27](https://github.com/golang/go/tree/6eed7d361d276b69a1cfdeeb7690237a6385b073) | [go1.14.12 → go1.14.13](https://github.com/golang/go/compare/go1.14.12..go1.14.13) | Compiler, Runtime |
| 2020-12-03 | **1.15.6** | [9b955d2d3fcf](https://github.com/golang/go/tree/9b955d2d3fcff6a5bc8bce7bafdc4c634a28e95b) | [go1.15.5 → go1.15.6](https://github.com/golang/go/compare/go1.15.5..go1.15.6) | Compiler, Runtime, Linker |

## 2021

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2021-01-19 | **1.14.14** | [ccb4f250bd7e](https://github.com/golang/go/tree/ccb4f250bd7e382e50824c36ec5a3e1a57dcf11a) | [go1.14.13 → go1.14.14](https://github.com/golang/go/compare/go1.14.13..go1.14.14) | Review diff |
| 2021-01-19 | **1.15.7** | [2117ea9737bc](https://github.com/golang/go/tree/2117ea9737bc9cb2e30cb087b76a283f68768819) | [go1.15.6 → go1.15.7](https://github.com/golang/go/compare/go1.15.6..go1.15.7) | Review diff |
| 2021-02-04 | **1.14.15** | [5cf057ddedfb](https://github.com/golang/go/tree/5cf057ddedfbb149b71c85ec86050431dd6b2d9d) | [go1.14.14 → go1.14.15](https://github.com/golang/go/compare/go1.14.14..go1.14.15) | Compiler, Runtime |
| 2021-02-04 | **1.15.8** | [fa6752a53707](https://github.com/golang/go/tree/fa6752a5370735b8c2404d6de5191f2eea67130f) | [go1.15.7 → go1.15.8](https://github.com/golang/go/compare/go1.15.7..go1.15.8) | Compiler, Runtime, Linker |
| 2021-02-16 | **1.16** | [f21be2fdc6f1](https://github.com/golang/go/tree/f21be2fdc6f1becdbed1592ea0b245cdeedc5ac8) | [go1.15 → go1.16](https://github.com/golang/go/compare/go1.15..go1.16) | [Release notes](https://go.dev/doc/go1.16) |
| 2021-03-10 | **1.15.9** | [13722418773b](https://github.com/golang/go/tree/13722418773b6a081816e8cc48131306565db1bd) | [go1.15.8 → go1.15.9](https://github.com/golang/go/compare/go1.15.8..go1.15.9) | Review diff |
| 2021-03-10 | **1.16.1** | [e9e0473681e5](https://github.com/golang/go/tree/e9e0473681e581040b4adcd64b53967e1572fe8d) | [go1.16 → go1.16.1](https://github.com/golang/go/compare/go1.16..go1.16.1) | Review diff |
| 2021-03-11 | **1.15.10** | [dcffdac515a1](https://github.com/golang/go/tree/dcffdac515a1d409bcb61783d57ddb137b4741b9) | [go1.15.9 → go1.15.10](https://github.com/golang/go/compare/go1.15.9..go1.15.10) | Compiler |
| 2021-03-11 | **1.16.2** | [3979fb9af9cc](https://github.com/golang/go/tree/3979fb9af9ccfc0b7ccb613dcf256b18c2c295f0) | [go1.16.1 → go1.16.2](https://github.com/golang/go/compare/go1.16.1..go1.16.2) | Compiler, Linker |
| 2021-04-01 | **1.15.11** | [8c163e85267d](https://github.com/golang/go/tree/8c163e85267d146274f68854fe02b4a495586584) | [go1.15.10 → go1.15.11](https://github.com/golang/go/compare/go1.15.10..go1.15.11) | Compiler, Runtime, Linker |
| 2021-04-01 | **1.16.3** | [9baddd3f2123](https://github.com/golang/go/tree/9baddd3f21230c55f0ad2a10f5f20579dcf0a0bb) | [go1.16.2 → go1.16.3](https://github.com/golang/go/compare/go1.16.2..go1.16.3) | Compiler, Runtime, Linker |
| 2021-05-06 | **1.15.12** | [07d8cba9e15f](https://github.com/golang/go/tree/07d8cba9e15f5c5a3b0462a9215dbeac0cebf027) | [go1.15.11 → go1.15.12](https://github.com/golang/go/compare/go1.15.11..go1.15.12) | Compiler, Runtime |
| 2021-05-06 | **1.16.4** | [04cd717a269d](https://github.com/golang/go/tree/04cd717a269d94d3b3459a3aaf43bc71e3112b7a) | [go1.16.3 → go1.16.4](https://github.com/golang/go/compare/go1.16.3..go1.16.4) | Compiler, Runtime |
| 2021-06-03 | **1.15.13** | [ab7f8297f973](https://github.com/golang/go/tree/ab7f8297f9734b24a43a942930258cda411f16a3) | [go1.15.12 → go1.15.13](https://github.com/golang/go/compare/go1.15.12..go1.15.13) | Linker |
| 2021-06-03 | **1.16.5** | [7677616a263e](https://github.com/golang/go/tree/7677616a263e8ded606cc8297cb67ddc667a876e) | [go1.16.4 → go1.16.5](https://github.com/golang/go/compare/go1.16.4..go1.16.5) | Linker |
| 2021-07-12 | **1.15.14** | [c6d89dbf9954](https://github.com/golang/go/tree/c6d89dbf9954b101589e2db8e170b84167782109) | [go1.15.13 → go1.15.14](https://github.com/golang/go/compare/go1.15.13..go1.15.14) | Linker |
| 2021-07-12 | **1.16.6** | [bc51e930274a](https://github.com/golang/go/tree/bc51e930274a5d5835ac8797978afc0864c9e30c) | [go1.16.5 → go1.16.6](https://github.com/golang/go/compare/go1.16.5..go1.16.6) | Compiler |
| 2021-08-05 | **1.15.15** | [acbe242f8a2c](https://github.com/golang/go/tree/acbe242f8a2cae8ef4749806291a37d23089b572) | [go1.15.14 → go1.15.15](https://github.com/golang/go/compare/go1.15.14..go1.15.15) | Compiler, Runtime |
| 2021-08-05 | **1.16.7** | [fa6aa872225f](https://github.com/golang/go/tree/fa6aa872225f8d33a90d936e7a81b64d2cea68e1) | [go1.16.6 → go1.16.7](https://github.com/golang/go/compare/go1.16.6..go1.16.7) | Compiler, Runtime, Linker |
| 2021-08-16 | **1.17** | [ec5170397c72](https://github.com/golang/go/tree/ec5170397c724a8ae440b2bc529f857c86f0e6b1) | [go1.16 → go1.17](https://github.com/golang/go/compare/go1.16..go1.17) | [Release notes](https://go.dev/doc/go1.17) |
| 2021-09-09 | **1.16.8** | [170a72e58bd1](https://github.com/golang/go/tree/170a72e58bd128b421f4b3974fe2a37fd035efdf) | [go1.16.7 → go1.16.8](https://github.com/golang/go/compare/go1.16.7..go1.16.8) | Runtime |
| 2021-09-09 | **1.17.1** | [21a4e67ad58e](https://github.com/golang/go/tree/21a4e67ad58e3c4a7c5254f60cda5be5c3c450ff) | [go1.17 → go1.17.1](https://github.com/golang/go/compare/go1.17..go1.17.1) | Compiler, Types, Linker |
| 2021-10-07 | **1.16.9** | [c580180744e6](https://github.com/golang/go/tree/c580180744e60d6c84fc0b59d634fcff01290780) | [go1.16.8 → go1.16.9](https://github.com/golang/go/compare/go1.16.8..go1.16.9) | Runtime, Linker |
| 2021-10-07 | **1.17.2** | [2ac3bdf378ae](https://github.com/golang/go/tree/2ac3bdf378ae408ad8c993084c1c6f7d05b7dff8) | [go1.17.1 → go1.17.2](https://github.com/golang/go/compare/go1.17.1..go1.17.2) | Compiler, Runtime, Linker |
| 2021-11-04 | **1.16.10** | [23991f50b34f](https://github.com/golang/go/tree/23991f50b34f8707bcfc7761321bb3b0e9dba10e) | [go1.16.9 → go1.16.10](https://github.com/golang/go/compare/go1.16.9..go1.16.10) | Compiler, Runtime, Linker |
| 2021-11-04 | **1.17.3** | [f58c78a57715](https://github.com/golang/go/tree/f58c78a5771570667b26e8c74faa017bd4c2c448) | [go1.17.2 → go1.17.3](https://github.com/golang/go/compare/go1.17.2..go1.17.3) | Compiler, Runtime, Linker |
| 2021-12-02 | **1.16.11** | [8faefcbfce6d](https://github.com/golang/go/tree/8faefcbfce6d2b2875ab74d81bb4e94b2e3adaf5) | [go1.16.10 → go1.16.11](https://github.com/golang/go/compare/go1.16.10..go1.16.11) | Compiler, Runtime |
| 2021-12-02 | **1.17.4** | [0f2d0d0694c8](https://github.com/golang/go/tree/0f2d0d0694c8680909252ca45dbffbcaff8e430a) | [go1.17.3 → go1.17.4](https://github.com/golang/go/compare/go1.17.3..go1.17.4) | Compiler, Types, Runtime, Linker |
| 2021-12-09 | **1.16.12** | [f1f3923d2e3a](https://github.com/golang/go/tree/f1f3923d2e3a0952c698d2901fc052046fa4af3d) | [go1.16.11 → go1.16.12](https://github.com/golang/go/compare/go1.16.11..go1.16.12) | Review diff |
| 2021-12-09 | **1.17.5** | [de690c2ff8e3](https://github.com/golang/go/tree/de690c2ff8e323c7ce9e274f986dc6f824b35405) | [go1.17.4 → go1.17.5](https://github.com/golang/go/compare/go1.17.4..go1.17.5) | Review diff |

## 2022

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2022-01-06 | **1.16.13** | [378766af9ed0](https://github.com/golang/go/tree/378766af9ed0f2e28d67c2b50e73db7573656669) | [go1.16.12 → go1.16.13](https://github.com/golang/go/compare/go1.16.12..go1.16.13) | Compiler, Runtime, Linker |
| 2022-01-06 | **1.17.6** | [9de1ac6ac2ca](https://github.com/golang/go/tree/9de1ac6ac2cad3871760d0aa288f5ca713afd0a6) | [go1.17.5 → go1.17.6](https://github.com/golang/go/compare/go1.17.5..go1.17.6) | Compiler, Runtime, Linker |
| 2022-02-10 | **1.16.14** | [0a6cf8706fdd](https://github.com/golang/go/tree/0a6cf8706fdd0fe1bd26e4d1ecbcd41650bf5e6c) | [go1.16.13 → go1.16.14](https://github.com/golang/go/compare/go1.16.13..go1.16.14) | Compiler, Runtime, Linker |
| 2022-02-10 | **1.17.7** | [6a70ee2873b2](https://github.com/golang/go/tree/6a70ee2873b2367e2a0d6e7d7e167c072b99daf0) | [go1.17.6 → go1.17.7](https://github.com/golang/go/compare/go1.17.6..go1.17.7) | Compiler, Runtime, Linker |
| 2022-03-03 | **1.16.15** | [7de0c90a1771](https://github.com/golang/go/tree/7de0c90a1771146bcba5663fb257c52acffe6161) | [go1.16.14 → go1.16.15](https://github.com/golang/go/compare/go1.16.14..go1.16.15) | Compiler, Runtime |
| 2022-03-03 | **1.17.8** | [7dd10d4ce20e](https://github.com/golang/go/tree/7dd10d4ce20e64d96a10cb67794851a58d96a2aa) | [go1.17.7 → go1.17.8](https://github.com/golang/go/compare/go1.17.7..go1.17.8) | Compiler, Runtime |
| 2022-03-15 | **1.18** | [4aa1efed4853](https://github.com/golang/go/tree/4aa1efed4853ea067d665a952eee77c52faac774) | [go1.17 → go1.18](https://github.com/golang/go/compare/go1.17..go1.18) | [Release notes](https://go.dev/doc/go1.18) |
| 2022-04-12 | **1.17.9** | [346b18ee9d15](https://github.com/golang/go/tree/346b18ee9d15410ab08dd583787c64dbed0666d2) | [go1.17.8 → go1.17.9](https://github.com/golang/go/compare/go1.17.8..go1.17.9) | Runtime, Linker |
| 2022-04-12 | **1.18.1** | [0b0d2fe66d23](https://github.com/golang/go/tree/0b0d2fe66d2348fa694a925595807859bf08a391) | [go1.18 → go1.18.1](https://github.com/golang/go/compare/go1.18..go1.18.1) | Compiler, Types, Runtime, Linker |
| 2022-05-10 | **1.17.10** | [085c61ae5171](https://github.com/golang/go/tree/085c61ae517110168841be0afeb8f883d66fe95a) | [go1.17.9 → go1.17.10](https://github.com/golang/go/compare/go1.17.9..go1.17.10) | Compiler, Runtime |
| 2022-05-10 | **1.18.2** | [8ed0e51b5e5c](https://github.com/golang/go/tree/8ed0e51b5e5cc50985444f39dc56c55e4fa3bcf9) | [go1.18.1 → go1.18.2](https://github.com/golang/go/compare/go1.18.1..go1.18.2) | Compiler, Types, Runtime |
| 2022-06-01 | **1.17.11** | [26cdea3acca2](https://github.com/golang/go/tree/26cdea3acca29db94541236f0037a20aa22ce2d7) | [go1.17.10 → go1.17.11](https://github.com/golang/go/compare/go1.17.10..go1.17.11) | Review diff |
| 2022-06-01 | **1.18.3** | [4068be56ce77](https://github.com/golang/go/tree/4068be56ce7721a3d75606ea986d11e9ca27077a) | [go1.18.2 → go1.18.3](https://github.com/golang/go/compare/go1.18.2..go1.18.3) | Compiler |
| 2022-07-12 | **1.17.12** | [1ed3c127dace](https://github.com/golang/go/tree/1ed3c127daceaffb9aadc806ba60f0b51b47421b) | [go1.17.11 → go1.17.12](https://github.com/golang/go/compare/go1.17.11..go1.17.12) | Compiler, Runtime |
| 2022-07-12 | **1.18.4** | [88a06f40dfcd](https://github.com/golang/go/tree/88a06f40dfcdc4d37346be169f2b1b9070f38bb3) | [go1.18.3 → go1.18.4](https://github.com/golang/go/compare/go1.18.3..go1.18.4) | Compiler, Runtime, Linker |
| 2022-08-01 | **1.17.13** | [15da892a4950](https://github.com/golang/go/tree/15da892a4950a4caac987ee72c632436329f62d5) | [go1.17.12 → go1.17.13](https://github.com/golang/go/compare/go1.17.12..go1.17.13) | Compiler, Runtime |
| 2022-08-01 | **1.18.5** | [be59153dd8e6](https://github.com/golang/go/tree/be59153dd8e67d83428e18a44dd29df3059c21fe) | [go1.18.4 → go1.18.5](https://github.com/golang/go/compare/go1.18.4..go1.18.5) | Compiler, Runtime |
| 2022-08-02 | **1.19** | [43456202a1e5](https://github.com/golang/go/tree/43456202a1e55da55666fac9d56ace7654a65b64) | [go1.18 → go1.19](https://github.com/golang/go/compare/go1.18..go1.19) | [Release notes](https://go.dev/doc/go1.19) |
| 2022-09-06 | **1.18.6** | [170d78d9baa8](https://github.com/golang/go/tree/170d78d9baa82d1b64682c5d1f15e5f386f18f3e) | [go1.18.5 → go1.18.6](https://github.com/golang/go/compare/go1.18.5..go1.18.6) | Compiler, Runtime |
| 2022-09-06 | **1.19.1** | [4a4127bccc82](https://github.com/golang/go/tree/4a4127bccc826ebb6079af3252bc6bfeaec187c4) | [go1.19 → go1.19.1](https://github.com/golang/go/compare/go1.19..go1.19.1) | Compiler, Runtime, Linker |
| 2022-10-04 | **1.18.7** | [947091d31ccd](https://github.com/golang/go/tree/947091d31ccda14b0a362adff37b6e037f0f59f3) | [go1.18.6 → go1.18.7](https://github.com/golang/go/compare/go1.18.6..go1.18.7) | Compiler, Types, Linker |
| 2022-10-04 | **1.19.2** | [895664482c0e](https://github.com/golang/go/tree/895664482c0ebe5cec4a6935615a1e9610bbf1e3) | [go1.19.1 → go1.19.2](https://github.com/golang/go/compare/go1.19.1..go1.19.2) | Compiler, Types, Runtime, Linker |
| 2022-11-01 | **1.18.8** | [156bf3dd36a9](https://github.com/golang/go/tree/156bf3dd36a9264f721dc98749c8899c559cca43) | [go1.18.7 → go1.18.8](https://github.com/golang/go/compare/go1.18.7..go1.18.8) | Runtime |
| 2022-11-01 | **1.19.3** | [5d5ed57b134b](https://github.com/golang/go/tree/5d5ed57b134b7a02259ff070864f753c9e601a18) | [go1.19.2 → go1.19.3](https://github.com/golang/go/compare/go1.19.2..go1.19.3) | Compiler, Runtime |
| 2022-12-06 | **1.18.9** | [0d8a92bdfd3d](https://github.com/golang/go/tree/0d8a92bdfd3d6d1b24f47e05f9be46645aec94f0) | [go1.18.8 → go1.18.9](https://github.com/golang/go/compare/go1.18.8..go1.18.9) | Compiler, Runtime |
| 2022-12-06 | **1.19.4** | [dc04f3ba1f25](https://github.com/golang/go/tree/dc04f3ba1f25313bc9c97e728620206c235db9ee) | [go1.19.3 → go1.19.4](https://github.com/golang/go/compare/go1.19.3..go1.19.4) | Compiler, Runtime |

## 2023

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2023-01-10 | **1.18.10** | [581603cb7d02](https://github.com/golang/go/tree/581603cb7d02019bbf4ff508014038f3120a3dcb) | [go1.18.9 → go1.18.10](https://github.com/golang/go/compare/go1.18.9..go1.18.10) | Compiler, Linker |
| 2023-01-10 | **1.19.5** | [1e9ff255a130](https://github.com/golang/go/tree/1e9ff255a130200fcc4ec5e911d28181fce947d5) | [go1.19.4 → go1.19.5](https://github.com/golang/go/compare/go1.19.4..go1.19.5) | Compiler, Linker |
| 2023-02-01 | **1.20** | [de4748c47c67](https://github.com/golang/go/tree/de4748c47c67392a57f250714509f590f68ad395) | [go1.19 → go1.20](https://github.com/golang/go/compare/go1.19..go1.20) | [Release notes](https://go.dev/doc/go1.20) |
| 2023-02-14 | **1.19.6** | [8656c03fee94](https://github.com/golang/go/tree/8656c03fee94ce9cdc4da120b831c2fb9fd68d9d) | [go1.19.5 → go1.19.6](https://github.com/golang/go/compare/go1.19.5..go1.19.6) | Runtime, Linker |
| 2023-02-14 | **1.20.1** | [202a1a570641](https://github.com/golang/go/tree/202a1a57064127c3f19d96df57b9f9586145e21c) | [go1.20 → go1.20.1](https://github.com/golang/go/compare/go1.20..go1.20.1) | Compiler, Runtime, Linker |
| 2023-03-07 | **1.19.7** | [7bd22aafe41b](https://github.com/golang/go/tree/7bd22aafe41be40e2174335a3dc55431ca9548ec) | [go1.19.6 → go1.19.7](https://github.com/golang/go/compare/go1.19.6..go1.19.7) | Runtime, Linker |
| 2023-03-07 | **1.20.2** | [aee9a19c559d](https://github.com/golang/go/tree/aee9a19c559da6fd258a8609556d89f6fad2a6d8) | [go1.20.1 → go1.20.2](https://github.com/golang/go/compare/go1.20.1..go1.20.2) | Compiler, Runtime, Linker |
| 2023-04-04 | **1.19.8** | [ca305e101d89](https://github.com/golang/go/tree/ca305e101d89969b5cc6a812b1f12038b769aaa2) | [go1.19.7 → go1.19.8](https://github.com/golang/go/compare/go1.19.7..go1.19.8) | Runtime, Linker |
| 2023-04-04 | **1.20.3** | [7c47a6b15782](https://github.com/golang/go/tree/7c47a6b15782b13ecb76fd3c6c18e5f1edc34733) | [go1.20.2 → go1.20.3](https://github.com/golang/go/compare/go1.20.2..go1.20.3) | Compiler, Runtime, Linker |
| 2023-05-02 | **1.19.9** | [484330d038d0](https://github.com/golang/go/tree/484330d038d060c6e4db3dc8e6ea2b811b2a44d8) | [go1.19.8 → go1.19.9](https://github.com/golang/go/compare/go1.19.8..go1.19.9) | Compiler, Runtime |
| 2023-05-02 | **1.20.4** | [324c3ace2d2e](https://github.com/golang/go/tree/324c3ace2d2e4e30949baa23b4c9aac8a4123317) | [go1.20.3 → go1.20.4](https://github.com/golang/go/compare/go1.20.3..go1.20.4) | Compiler, Runtime |
| 2023-06-06 | **1.19.10** | [7fe60b5df764](https://github.com/golang/go/tree/7fe60b5df764f5a16a2c40e4412b5ed60f709192) | [go1.19.9 → go1.19.10](https://github.com/golang/go/compare/go1.19.9..go1.19.10) | Compiler, Runtime |
| 2023-06-06 | **1.20.5** | [e827d41c0a2e](https://github.com/golang/go/tree/e827d41c0a2ea392c117a790cdfed0022e419424) | [go1.20.4 → go1.20.5](https://github.com/golang/go/compare/go1.20.4..go1.20.5) | Compiler, Runtime |
| 2023-07-11 | **1.19.11** | [e58941fc2577](https://github.com/golang/go/tree/e58941fc25771784319ebd0178e566ecf7d3d8c1) | [go1.19.10 → go1.19.11](https://github.com/golang/go/compare/go1.19.10..go1.19.11) | Runtime |
| 2023-07-11 | **1.20.6** | [2c358ffe9762](https://github.com/golang/go/tree/2c358ffe9762ba08c8db0196942395f97775e31b) | [go1.20.5 → go1.20.6](https://github.com/golang/go/compare/go1.20.5..go1.20.6) | Compiler, Runtime |
| 2023-08-01 | **1.19.12** | [0ae54ddd3730](https://github.com/golang/go/tree/0ae54ddd37302bdd2a8c775135bf5f076a18eeb3) | [go1.19.11 → go1.19.12](https://github.com/golang/go/compare/go1.19.11..go1.19.12) | Compiler |
| 2023-08-01 | **1.20.7** | [adb775e309de](https://github.com/golang/go/tree/adb775e309dea43157e931835e920ac9e7769abe) | [go1.20.6 → go1.20.7](https://github.com/golang/go/compare/go1.20.6..go1.20.7) | Compiler |
| 2023-08-08 | **1.21.0** | [c19c4c566c63](https://github.com/golang/go/tree/c19c4c566c63818dfd059b352e52c4710eecf14d) | [go1.20 → go1.21.0](https://github.com/golang/go/compare/go1.20..go1.21.0) | [Release notes](https://go.dev/doc/go1.21) |
| 2023-09-06 | **1.19.13** | [619b8fd7d2c9](https://github.com/golang/go/tree/619b8fd7d2c94af12933f409e962b99aa9263555) | [go1.19.12 → go1.19.13](https://github.com/golang/go/compare/go1.19.12..go1.19.13) | Review diff |
| 2023-09-06 | **1.20.8** | [d5b851804329](https://github.com/golang/go/tree/d5b851804329aa547dafa278a0c35dd62298d651) | [go1.20.7 → go1.20.8](https://github.com/golang/go/compare/go1.20.7..go1.20.8) | Compiler, Types, Runtime |
| 2023-09-06 | **1.21.1** | [2c1e5b05fe39](https://github.com/golang/go/tree/2c1e5b05fe39fc5e6c730dd60e82946b8e67c6ba) | [go1.21.0 → go1.21.1](https://github.com/golang/go/compare/go1.21.0..go1.21.1) | Compiler, Types, Runtime, Linker |
| 2023-10-05 | **1.20.9** | [68f9a6e2addc](https://github.com/golang/go/tree/68f9a6e2addc828246992e66e79c6a51a32d1d71) | [go1.20.8 → go1.20.9](https://github.com/golang/go/compare/go1.20.8..go1.20.9) | Linker |
| 2023-10-05 | **1.21.2** | [26b5783b7237](https://github.com/golang/go/tree/26b5783b72376acd0386f78295e678b9a6bff30e) | [go1.21.1 → go1.21.2](https://github.com/golang/go/compare/go1.21.1..go1.21.2) | Compiler, Runtime, Linker |
| 2023-10-10 | **1.20.10** | [8042fd87f37a](https://github.com/golang/go/tree/8042fd87f37a725e34407994c9a11aaf95f5af45) | [go1.20.9 → go1.20.10](https://github.com/golang/go/compare/go1.20.9..go1.20.10) | Review diff |
| 2023-10-10 | **1.21.3** | [883f062fc0a0](https://github.com/golang/go/tree/883f062fc0a097bf561030ad453fd3e300896975) | [go1.21.2 → go1.21.3](https://github.com/golang/go/compare/go1.21.2..go1.21.3) | Review diff |
| 2023-11-07 | **1.20.11** | [1d0d4b149ce7](https://github.com/golang/go/tree/1d0d4b149ce71083ec474d0491851ab2d2dc695e) | [go1.20.10 → go1.20.11](https://github.com/golang/go/compare/go1.20.10..go1.20.11) | Linker |
| 2023-11-07 | **1.21.4** | [ed817f1c4055](https://github.com/golang/go/tree/ed817f1c4055a559a94afffecbb91c78e4f39942) | [go1.21.3 → go1.21.4](https://github.com/golang/go/compare/go1.21.3..go1.21.4) | Compiler, Types, Runtime, Linker |
| 2023-12-05 | **1.20.12** | [97c8ff8d5375](https://github.com/golang/go/tree/97c8ff8d53759e7a82b1862403df1694f2b6e073) | [go1.20.11 → go1.20.12](https://github.com/golang/go/compare/go1.20.11..go1.20.12) | Compiler |
| 2023-12-05 | **1.21.5** | [6018ad99a4a9](https://github.com/golang/go/tree/6018ad99a4a951581b2d846a8ccd6f1d4e74fd11) | [go1.21.4 → go1.21.5](https://github.com/golang/go/compare/go1.21.4..go1.21.5) | Compiler, Runtime |

## 2024

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2024-01-09 | **1.20.13** | [a95136a88cb8](https://github.com/golang/go/tree/a95136a88cb8a51ede3ec2cdca4cfa3962dcfacd) | [go1.20.12 → go1.20.13](https://github.com/golang/go/compare/go1.20.12..go1.20.13) | Runtime |
| 2024-01-09 | **1.21.6** | [cc85462b3d23](https://github.com/golang/go/tree/cc85462b3d23193e4861813ea85e254cfe372403) | [go1.21.5 → go1.21.6](https://github.com/golang/go/compare/go1.21.5..go1.21.6) | Compiler, Runtime |
| 2024-02-06 | **1.20.14** | [90a870f1dc49](https://github.com/golang/go/tree/90a870f1dc49bfcc6ffe95f80fbaf21875198e7a) | [go1.20.13 → go1.20.14](https://github.com/golang/go/compare/go1.20.13..go1.20.14) | Review diff |
| 2024-02-06 | **1.21.7** | [f29208030ab8](https://github.com/golang/go/tree/f29208030ab80769ce61dedb5a419821abf92113) | [go1.21.6 → go1.21.7](https://github.com/golang/go/compare/go1.21.6..go1.21.7) | Compiler, Runtime |
| 2024-02-06 | **1.22.0** | [a10e42f219ab](https://github.com/golang/go/tree/a10e42f219abb9c5bc4e7d86d9464700a42c7d57) | [go1.21.0 → go1.22.0](https://github.com/golang/go/compare/go1.21.0..go1.22.0) | [Release notes](https://go.dev/doc/go1.22) |
| 2024-03-05 | **1.21.8** | [63992defa823](https://github.com/golang/go/tree/63992defa823418e8ad91a39777cd671cff89894) | [go1.21.7 → go1.21.8](https://github.com/golang/go/compare/go1.21.7..go1.21.8) | Runtime |
| 2024-03-05 | **1.22.1** | [db6097f8cbac](https://github.com/golang/go/tree/db6097f8cbaceaed02051850d2411c88b763a0c3) | [go1.22.0 → go1.22.1](https://github.com/golang/go/compare/go1.22.0..go1.22.1) | Compiler, Types, Runtime |
| 2024-04-03 | **1.21.9** | [d8392e69973a](https://github.com/golang/go/tree/d8392e69973a64d96534d544d1f8ac2defc1bc64) | [go1.21.8 → go1.21.9](https://github.com/golang/go/compare/go1.21.8..go1.21.9) | Types, Linker |
| 2024-04-03 | **1.22.2** | [dddf0ae40fa0](https://github.com/golang/go/tree/dddf0ae40fa0c1223aba191d73a44425a08e1035) | [go1.22.1 → go1.22.2](https://github.com/golang/go/compare/go1.22.1..go1.22.2) | Compiler, Types, Runtime, Linker |
| 2024-05-07 | **1.21.10** | [752b009010df](https://github.com/golang/go/tree/752b009010df021c45f620e683ec062d22b552bf) | [go1.21.9 → go1.21.10](https://github.com/golang/go/compare/go1.21.9..go1.21.10) | Review diff |
| 2024-05-07 | **1.22.3** | [adbfb672ba48](https://github.com/golang/go/tree/adbfb672ba485630d75f8b5598228a63f4af08a4) | [go1.22.2 → go1.22.3](https://github.com/golang/go/compare/go1.22.2..go1.22.3) | Compiler, Runtime |
| 2024-06-04 | **1.21.11** | [48103d97a84d](https://github.com/golang/go/tree/48103d97a84d549b44bc4764df6958f73ba5ee02) | [go1.21.10 → go1.21.11](https://github.com/golang/go/compare/go1.21.10..go1.21.11) | Compiler, Runtime |
| 2024-06-04 | **1.22.4** | [ace5bb40d027](https://github.com/golang/go/tree/ace5bb40d027b718b67556afcd31bf54cff050ab) | [go1.22.3 → go1.22.4](https://github.com/golang/go/compare/go1.22.3..go1.22.4) | Compiler, Runtime, Linker |
| 2024-07-02 | **1.21.12** | [12e9b968bc88](https://github.com/golang/go/tree/12e9b968bc8890b072b98facbd079ca337bd33a0) | [go1.21.11 → go1.21.12](https://github.com/golang/go/compare/go1.21.11..go1.21.12) | Compiler, Runtime |
| 2024-07-02 | **1.22.5** | [8e1fdea8316d](https://github.com/golang/go/tree/8e1fdea8316d840fd07e9d6e026048e53290948b) | [go1.22.4 → go1.22.5](https://github.com/golang/go/compare/go1.22.4..go1.22.5) | Compiler, Types, Runtime, Linker |
| 2024-08-06 | **1.21.13** | [8bba868de983](https://github.com/golang/go/tree/8bba868de983dd7bf55fcd121495ba8d6e2734e7) | [go1.21.12 → go1.21.13](https://github.com/golang/go/compare/go1.21.12..go1.21.13) | Review diff |
| 2024-08-06 | **1.22.6** | [cb4eee693c38](https://github.com/golang/go/tree/cb4eee693c382bea4222f20837e26501d40ed892) | [go1.22.5 → go1.22.6](https://github.com/golang/go/compare/go1.22.5..go1.22.6) | Compiler, Types, Linker |
| 2024-08-13 | **1.23.0** | [6885bad7dd86](https://github.com/golang/go/tree/6885bad7dd86880be6929c02085e5c7a67ff2887) | [go1.22.0 → go1.23.0](https://github.com/golang/go/compare/go1.22.0..go1.23.0) | [Release notes](https://go.dev/doc/go1.23) |
| 2024-09-05 | **1.22.7** | [7529d09a1149](https://github.com/golang/go/tree/7529d09a11496a77ccbffe245607fbd256200991) | [go1.22.6 → go1.22.7](https://github.com/golang/go/compare/go1.22.6..go1.22.7) | Runtime |
| 2024-09-05 | **1.23.1** | [69234ded3061](https://github.com/golang/go/tree/69234ded30614a471c35cef5d87b0e0d3c136cd9) | [go1.23.0 → go1.23.1](https://github.com/golang/go/compare/go1.23.0..go1.23.1) | Compiler, Types, Runtime |
| 2024-10-01 | **1.22.8** | [aeccd613c896](https://github.com/golang/go/tree/aeccd613c896d39f582036aa52917c85ecf0b0c0) | [go1.22.7 → go1.22.8](https://github.com/golang/go/compare/go1.22.7..go1.22.8) | Review diff |
| 2024-10-01 | **1.23.2** | [ed07b321aef7](https://github.com/golang/go/tree/ed07b321aef7632f956ce991dd10fdd7e1abd827) | [go1.23.1 → go1.23.2](https://github.com/golang/go/compare/go1.23.1..go1.23.2) | Compiler, Runtime |
| 2024-11-06 | **1.22.9** | [8af39d30a4c4](https://github.com/golang/go/tree/8af39d30a4c4cf68d566345f26224c191960d9b0) | [go1.22.8 → go1.22.9](https://github.com/golang/go/compare/go1.22.8..go1.22.9) | Linker |
| 2024-11-06 | **1.23.3** | [c390a1c22e89](https://github.com/golang/go/tree/c390a1c22e8951263e6c01346a4281d604b25062) | [go1.23.2 → go1.23.3](https://github.com/golang/go/compare/go1.23.2..go1.23.3) | Runtime, Linker |
| 2024-12-03 | **1.22.10** | [8f3f22eef807](https://github.com/golang/go/tree/8f3f22eef807250155301822a8960afec160cc02) | [go1.22.9 → go1.22.10](https://github.com/golang/go/compare/go1.22.9..go1.22.10) | Runtime |
| 2024-12-03 | **1.23.4** | [194de8fbfaf4](https://github.com/golang/go/tree/194de8fbfaf4c3ed54e1a3c1b14fc67a830b8d95) | [go1.23.3 → go1.23.4](https://github.com/golang/go/compare/go1.23.3..go1.23.4) | Compiler, Runtime |

## 2025

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2025-01-16 | **1.22.11** | [f07288435495](https://github.com/golang/go/tree/f07288435495dccb05217b6012ecb2b7a5b521ab) | [go1.22.10 → go1.22.11](https://github.com/golang/go/compare/go1.22.10..go1.22.11) | Runtime |
| 2025-01-16 | **1.23.5** | [d04e3cbc9240](https://github.com/golang/go/tree/d04e3cbc9240e25de449dcae2ec33d03062f347b) | [go1.23.4 → go1.23.5](https://github.com/golang/go/compare/go1.23.4..go1.23.5) | Compiler, Runtime |
| 2025-02-04 | **1.22.12** | [5817e650946a](https://github.com/golang/go/tree/5817e650946aaa0ac28956de96b3f9aa1de4b299) | [go1.22.11 → go1.22.12](https://github.com/golang/go/compare/go1.22.11..go1.22.12) | Compiler |
| 2025-02-04 | **1.23.6** | [a991f9c34d45](https://github.com/golang/go/tree/a991f9c34d454d3d844f21dc08f2d05df35a8c60) | [go1.23.5 → go1.23.6](https://github.com/golang/go/compare/go1.23.5..go1.23.6) | Compiler |
| 2025-02-11 | **1.24.0** | [3901409b5d0f](https://github.com/golang/go/tree/3901409b5d0fb7c85a3e6730a59943cc93b2835c) | [go1.23.0 → go1.24.0](https://github.com/golang/go/compare/go1.23.0..go1.24.0) | [Release notes](https://go.dev/doc/go1.24) |
| 2025-03-04 | **1.23.7** | [c01c4d41d6b4](https://github.com/golang/go/tree/c01c4d41d6b49bc6317f8cfb3a33a92f25681b34) | [go1.23.6 → go1.23.7](https://github.com/golang/go/compare/go1.23.6..go1.23.7) | Compiler, Runtime |
| 2025-03-04 | **1.24.1** | [339c903a75c3](https://github.com/golang/go/tree/339c903a75c3fe936fb4ed6c355d15e6081d6af3) | [go1.24.0 → go1.24.1](https://github.com/golang/go/compare/go1.24.0..go1.24.1) | Compiler, Runtime |
| 2025-04-01 | **1.23.8** | [7a2cfb70b01f](https://github.com/golang/go/tree/7a2cfb70b01f069c2125adcf7126d7f3376cb8b7) | [go1.23.7 → go1.23.8](https://github.com/golang/go/compare/go1.23.7..go1.23.8) | Runtime |
| 2025-04-01 | **1.24.2** | [49860cf92a9a](https://github.com/golang/go/tree/49860cf92a9a3ba434d2bc393faaefabe48d181e) | [go1.24.1 → go1.24.2](https://github.com/golang/go/compare/go1.24.1..go1.24.2) | Compiler, Types, Runtime |
| 2025-05-06 | **1.23.9** | [f77084d15d53](https://github.com/golang/go/tree/f77084d15d53e6aa09d2e7f867e69cc9766da2c5) | [go1.23.8 → go1.23.9](https://github.com/golang/go/compare/go1.23.8..go1.23.9) | Runtime, Linker |
| 2025-05-06 | **1.24.3** | [34c8b14ca9f4](https://github.com/golang/go/tree/34c8b14ca9f4096383d658fbd748322a993a2bd2) | [go1.24.2 → go1.24.3](https://github.com/golang/go/compare/go1.24.2..go1.24.3) | Compiler, Runtime, Linker |
| 2025-06-05 | **1.23.10** | [d375ae50633c](https://github.com/golang/go/tree/d375ae50633cdf1cd8536f2a199c382f9053b638) | [go1.23.9 → go1.23.10](https://github.com/golang/go/compare/go1.23.9..go1.23.10) | Linker |
| 2025-06-05 | **1.24.4** | [6796ebb2cb66](https://github.com/golang/go/tree/6796ebb2cb66b316a07998cdcd69b1c486b8579e) | [go1.24.3 → go1.24.4](https://github.com/golang/go/compare/go1.24.3..go1.24.4) | Linker |
| 2025-07-08 | **1.23.11** | [0a75dd7c2dcf](https://github.com/golang/go/tree/0a75dd7c2dcf7057ef200290d8f5c4c1514dba80) | [go1.23.10 → go1.23.11](https://github.com/golang/go/compare/go1.23.10..go1.23.11) | Compiler, Runtime, Linker |
| 2025-07-08 | **1.24.5** | [9d828e80fa1f](https://github.com/golang/go/tree/9d828e80fa1f3cc52de60428cae446b35b576de8) | [go1.24.4 → go1.24.5](https://github.com/golang/go/compare/go1.24.4..go1.24.5) | Compiler, Runtime, Linker |
| 2025-08-06 | **1.23.12** | [dd8b7ad9268c](https://github.com/golang/go/tree/dd8b7ad9268c2fbde675132a41b4e4da02eef94d) | [go1.23.11 → go1.23.12](https://github.com/golang/go/compare/go1.23.11..go1.23.12) | Runtime |
| 2025-08-06 | **1.24.6** | [7f36edc26d4e](https://github.com/golang/go/tree/7f36edc26d4e3becb6d9c9008ff00f260bb19055) | [go1.24.5 → go1.24.6](https://github.com/golang/go/compare/go1.24.5..go1.24.6) | Runtime |
| 2025-08-12 | **1.25.0** | [6e676ab2b809](https://github.com/golang/go/tree/6e676ab2b809d46623acb5988248d95d1eb7939c) | [go1.24.0 → go1.25.0](https://github.com/golang/go/compare/go1.24.0..go1.25.0) | [Release notes](https://go.dev/doc/go1.25) |
| 2025-09-03 | **1.24.7** | [d41a8222133a](https://github.com/golang/go/tree/d41a8222133aabaf5527eab64586050a0fbb773b) | [go1.24.6 → go1.24.7](https://github.com/golang/go/compare/go1.24.6..go1.24.7) | Review diff |
| 2025-09-03 | **1.25.1** | [56ebf80e57db](https://github.com/golang/go/tree/56ebf80e57db9f61981fc0636fc6419dc6f68eda) | [go1.25.0 → go1.25.1](https://github.com/golang/go/compare/go1.25.0..go1.25.1) | Review diff |
| 2025-10-07 | **1.24.8** | [3a666bca00d7](https://github.com/golang/go/tree/3a666bca00d7fb30d55e252131ea2cf2006dc3a3) | [go1.24.7 → go1.24.8](https://github.com/golang/go/compare/go1.24.7..go1.24.8) | Compiler, Linker |
| 2025-10-07 | **1.25.2** | [bed6c81c2dce](https://github.com/golang/go/tree/bed6c81c2dceeb19c7f9e46fc173671abcda7cfd) | [go1.25.1 → go1.25.2](https://github.com/golang/go/compare/go1.25.1..go1.25.2) | Compiler, Runtime |
| 2025-10-13 | **1.24.9** | [8e10ef451a1b](https://github.com/golang/go/tree/8e10ef451a1b6a1e8861ced1154e1c3265bfa01b) | [go1.24.8 → go1.24.9](https://github.com/golang/go/compare/go1.24.8..go1.24.9) | Review diff |
| 2025-10-13 | **1.25.3** | [28622c19591d](https://github.com/golang/go/tree/28622c19591d95c9a83f706f2ed1b303d58da85f) | [go1.25.2 → go1.25.3](https://github.com/golang/go/compare/go1.25.2..go1.25.3) | Review diff |
| 2025-11-05 | **1.24.10** | [0259df17feb2](https://github.com/golang/go/tree/0259df17feb288f1e24517516939b67876c2627b) | [go1.24.9 → go1.24.10](https://github.com/golang/go/compare/go1.24.9..go1.24.10) | Review diff |
| 2025-11-05 | **1.25.4** | [f2cd93aa0505](https://github.com/golang/go/tree/f2cd93aa0505465c1d30201c806b6d4d3481c5fa) | [go1.25.3 → go1.25.4](https://github.com/golang/go/compare/go1.25.3..go1.25.4) | Compiler, Runtime |
| 2025-12-02 | **1.24.11** | [1296453960ba](https://github.com/golang/go/tree/1296453960bac0fb5675853c40e3747e5237e16e) | [go1.24.10 → go1.24.11](https://github.com/golang/go/compare/go1.24.10..go1.24.11) | Runtime |
| 2025-12-02 | **1.25.5** | [fefb02adf45c](https://github.com/golang/go/tree/fefb02adf45c4bcc879bd406a8d61f2a292c26a9) | [go1.25.4 → go1.25.5](https://github.com/golang/go/compare/go1.25.4..go1.25.5) | Review diff |

## 2026

| Go date | Gown number | Go source | Compare tags | First review |
|---|---|---|---|---|
| 2026-01-15 | **1.24.12** | [63a1b82d1e68](https://github.com/golang/go/tree/63a1b82d1e68ddd87652467303901593efe0ff11) | [go1.24.11 → go1.24.12](https://github.com/golang/go/compare/go1.24.11..go1.24.12) | Compiler, Runtime |
| 2026-01-15 | **1.25.6** | [69801b25b962](https://github.com/golang/go/tree/69801b25b9624c3a678ef87d30771861e7bba51f) | [go1.25.5 → go1.25.6](https://github.com/golang/go/compare/go1.25.5..go1.25.6) | Compiler, Runtime |
| 2026-02-04 | **1.24.13** | [96e4e2b1616c](https://github.com/golang/go/tree/96e4e2b1616c3c59577d48abcf2823bf1fdcd2e2) | [go1.24.12 → go1.24.13](https://github.com/golang/go/compare/go1.24.12..go1.24.13) | Review diff |
| 2026-02-04 | **1.25.7** | [eaf3bc799a22](https://github.com/golang/go/tree/eaf3bc799a221cc375f188e8699c9330c1caf40a) | [go1.25.6 → go1.25.7](https://github.com/golang/go/compare/go1.25.6..go1.25.7) | Compiler |
| 2026-02-10 | **1.26.0** | [d90b98e65320](https://github.com/golang/go/tree/d90b98e65320778f3b1f99a6951ab20f04d218b3) | [go1.25.0 → go1.26.0](https://github.com/golang/go/compare/go1.25.0..go1.26.0) | [Release notes](https://go.dev/doc/go1.26) |
| 2026-03-05 | **1.25.8** | [439ff996f0ee](https://github.com/golang/go/tree/439ff996f0ee506fc2eb84b7f11ffc360a6299f2) | [go1.25.7 → go1.25.8](https://github.com/golang/go/compare/go1.25.7..go1.25.8) | Compiler |
| 2026-03-05 | **1.26.1** | [e87b10ea2a2c](https://github.com/golang/go/tree/e87b10ea2a2c6c65b80c4374af42b9c02ac9fb20) | [go1.26.0 → go1.26.1](https://github.com/golang/go/compare/go1.26.0..go1.26.1) | Compiler |
| 2026-04-07 | **1.25.9** | [7076e01d9d45](https://github.com/golang/go/tree/7076e01d9d450bae9f25be76f45d58cc52e2aad2) | [go1.25.8 → go1.25.9](https://github.com/golang/go/compare/go1.25.8..go1.25.9) | Compiler, Runtime |
| 2026-04-07 | **1.26.2** | [9c8bf0e72a6f](https://github.com/golang/go/tree/9c8bf0e72a6fb3b415b591b124b59fbb7cf92252) | [go1.26.1 → go1.26.2](https://github.com/golang/go/compare/go1.26.1..go1.26.2) | Compiler, Runtime, Linker |
| 2026-05-07 | **1.25.10** | [5053df5b6ff0](https://github.com/golang/go/tree/5053df5b6ff006dfc96df442fddddee49f5250eb) | [go1.25.9 → go1.25.10](https://github.com/golang/go/compare/go1.25.9..go1.25.10) | Compiler, Types, Runtime, Linker |
| 2026-05-07 | **1.26.3** | [2dc996f71b0e](https://github.com/golang/go/tree/2dc996f71b0ebafb77e64433e58333e049488a3c) | [go1.26.2 → go1.26.3](https://github.com/golang/go/compare/go1.26.2..go1.26.3) | Compiler, Types, Runtime, Linker |
| 2026-06-02 | **1.25.11** | [d563bc4ba330](https://github.com/golang/go/tree/d563bc4ba3301156c1e6b115a89c659b00d71fe7) | [go1.25.10 → go1.25.11](https://github.com/golang/go/compare/go1.25.10..go1.25.11) | Compiler, Runtime |
| 2026-06-02 | **1.26.4** | [a9ce111d5805](https://github.com/golang/go/tree/a9ce111d580581fb925ae88f125c69b7d93504ea) | [go1.26.3 → go1.26.4](https://github.com/golang/go/compare/go1.26.3..go1.26.4) | Compiler, Runtime |
| 2026-07-07 | **1.25.12** | [d80d9a98f7e3](https://github.com/golang/go/tree/d80d9a98f7e3a8f9b3a82d2c6079f84eb1101d46) | [go1.25.11 → go1.25.12](https://github.com/golang/go/compare/go1.25.11..go1.25.12) | Compiler |
| 2026-07-07 | **1.26.5** | [c19862e5f841](https://github.com/golang/go/tree/c19862e5f8415b4f24b189d065ed739517c548ba) | [go1.26.4 → go1.26.5](https://github.com/golang/go/compare/go1.26.4..go1.26.5) | Compiler, Runtime |
| 2026-08-13 | **1.25.13** | [f893f2702891](https://github.com/golang/go/tree/f893f2702891503a0c7ff615af3abb5efc1c480d) | [go1.25.12 → go1.25.13](https://github.com/golang/go/compare/go1.25.12..go1.25.13) | Compiler, Runtime |
| 2026-08-13 | **1.26.6** | [1ea5a71ad8ce](https://github.com/golang/go/tree/1ea5a71ad8ceb7b9f16b4b6f8ea4739a4327dd6e) | [go1.26.5 → go1.26.6](https://github.com/golang/go/compare/go1.26.5..go1.26.6) | Compiler, Runtime, Linker |
| 2026-08-19 | **1.25.14** | [08118a942518](https://github.com/golang/go/tree/08118a942518cc18db507ec182acffe7364a92a3) | [go1.25.13 → go1.25.14](https://github.com/golang/go/compare/go1.25.13..go1.25.14) | Review diff |
| 2026-08-19 | **1.26.7** | [e3336a22ad3f](https://github.com/golang/go/tree/e3336a22ad3f0a90bd252c95d8b5544e02674205) | [go1.26.6 → go1.26.7](https://github.com/golang/go/compare/go1.26.6..go1.26.7) | Review diff |
| 2026-08-19 | **1.27.0** | [8af21751f066](https://github.com/golang/go/tree/8af21751f066eced273ca3ce49506b366847c623) | [go1.26.0 → go1.27.0](https://github.com/golang/go/compare/go1.26.0..go1.27.0) | [Release notes](https://go.dev/doc/go1.27) |
| 2026-09-01 | **1.26.8** | [c293dd49cbe2](https://github.com/golang/go/tree/c293dd49cbe25e1fe8d97d94a5cb618e7b6d831e) | [go1.26.7 → go1.26.8](https://github.com/golang/go/compare/go1.26.7..go1.26.8) | Compiler, Runtime |
| 2026-09-01 | **1.27.1** | [862c888e612a](https://github.com/golang/go/tree/862c888e612ac346c7c4d99c9392bdfd265f33b0) | [go1.27.0 → go1.27.1](https://github.com/golang/go/compare/go1.27.0..go1.27.1) | Compiler, Runtime |
| 2026-10-08 | **1.26.9** | [2ae494ef9fb9](https://github.com/golang/go/tree/2ae494ef9fb90e0da0073c31800ba38870249994) | [go1.26.8 → go1.26.9](https://github.com/golang/go/compare/go1.26.8..go1.26.9) | Compiler, Runtime, Linker |
| 2026-10-08 | **1.27.2** | [022c8636110e](https://github.com/golang/go/tree/022c8636110ebac86a9b88724cda168ed713c21f) | [go1.27.1 → go1.27.2](https://github.com/golang/go/compare/go1.27.1..go1.27.2) | Compiler, Runtime, Linker |
| 2026-10-19 | **1.26.10** | [4e8c85f5319d](https://github.com/golang/go/tree/4e8c85f5319d999bfd7617fdc191631e5634e3c5) | [go1.26.9 → go1.26.10](https://github.com/golang/go/compare/go1.26.9..go1.26.10) | Review diff |
| 2026-10-19 | **1.27.3** | [2aae1000ea1d](https://github.com/golang/go/tree/2aae1000ea1d4b28923b96db28acf4e3b99d6aff) | [go1.27.2 → go1.27.3](https://github.com/golang/go/compare/go1.27.2..go1.27.3) | Library review |
| 2026-11-10 | **1.26.11** | [26b4433366fc](https://github.com/golang/go/tree/26b4433366fce47e480679e0b5a30222b63996e0) | [go1.26.10 → go1.26.11](https://github.com/golang/go/compare/go1.26.10..go1.26.11) | Compiler, Runtime, Linker |
| 2026-11-10 | **1.27.4** | [7b2881024c95](https://github.com/golang/go/tree/7b2881024c95a11ddb86663a616340aa3a88b67f) | [go1.27.3 → go1.27.4](https://github.com/golang/go/compare/go1.27.3..go1.27.4) | Compiler, Runtime, Linker |
| 2026-12-08 | **1.26.12** | [2bab7dd73239](https://github.com/golang/go/tree/2bab7dd73239631ce4e03c3bc847163ac9c931e9) | [go1.26.11 → go1.26.12](https://github.com/golang/go/compare/go1.26.11..go1.26.12) | Compiler, Runtime |
| 2026-12-08 | **1.27.5** | [f5502b774a97](https://github.com/golang/go/tree/f5502b774a978526436e7e00b1ddcdd37467d183) | [go1.27.4 → go1.27.5](https://github.com/golang/go/compare/go1.27.4..go1.27.5) | Compiler, Runtime |
