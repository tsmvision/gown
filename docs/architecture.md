# 컴파일러 구조와 MIR

[CLI](../cmd/gown/src/main.rs)는 파일과 프로세스를 다루고, [gownc](../compiler/gownc/src/lib.rs)는 소스 문자열을 검사하거나 LLVM IR 문자열로 변환한다. Rust는 컴파일러의 구현 언어다. Gown 원문에서 직접 MIR와 LLVM IR을 만들며 중간에 Rust 소스를 생성하지 않는다.

## 한 파일의 처리 경로

```mermaid
flowchart TD
    CLI["gown CLI · UTF-8 입력"] --> Lex["frontend / lexer"]
    Lex --> Parse["frontend / AST"]
    Parse --> Sema["sema / 서명과 본문 검사"]
    Sema --> MIR["mir / 타입과 위치를 가진 명령"]
    MIR --> Borrow["borrowck / 함수별 대여 검사"]
    Borrow --> Check["check 완료"]
    Borrow --> LLVM["llvm / 텍스트 IR"]
    LLVM --> Emit["emit-llvm 출력"]
    LLVM --> Clang["Clang -O2 및 호스트 링커"]
    Clang --> Build["build / 새 실행 파일"]
    Clang --> Run["run / 임시 실행"]
```

공개 함수 `check(&str)`와 `emit_llvm(&str)`은 모두 비공개 함수 `checked`를 호출한다. `checked`는 모든 함수의 MIR을 생성하고 각 함수에 대해 대여 검사를 마쳐야 반환한다. 오류가 발생하면 `Diagnostic` 한 건을 반환하며 아직 IR 문자열을 만들지 않는다.

| 단계 | 입력에서 출력까지 | 반드시 보존할 사실 |
|---|---|---|
| [lexer](../compiler/gownc/src/frontend/lexer.rs) | `&str` → `Vec<Token>` | UTF-8 바이트 위치, 세미콜론 삽입, 정수 범위와 문자열 내용 |
| [parser](../compiler/gownc/src/frontend/mod.rs) | 토큰 → `frontend::Module` | 인자 순서, 직접 접근과 역참조, 명시적 `&mut`, 연산 결합 순서 |
| [sema](../compiler/gownc/src/sema/mod.rs) | AST → `Vec<mir::Function>` | 전체 서명을 먼저 수집하고 함수별 지역 이름, 결과 타입, 읽기·쓰기 권한과 반환 경로 확인 |
| [borrowck](../compiler/gownc/src/borrowck/mod.rs) | `&mir::Function` → 성공 또는 오류 | 모든 명령의 접근 순서와 마지막 사용, 한 호출의 인자 간 충돌 |
| [llvm](../compiler/gownc/src/llvm/mod.rs) | 검사된 함수 목록 → `String` | 주소, 정수 폭, 호출 대상, 반환, 문자열 바이트 |
| [CLI](../cmd/gown/src/main.rs) | IR → 출력 또는 실행 | 컴파일 실패 전달, 임시 파일 정리, 기존 산출물 보호 |

`++`와 `--`는 파서에서 읽기·산술·대입에 해당하는 AST로 풀린다. `println`은 의미 분석에서 출력 명령으로 변환하는 내장 호출이다. 자동 대여는 `sema::Builder::call`에서 대상 함수의 서명을 보고 정한다.

## MIR 자료구조

[mir/mod.rs](../compiler/gownc/src/mir/mod.rs)의 MIR은 레이블이 있는 함수별 명령열이다. `Function::successors`가 분기, 반복, 반환 경로를 계산한다. 각 `Function`에 이름, 반환 타입, 매개변수 수, `locals`와 `code`가 있다. `locals`의 앞 `params`개가 매개변수다. 각 명령은 원문 위치 `at`와 동작 `op`를 갖는다.

- `Slot`은 지역 변수 테이블의 인덱스다. `Ty`가 값 타입과 구조체 번호 또는 배열 길이를 기록한다. `Mode`는 값, 공유, 배타 권한을 구분한다. `Place`는 슬롯에 선택적인 필드 번호나 인덱스를 더한다. `Unit`은 결과가 없는 함수를 나타낸다.
- `Temp`는 계산 결과의 번호다. 정수와 논리값은 `i64`, 구조체와 고정 배열은 `[N x i64]`이며 한 번 정의한 결과만 참조한다. `Operand`는 정수 리터럴 또는 이미 계산한 `Temp`다.
- `Slot`과 `Temp`는 둘 다 Rust의 `usize` 별칭이다. 이름만으로는 두 번호 공간을 혼동한 오류를 타입 검사에서 걸러낼 수 없으므로 생성과 사용 순서를 함께 검토한다.

