# Gown 작업 인계

[Go API 설계](docs/go-api.ko.md) · [API 사례 25개](tests/contracts/go-api.json) · [실행 예제](examples/counter.gown)

## 사용자가 정한 방향

- 프로젝트 이름은 Gown이고 모든 빌드와 검증은 저장소 루트에서 실행한다.
- Go 개발자가 익숙한 문법, 이름, 패키지 구성, 호출 순서와 오류 처리 관례를 최대한 유지한다. Go 표준 라이브러리와 인기 라이브러리는 API 설계의 참고 자료다. 구현은 독립적으로 만든다.
- Rust의 소유권과 대여 문법을 도입하고 GC 없이 메모리를 관리한다. 가능하면 LLVM을 활용해 자체 코드 생성기의 범위를 줄인다.
- Rust, C, C++ 수준의 성능을 목표로 한다. 이 언어들이 쓰이는 시스템 프로그래밍 영역을 고려해 설계한다.

## 이어받은 구현

Rust 기반 단일 파일 컴파일러다. [CLI](cmd/gown/src/main.rs)에서 [컴파일러](compiler/gownc/src/lib.rs)를 호출한다. 프런트엔드, 의미 분석, MIR, 대여 검사, LLVM IR 생성 모듈이 있다. 네이티브 실행에는 clang을 사용한다.

`make test smoke`로 언어 테스트와 실행 및 오류 진단을 확인한다. `make demo`는 40과 42를 차례로 출력한다. 작은 정수는 `next(n int)`처럼 값으로 받고 원본을 변경할 때는 `bump(&mut n)`처럼 표시한다. [대여 예제](examples/borrowing.gown)에서 `r := &a`는 읽기 전용이며 마지막 사용 뒤에 `p := &mut a`로 변경 권한을 빌린다. `read(a)`는 매개변수가 `&int`이므로 자동으로 공유 대여한다.

## 현재 작업 기준과 남은 일

- [영문 전체 매뉴얼](docs/gown-one-page.html)과 [현재 언어 명세](docs/language.md)에서 실행 가능한 문법을 확인한다. [README](README.md)에서 개발 문서를 찾을 수 있다.
- [에이전트 8개](AGENTS.md)는 역할별 TOML로 정의했다. [7단계 배치와 PoC 목표](docs/roadmap.md)는 메인 총괄과 세 역할의 조합을 기본으로 한다.
- 작업은 현재 프로젝트 루트 안에서 진행한다. [개발 환경](CONTRIBUTING.md)에 임시 경로와 캐시 설정이 있다. `make verify`는 언어·CLI·설계 데이터·정적 검사를 실행하고, `make platform`은 별도로 수기 LLVM IR을 검증한다.
- 소유권 이동과 자동 해제, C ABI, 힙 없는 임베디드 실행, 제네릭 등은 PoC 확장 제안이다. Rust·C·C++ 대비 실행 시간 차이 10% 이내는 제안된 목표이며 실측치는 없다.
- [초기 설계 산출물](docs/history/outputs/)과 [Go 비교 코드](docs/history/work/)는 참고 자료다. API 사례 전체가 현재 컴파일러에서 동작한다는 의미는 아니다.
