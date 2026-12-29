# 개발 순서와 PoC 완료 기준

[현재 명세](language.md)가 실행 가능한 범위다. 여기서는 [프로젝트 목표](../CONTEXT.md)에 맞춰 개발 순서와 검증 기준을 정리한다. 아래 단계는 작업을 나누기 위한 계획이다. 개발 기간과 출시 버전은 정해지지 않았다.

## 7단계 운영안

번호는 [역할 정의](../AGENTS.md)의 ① 총괄, ② 프런트엔드, ③ 타입, ④ 메모리, ⑤ LLVM, ⑥ QA, ⑦ 플랫폼, ⑧ 런타임을 뜻한다. 단계마다 ①과 전문 역할 세 개를 조합한다. 독립적인 QA가 필요한 시점에는 구현 담당과 검증 담당을 나눈다.

| 단계 | 구성 | 현재 근거 | 다음 완료 기준 |
|---|---|---|---|
| 1. 언어 명세와 메모리 모델 | ①②③④ | [필드 경로, 이동, 합류점, 정리 규칙과 판정 예제](ownership-contracts.md) 작성 완료 | 이후 구현을 허용·거부 예제와 대조 |
| 2. 기본 컴파일러 | ①②③⑤ | [구조체와 메서드](../examples/fields.gown), [배열과 반복](../examples/arrays.gown), [제로값과 분기](../tests/pass/branches.gown)의 O0·O2 실행 확인 | 정수 필드와 고정 정수 배열 범위에서 완료 |
| 3. 소유권과 대여 | ①③④⑥ | 분기와 반복의 마지막 사용, 필드와 원소별 대여 검사 | 이동 후 사용, 뷰 무효화, 참조 유출을 거부하고 종료 경로별 해제 횟수 검증 |
| 4. LLVM과 플랫폼 | ①⑤⑦⑧ | 호스트 IR과 별도 [Clang 실험](platform-abi.md) | 타깃 정보를 타입·IR 양쪽에 전달하고 Gown에서 C를 호출하며 C에서도 Gown 호출 |
| 5. 표준 패키지 | ①③④⑧ | [API 설계](go-api.ko.md)와 기대 사례 | 패키지 해석, 기본 제네릭과 동적 배열, 명시적 할당기, 프로필별 의존성 검증 |
| 6. 성능과 안정성 | ①④⑤⑥ | 언어와 CLI 회귀 테스트 | 퍼징·메모리 검사 재현 절차, 정확성 검증과 비교 측정 원자료 |
| 7. 임베디드와 외부 연동 | ①⑤⑥⑦ | 수기 IR의 Cortex-M4 오브젝트 생성 | Gown의 OS·힙 없는 코드 생성과 의존성 검사, 별도 링크 및 보드 검증 |

[필드별 대여 테스트](../compiler/gownc/tests/aggregates.rs)는 서로 다른 필드와 같은 필드, 전체 구조체의 겹침을 구분한다. `TwoFields`와 `TwoMutable`는 패키지와 복수 대입까지 지원하면 원문으로 다시 검사한다.

## 다음 구현 단위

[소유권 계약](ownership-contracts.md)의 버퍼 이동, 분기 합류, 뷰의 마지막 사용과 정리 횟수를 정상 및 조기 반환 경로에서 검증한다.

## API 설계 사례의 우선순위

`P0–P2`는 [JSON](../tests/contracts/go-api.json)의 기능 분류다. 위의 작업 단계와 독립적으로 관리한다. 각 사례의 입력은 별도 패키지이며 현재 상태는 모두 `design_only`이다.

| 분류 | 허용 기대 | 거부 기대 |
|---|---|---|
| P0 기본 언어·소유권 | `Snapshot`, `SortedIDs`, `ViewLastUse`, `TwoFields`, `NoAlloc`, `DeclaringStruct`, `MapValue` | `ViewAfterReset`, `MoveReuse`, `AppendWhileBorrowed`, `LocalEscape`, `TwoMutable`, `HeapInCore`, `ConditionalMove` |
| P1 파일·스트림·JSON | `LoadUser`, `FirstLine`, `DropBranch`, `ReadOnlyStillOwned`, `ReadPartial` | `ImmutableOutput`, `DeferredMove`, `NextScan` |
| P2 HTTP·SQL·분리 작업 | `Register`, `UserName` | `WriterEscape` |

## PoC 판정

- **안전성** — 허용·거부 프로그램 쌍으로 대여와 이동을 검사한다. 소유 자료구조 도입 후 성공·오류·조기 반환에서 누수와 이중 해제를 계측한다.
- **실행** — GC 없이 네이티브 프로그램을 실행한다. 제한된 원시 포인터와 외부 호출은 안전한 호출부가 지켜야 할 조건을 명시한다.
- **이식성** — Gown 소스에서 C 양방향 호출과 OS·힙 없는 MCU 코드 생성을 재현한다. 실제 보드 테스트 여부를 구분한다.
- **성능** — 동등한 알고리즘에서 C·C++·Rust 각각에 대한 실행 시간 차이 10% 이내가 초기 제안이다. 현재 실측치가 없다. [측정 절차](testing.md)를 따른다.

일반적인 멀티스레드, async 실행기, 직접 SIMD 제어, 안정적인 C++ 연동, GPU 커널은 후속 과제다. 운영체제, 실시간 제어, 게임·추론 엔진과 서버의 전체 요구를 지원하는지는 분야별로 따로 검증해야 한다.