| 명령 | 의미 | 소비 시 주의점 |
|---|---|---|
| `Load(t, s)` | `s`를 통해 값을 읽어 `t`에 둔다. | 참조 슬롯은 원본을 읽는다. |
| `Store(s, x)` | `s`를 통해 `x`를 쓴다. | 공유 참조를 통한 쓰기는 의미 분석에서 이미 거부해야 한다. |
| `Bind(dst, src)` | 새 지역 참조를 저장 위치에 연결한다. | 권한은 `dst`의 `Mode`에서 얻는다. |
| `Compute(t, op, a, b)` | 두 피연산자를 계산한다. | 산술 또는 비교 연산을 수행한다. |
| `Call(dst, name, args)` | 함수 이름과 인자 목록으로 호출한다. | `Value`는 계산된 값, `Borrow(place, write)`는 호출 기간 접근이다. 결과가 있으면 `dst`가 있다. |
| `Zero(slot)`, `Bounds(index, n)` | 초기화하거나 동적 인덱스를 검사한다. | 부호 없는 비교로 음수도 거부한다. |
| `Label`, `Jump`, `Branch` | 기본 블록을 구분하고 분기한다. | `continue`는 갱신, `break`는 반복 종료를 향한다. |
| `Print(x)`, `Text(s)` | 정수 또는 문자열을 한 줄 출력한다. | 형식 문자열과 사용자 문자열을 분리한다. |
| `Return(x)` | 결과 유무에 맞게 함수를 끝낸다. | 결과가 없는 함수는 필요할 때 마지막 명령을 합성한다. |

### counter.gown 추적

[예제](../examples/counter.gown)의 `main`은 `n`, `v`, `p` 순서로 세 슬롯을 가진다. 다음은 이해를 돕기 위해 슬롯 번호를 이름으로 표시한 MIR이다. CLI에 MIR 출력 옵션은 아직 없다.

```text
Store(n, 40)
Bind(v, n)
Load(t0, v)
Print(t0)
Call(None, bump, [Borrow(n, true)])
Bind(p, n)
Call(None, bump, [Borrow(p, true)])
Load(t1, n)
Print(t1)
Return(None)
```

`v`의 마지막 접근은 `Load`이고 `Print`는 임시 값만 읽는다. 두 번의 `bump`는 모두 `n`의 주소를 받는다. 각 호출은 `*n`을 읽어 `next`에 값으로 전달한 뒤 그 결과를 같은 주소에 쓴다. 마지막 `println(n)`은 `p`의 마지막 사용 뒤에 원본을 읽는다.

```sh
make build
./target/debug/gown emit-llvm examples/counter.gown
```

호스트 백엔드는 `main`의 `n`에 `alloca i64, align 8`을 하나 만들고, 두 `Bind`는 주소 테이블을 갱신한다. `@gown.bump`에 `ptr %s0`를 두 번 전달하고 `bump` 안의 `@gown.next`에는 `i64`를 전달한다. [대여 예제](../examples/borrowing.gown)의 `read(a)`는 공유 대여이므로 `ptr`를 전달한다. 대여 권한은 검사 단계에서 구분하고, LLVM에는 근거 없는 별칭 최적화 속성을 붙이지 않는다.

## 새 기능이 넘어야 할 경계

| 바뀌는 동작 | 먼저 합의할 표현 | 후속 검증 |
|---|---|---|
| 다단계 필드 | 중첩 구조체와 부분 이동 경로 | `TwoFields` 허용과 `TwoMutable` 거부 |
| 소유권 합류 | 분기와 반복에서 초기화 상태의 교집합 | 분기 한쪽의 이동과 반복을 넘는 대여 |
| 소유 자원 | 이동·정리 명령, 초기화 상태, 정상·오류 종료 경로별 정리 순서 | 이동한 값 사용 거부, 경로마다 정확한 해제 횟수 |
| 제네릭 | 타입 매개변수와 제약, 구체화할 서명, 인스턴스 식별자 | 같은 인스턴스의 중복 생성 방지와 권한 일치 |
| 외부 ABI | 타깃별 레이아웃, 공개 심벌, 호출 규약 | 양방향 C 호출과 정렬 검증 |

공용 표현 변경 시 [역할 ①](../AGENTS.md)이 생산자 ③과 소비자 ④·⑤를 조율한다. 현재 구조를 확장할 때도 언어가 결정할 권한·수명·정리 순서는 MIR 단계에서 명시한다. 일반적인 인라이닝, 레지스터 할당, 벡터화와 CPU별 기계어 선택은 LLVM에 맡긴다.
