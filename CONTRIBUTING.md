# 개발 환경과 기여 절차

## 도구 준비

| 용도 | 필요한 도구 |
|---|---|
| CLI와 컴파일러 | Rust 2021, Cargo 및 rustc 1.68 이상. 두 패키지는 [워크스페이스](Cargo.toml)에 포함되며 외부 크레이트 의존성이 없다. |
| 네이티브 실행 | opaque pointer인 `ptr`를 처리하는 Clang, 호스트 시스템 링커와 C 런타임 |
| 전체 검사 | Make, Python 3.11 이상(표준 라이브러리 `tomllib` 포함), rustfmt, Clippy |
| 플랫폼 실험 | 위 Clang의 C 컴파일 기능과 Thumb 타깃. [실험 범위](docs/platform-abi.md)를 확인한다. |

모든 명령은 프로젝트 루트에서 실행한다. 임시 파일과 캐시를 프로젝트 안에 둘 때는 같은 셸에서 아래 설정을 먼저 적용한다. `target/`은 재생성 가능한 산출물 폴더다.

```sh
mkdir -p target/tmp target/cargo-home target/clang-cache
export TMPDIR="$PWD/target/tmp" TMP="$PWD/target/tmp" TEMP="$PWD/target/tmp"
export CARGO_HOME="$PWD/target/cargo-home"
export CLANG_MODULE_CACHE_PATH="$PWD/target/clang-cache"

rustc --version
cargo --version
clang --version
python3 --version
make verify
```

`GOWN_CLANG`은 실행 파일 한 개의 이름 또는 경로다. 플래그를 한 문자열에 섞지 않는다. Make 변수는 예를 들어 `make contracts PYTHON=python3.12`처럼 바꾼다. 기본 출력 위치를 전제로 하므로 Cargo의 타깃 경로를 바꾼 환경에서는 `GOWN`도 그에 맞게 지정한다.

## CLI

`make build`는 디버그용 `target/debug/gown`을, `make release`는 `target/release/gown`을 만든다. 두 경우 모두 생성된 Gown 프로그램의 빌드 옵션은 현재 `-O2`다. `make release`는 컴파일러 자체의 빌드 모드를 바꾼다.

```sh
make build
GOWN=./target/debug/gown
"$GOWN" --version
"$GOWN" check examples/arithmetic.gown
"$GOWN" emit-llvm examples/arithmetic.gown
"$GOWN" run examples/arithmetic.gown
```

`check`는 성공 시 출력 없이 종료한다. `emit-llvm`은 LLVM 텍스트를 표준 출력에 쓴다. 두 명령에는 Clang 실행이 필요 없다. `run`은 임시 디렉터리에서 빌드와 실행을 마친 뒤 정리한다. 위 산술 예제는 `42`와 `14`를 차례로 출력한다.

실행 파일을 보존하려면 다음 명령을 사용한다. 출력 경로는 새 이름이어야 한다.

```sh
mkdir -p build
./target/debug/gown build examples/hello.gown -o build/hello-demo
./build/hello-demo
```

`-o`를 생략하면 `build/입력파일명`에서 마지막 확장자를 뺀 경로를 쓴다. 예를 들어 `examples/hello.gown`이면 `build/hello`다. 명시한 경로의 부모 폴더는 미리 만든다. 기존 파일과 심볼릭 링크는 덮어쓰지 않는다. 빌드 성공 시 경로가 출력된다.

`--help`로 현재 지원 명령을 확인한다. CLI 오류는 표준 오류와 종료 코드 1로 보고한다. `run`으로 실행된 프로그램이 정상 종료하면 해당 종료 코드를 전달한다. 파일을 열지 못하거나 Clang이 실패하면 언어 진단 번호가 없을 수 있다.

## 변경 한 건을 완성하는 순서

1. **재현한다.** 관련 예제를 선택하고 `check`, `emit-llvm`, `run` 중 처음 어긋나는 단계를 찾는다. [진단 표](docs/diagnostics.md)에서 코드와 위치를 확인한다.
2. **기대값을 기록한다.** 문법·타입·대여 규칙은 [Rust 통합 테스트](compiler/gownc/tests/language.rs)에 최소 입력으로 추가한다. 실제 CLI에 영향을 주면 [실행 테스트](tests/smoke.py)의 목록에도 등록한다.
3. **필요한 계층을 수정한다.** [구조 문서](docs/architecture.md)의 경계를 따르고 공용 타입을 바꾸면 모든 소비자를 확인한다. Rust 형식은 `cargo fmt --all`, Gown 들여쓰기는 탭을 쓴다.
4. **문서와 검증을 맞춘다.** 현재 동작은 [언어 명세](docs/language.md), 미구현 기능은 [로드맵](docs/roadmap.md)에 쓴다. `make verify`와 변경 범위에 맞는 [추가 검사](docs/testing.md)를 실행한다.
5. **결과를 전달한다.** 변경 전후 예제, 실행한 명령과 결과, 확인하지 못한 환경, 호환성 및 비용 변화만 간결히 기록한다.

## 자주 막히는 지점

| 현상 | 먼저 확인할 것 |
|---|---|
| `failed to start Clang` | `clang --version`과 `GOWN_CLANG`을 확인한다. IR 출력까지 정상인지 분리해서 검사한다. |
| `ptr`를 해석하지 못함 | 선택한 Clang이 opaque pointer IR을 받는지 확인한다. |
| `choose a fresh -o path` | 출력의 상위 폴더와 권한을 확인하고 새 이름을 쓴다. |
| `tomllib`를 찾을 수 없음 | Make에 Python 3.11 이상 경로를 전달한다. |
| `fmt` 또는 `clippy` 명령이 없음 | 해당 Rust 툴체인의 구성 요소를 확인한다. `make test smoke contracts`로 나머지를 따로 검증할 수 있다. |
| `package sample`에서 오류 발생 | API 설계용 예제는 현재 단일 파일 실행기의 입력으로 쓸 수 없다. 실행 예제는 [examples](examples/)에서 고른다. |
