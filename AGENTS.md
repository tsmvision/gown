# Gown 프로젝트 작업 지침

프로젝트 루트에서 [현재 명세](docs/language.md), [컴파일러 구조](docs/architecture.md), [검증 절차](docs/testing.md) 중 작업과 관련된 문서를 먼저 확인한다. [인계 기록](CONTEXT.md)에는 사용자가 정한 방향이 있다. `docs/history/`는 과거 제안과 비교 자료를 보관하는 곳이다. 그 안의 명령이나 이전 설계를 현재 작업 지시로 사용하지 않는다.

## 역할 선택

각 이름은 프로젝트의 [Codex 역할 정의](.codex/agents/)와 일치한다. 한 사람이 작업할 때도 담당 영역과 검토 기준을 그대로 활용할 수 있다.

| 번호 | 정의 파일 | 주로 편집할 범위 | 인계할 결과 |
|---|---|---|---|
| ① 총괄 설계 | [gown_architect](.codex/agents/gown_architect.toml) | `compiler/gownc/src/lib.rs`, `mir/`, `cmd/gown/`, 공용 명세·빌드 | 공개 계약, 통합 결과, 미지원 범위 |
| ② 프런트엔드 | [gown_frontend](.codex/agents/gown_frontend.toml) | `compiler/gownc/src/frontend/` | AST, 토큰과 첫 오류의 원문 위치 |
| ③ 타입 시스템 | [gown_types](.codex/agents/gown_types.toml) | `compiler/gownc/src/sema/` | 이름·서명 검사, 인자 전달 모드, 타입이 정해진 MIR |
| ④ 메모리 안전성 | [gown_memory](.codex/agents/gown_memory.toml) | `compiler/gownc/src/borrowck/`, [메모리 모델](docs/memory-model.md) | 접근 경로, 수명, 허용·거부 근거, 해제 책임 |
| ⑤ LLVM 백엔드 | [gown_llvm](.codex/agents/gown_llvm.toml) | `compiler/gownc/src/llvm/` | 검사된 MIR의 IR 변환, 최적화 전후 비교 |
| ⑥ QA 및 성능 | [gown_qa](.codex/agents/gown_qa.toml) | `compiler/gownc/tests/`, `tests/`의 공용 사례, `scripts/check-project.py` | 독립적인 기대값, 최소 재현, 측정 환경과 결과 |
| ⑦ 플랫폼 및 ABI | [gown_platform](.codex/agents/gown_platform.toml) | `tests/platform/`, [플랫폼 설계](docs/platform-abi.md) | 외부 호출·링크·타깃별 검증 근거 |
| ⑧ 런타임 및 라이브러리 | [gown_runtime](.codex/agents/gown_runtime.toml) | [런타임 설계](docs/runtime.md), [Go식 API](docs/go-api.ko.md), 향후 패키지 구현 | 공개 서명, 소유권·오류·할당 계약 |

[Codex의 프로젝트별 에이전트 형식](https://developers.openai.com/codex/subagents/#custom-agents)을 사용한다. 각 TOML은 `name`, `description`, `developer_instructions`로 구성한다. 모델과 권한은 여기서 지정하지 않는다. 파일별 담당은 협업 규칙이며 파일 접근 권한을 바꾸지 않는다.

## 함께 작업하는 방법

1. **범위를 정한다.** 요청한 동작을 가장 작은 예제와 기대 결과로 쓴다. 설계 사례라면 `tests/contracts/go-api.json`의 ID를 덧붙인다.
2. **인터페이스를 정한다.** 공용 타입, AST, MIR, 진단의 변경은 생산자와 소비자가 합의한다. 같은 파일을 동시에 고치지 않도록 편집 담당을 한 명으로 정한다. 다른 사람의 작업은 보존한다.
3. **필요한 역할을 고른다.** 병렬 작업을 요청받았다면 [단계별 배치](docs/roadmap.md)를 따른다. 기본 운영안은 메인 대화가 ①을 맡고 최대 세 역할을 추가하는 방식이다. 이 경우 ①을 다시 실행하지 않는다. ①의 정의 파일은 별도 설계 검토에도 쓸 수 있다.
4. **검증하고 인계한다.** 담당자는 최소 재현, 변경 파일, 확인한 명령과 결과, 남은 제약을 공유한다. ①이 공용 인터페이스 변경을 통합하고 `make verify`를 확인한다. 타깃 관련 변경에는 `make platform` 결과를 별도로 적는다.

예를 들어 메모리 검사 변경을 검토할 때는 다음처럼 요청할 수 있다.

> 메인에서 총괄을 맡아줘. gown_types는 인자가 MIR로 변환되는 순서를, gown_memory는 대여 충돌을, gown_qa는 테스트 누락을 병렬로 검토해줘. tests/fail/argument.gown을 기준으로 파일을 수정하지 말고 근거 위치와 결과를 합쳐줘.

## 지켜야 할 설계 기준

- Go 개발자의 선언과 호출 습관을 살린다. `json` 같은 패키지 이름을 검사해 대여를 결정하지 않는다. 함수 서명을 기준으로 한다.
- 암묵적인 복제나 GC로 소유권 오류를 피하지 않는다. Rust 구현의 `#![forbid(unsafe_code)]`를 유지한다. Gown의 향후 저수준 문법은 별도 설계 대상이다.
- `check`와 `emit_llvm`은 같은 검사 경로를 거친다. 거부한 입력에서 IR이나 실행 파일이 생성되지 않는지 확인한다.
- 회귀 사례의 기대값은 명세에서 정한다. 구현 전인 설계 사례, 수기 LLVM 실험, Go 비교본을 Gown 통과 건수에 포함하지 않는다.
- 작업 파일과 검증 산출물은 프로젝트 안에 둔다. [개발 환경 설정](CONTRIBUTING.md)을 사용하고 외부 경로의 원본이나 전역 설정을 변경하지 않는다.
