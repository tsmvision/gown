# Gown

[Gown language manual · HTML](docs/gown-one-page.html) · [Markdown](docs/gown-one-page.md) · [개발 환경](CONTRIBUTING.md) · [에이전트 8개](AGENTS.md)

Go처럼 함수를 쓰고, 값을 바꿀 권한은 `&mut`로 건넨다. Gown은 GC 없이 네이티브 코드를 만드는 시스템 프로그래밍 언어를 목표로 한다. 컴파일러는 Rust로 작성했고 자체 대여 검사와 LLVM IR 생성을 거쳐 Clang으로 실행 파일을 만든다.

**0.1.0 부트스트랩**에서 실행 가능한 프로그램이다. `next`는 작은 정수를 값으로 받는다. 원본을 변경하는 `bump`에만 쓰기 권한을 명시한다.

```gown
package main

func next(n int) int {
	return n + 1
}

func bump(n &mut int) {
	*n = next(*n)
}

func main() {
	n := 41
	bump(&mut n)
	println(n)
}
```

[대여 예제](examples/borrowing.gown)에서 `r := &a`는 읽기 전용이다. `*r`을 마지막으로 읽은 뒤 `p := &mut a`로 빌리면 `*p = 20`처럼 원본을 바꿀 수 있다.

## 첫 실행

Rust와 Cargo 1.68 이상, Make, LLVM의 `ptr` 문법을 읽을 수 있는 Clang과 호스트 링커를 준비한다. 아래 명령은 프로젝트 루트에서 실행한다. [개발 환경](CONTRIBUTING.md)에 전체 검증 의존성과 경로 설정이 있다.

```sh
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
make build
./target/debug/gown run examples/hello.gown
make demo
```

첫 프로그램은 `Hello, Gown!`을 출력한다. `make demo`는 [counter.gown](examples/counter.gown)을 실행해 `40`과 `42`를 한 줄씩 출력한다. 위의 짧은 예제는 `42`만 출력한다.

## 지금 할 수 있는 일

| 영역 | 현재 지원 | 다음 설계 |
|---|---|---|
| 언어 | 단일 파일, `package main`, 함수, `int`, 덧셈·뺄셈·곱셈, `println` | 구조체, 메서드, 분기·반복, 패키지 |
| 메모리 | 정수 복사, 공유·배타 대여, 직선 코드의 마지막 사용 검사 | 비복사 값 이동, 반환 수명, 자동 해제, `defer` |
| 실행 | 호스트 LLVM IR, Clang 빌드, C 표준 출력 | 사용자 C ABI, 힙 없는 타깃, 라이브러리 계층 |

Go의 네이밍과 호출 관례를 따른다. Go 패키지를 직접 가져오거나 Go 런타임을 연결하는 기능은 없다. 속도와 메모리 안전성의 장기 목표는 [로드맵](docs/roadmap.md)에 따로 기록한다.

## 무엇을 읽을까

| 하고 싶은 일 | 문서와 코드 |
|---|---|
| 프로그램을 작성하고 오류를 고치기 | [현재 언어 명세](docs/language.md) · [진단별 수정법](docs/diagnostics.md) · [예제](examples/) |
| 컴파일러를 빌드하거나 수정하기 | [기여 가이드와 CLI](CONTRIBUTING.md) · [컴파일러 구조와 MIR](docs/architecture.md) · [대여 검사](docs/memory-model.md) |
| 표준 패키지와 시스템 기능 설계하기 | [Go식 API](docs/go-api.ko.md) · [런타임](docs/runtime.md) · [플랫폼과 ABI](docs/platform-abi.md) |
| 변경을 검증하기 | [테스트와 성능 측정](docs/testing.md) · [설계 사례 25개](tests/contracts/go-api.json) |
| 작업을 이어받거나 나누기 | [인계 문서](CONTEXT.md) · [에이전트 8개와 운영법](AGENTS.md) · [단계별 계획](docs/roadmap.md) |

`make verify`는 언어 테스트, 네이티브 실행, 문서와 설계 데이터, Rust 형식과 정적 검사를 확인한다. `make platform`은 별도의 도구 체인 실험이다.
