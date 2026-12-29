# Gown의 Go식 문법과 표준 패키지 설계

> 이 문서는 목표 명세다. 현재 컴파일러의 지원 범위는 [문법 명세](language.md)에서 확인한다.

**초안 0.1 · 2026-12-29**　|　Go식 문법과 호출 방식 · 정적 소유권 검사 · GC 없음 · LLVM

Go 개발자가 익숙한 패키지를 찾고, 아는 함수명을 입력하고, 평소처럼 오류를 처리할 수 있게 한다. 호출자가 기억해야 할 가장 큰 차이는 **값을 넘기면 이동할 수 있고, 빌린 값을 직접 바꾸려면 `&mut`가 필요하다**는 점이다.

[API 사례 25개](../tests/contracts/go-api.json)은 구현 기준이다. 같은 이름의 Go 패키지, 모듈, 런타임을 가져오지 않는다. 모든 함수와 패키지는 새 언어에서 독립 구현할 대상이다. 기존 Go 코드의 빌드 호환성은 약속하지 않는다.

## 1. Go 개발자가 처음 보는 코드

```go
package account

import (
    "encoding/json"
    "fmt"
    "os"
)

type User struct {
    ID   int64  `json:"id"`
    Name string `json:"name"`
}

func LoadUser(path &string) (User, error) {
    data, err := os.ReadFile(path)
    if err != nil {
        return User{}, fmt.Errorf("read user: %w", err)
    }
    var u User
    if err := json.Unmarshal(data, &mut u); err != nil {
        return User{}, fmt.Errorf("decode user: %w", err)
    }
    return u, nil
}
```

호출부는 `u, err := account.LoadUser("user.json")`이다. `path`는 읽기에만 쓰므로 호출에서 자동으로 빌린다. `data`는 호출 후에도 소유권이 남는다. `u`를 채우는 인자에만 `&mut`를 쓴다. 디코딩한 문자열은 `data`가 사라져도 유효해야 한다.

| 익숙한 Go 코드 | 새 언어의 코드 | 이유 |
|---|---|---|
| `os.ReadFile(path)` | `os.ReadFile(path)` | 호출 중 읽기 |
| `json.Unmarshal(data, &u)` | `json.Unmarshal(data, &mut u)` | 출력값 수정 |
| `b.WriteString(s)` | `b.WriteString(s)` | 메서드가 수신자를 자동으로 빌림 |
| `defer f.Close()` | `defer f.Close()` | 함수 종료 시 닫기 예약 |
| `a = append(a, x)` | `a = append(a, x)` | 기존 소유권을 전달하고 반환값을 다시 받음 |
| `other := a` | `other := a` | 소유 슬라이스라면 새 언어에서는 이동 |
| `slices.Clone(a)` | `slices.Clone(a)` | 독립적인 저장 공간을 명시적으로 요청 |

## 2. 언어와 패키지 규칙

| 영역 | 규칙과 예시 |
|---|---|
| 패키지 | `package http`, `import "net/http"`, `http.Client`처럼 짧은 소문자 이름을 쓴다. 경로의 마지막 부분을 기본 이름으로 쓰고 별칭을 허용한다. |
| 공개 범위 | 패키지 수준의 이름, 구조체 필드와 메서드는 대문자로 시작하면 공개한다. `UserID`, `URL`, `ServeHTTP`, `userID`처럼 약어를 보존한다. |
| 선언 | `var`, `const`, `iota`, `:=`, `_`, 복수 대입과 여러 반환값을 쓴다. 같은 블록에서 `:=` 재선언에는 새 이름이 하나 이상 필요하다. |
| 흐름 | `if err != nil`, `if err := f(); err != nil`, `for`, `range`, `switch`, `defer`를 유지한다. 줄바꿈과 중괄호 배치는 Go 형식을 따른다. |
| 생성 | 제로값이 유용하면 `var b bytes.Buffer`, 대표 생성자는 `bufio.NewReader` 또는 `errors.New`, 자원을 열 때는 `os.Open`, 연결할 때는 `net.Dial`을 쓴다. |
| 접근자 | `u.Name()`과 `u.SetName(s)`가 기본이다. `http.Get`, `Header.Get`, `rdb.Get`처럼 조회 자체가 연산인 기존 명칭은 유지한다. |
| 메서드 | `func (b &Buffer) Len() int`, `func (b &mut Buffer) Reset()`을 쓴다. 짧고 일관된 수신자 이름을 사용한다. |
| 인터페이스 | `io.Reader`, `io.Writer`, `io.Closer` 같은 작은 인터페이스를 메서드 집합으로 암묵적으로 충족한다. 수신자 변경 권한과 인자의 대여 방식까지 비교한다. |
| 제네릭 | `func Min[T cmp.Ordered](a, b T) T`처럼 대괄호와 제약 조건을 쓴다. 타입 인자를 추론하고 정적으로 아는 호출은 구체화한다. |
| 오류 | `(T, error)`, `nil`, `ErrNotFound`, `PathError`, `errors.Is`, `errors.As`, `fmt.Errorf`와 `%w`를 쓴다. 복구 가능한 오류는 반환한다. |
| 패키지 배치 | 모듈 루트에 공개 API, `internal/`에 비공개 구현, `cmd/`에 실행 프로그램을 둔다. 테스트는 같은 패키지 곁에 둔다. |
| 도구 | Gown의 CLI인 `gown`에 `mod init`, `mod tidy`, `build`, `run`, `test ./...`, `fmt`, `vet`, `doc`를 둔다. 자체 모듈 파일과 의존성 저장소를 쓴다. |

문법 수준에서 `func`, `type`, `struct`, `interface`, `map[K]V`, `[]T`, `[N]T`, `make`, `len`, `cap`, `append`, `copy`, `delete`를 우선한다. 8절에서 첫 검증 범위를 정한다.

## 3. 빌림을 표기하는 기준

정수처럼 작고 복사 가능한 타입은 읽기와 계산에 값 전달을 우선한다. 예를 들어 `func next(n int) int`는 숫자만 필요하다. `r := &a`는 원본을 읽기 전용으로 빌리고 `p := &mut a`는 원본 변경 권한을 빌린다. 함수가 `&T`를 명시한 경우에만 읽기 자동 대여를 적용한다. 일반 함수에서 소유한 값을 변경할 때는 호출자가 `&mut`를 표시한다.

| 선언 | 호출 | 소유권 효과 |
|---|---|---|
| `func Save(x T)` | `Save(x)` | 복사 가능한 타입은 복사한다. 나머지는 이동한다. |
| `func Print(x &T)` | `Print(x)` 또는 `Print(&x)` | 읽기 대여 기간을 선언으로 결정할 수 있으면 `&`를 생략할 수 있다. |
| `func Fill(x &mut T)` | `Fill(&mut x)` | 다른 참조와 겹치지 않는 변경 권한을 요구한다. |
| `func (b &mut Buffer) Reset()` | `b.Reset()` | 메서드 수신자는 선언에 맞춰 자동 대여한다. |
| `func (b &Buffer) Bytes() &[]byte` | `view := b.Bytes()` | 반환된 뷰를 마지막으로 쓸 때까지 원본에 대한 읽기 대여가 유지된다. |
| `func (b Buffer) Finish() []byte` | `dst := b.Finish()` | 값 수신자가 소유권을 가져간다. 도구가 이동을 표시한다. |

- **선언이 기준이다.** 타입에 따라 이름이 같은 함수를 고르는 오버로딩은 두지 않는다. 호출자의 다음 줄을 보고 이동과 대여를 바꾸지 않는다. 패키지 이름을 검사하는 컴파일러 특례도 두지 않는다.
- **자동 변환의 한계를 정한다.** 이미 `&mut T`인 인자는 호출 동안 다시 빌려 줄 수 있다. `&T`를 `&mut T`로 승격하지 않는다. 호출 후에도 인자를 별도 객체에 저장하려면 명시적 대여나 소유권 이전이 필요하다. 수신자에서 빌린 결과는 수신자와 연결한다.
- **수명을 추론한다.** 반환 참조는 수신자 또는 유일한 대여 입력과 연결한다. 하나의 입력만 빌려 그 일부를 반환하는 `strings.TrimSpace(s)`에서는 `&`를 생략해도 결과를 쓰는 동안 원본 대여가 유지된다. 원본이 여러 개라서 결정할 수 없는 API는 초기 버전에서 거부한다. 필요할 때만 명시적인 수명 문법을 추가한다.
- **숨은 복사를 만들지 않는다.** 정수, 불리언 등은 복사한다. 동적으로 소유한 `string`, 슬라이스, 맵, 파일은 기본적으로 이동한다. 읽기용 문자열 인자는 `&string`을 사용한다. 문자열 리터럴은 정적 저장소를 사용할 수 있다. 빌린 문자열을 소유해야 하면 `strings.Clone`으로 명시한다.
- **제로값을 제한한다.** `var b bytes.Buffer`, `var u User`는 바로 쓸 수 있다. `nil`은 오류 없음, 빈 슬라이스·맵 등 명시적으로 허용한 타입에만 쓴다. `&T`와 `&mut T`는 항상 유효해야 한다. 초기값 없는 참조 사용은 컴파일 오류다.
- **오류가 함께 반환된 값도 안전해야 한다.** `os.Open` 실패 시 비활성 파일, `os.ReadFile` 실패 시 빈 슬라이스처럼 각 API가 실패 시 값을 명시한다. 비활성 핸들은 OS 자원을 해제하지 않는다. `io.Reader`는 유효한 일부 데이터와 오류를 동시에 반환할 수 있다.

### 슬라이스, 맵, 반복

`[]T`는 소유 버퍼, `&[]T`는 읽기 뷰, `&mut []T`는 쓰기 뷰다. 뷰는 원본의 할당을 소유하지 않는다. `a[i:j]`는 기본 읽기 뷰이며 `&mut a[i:j]`로 쓰기 뷰를 만든다. 뷰가 살아 있는 동안 원본의 재할당과 이동을 막는다.

```go
a := []int{3, 1, 2}
a = append(a, 4)
slices.Sort(&mut a)
part := a[:2]
saved := slices.Clone(part)
a = append(a, 5)
```

`part`를 마지막으로 쓴 다음이라 마지막 `append`는 허용된다. 이후에 다시 `part`를 읽는다면 컴파일 오류다. `copy(&mut dst, src)`는 복사 가능한 원소에 한한다. `slices.Clone`과 `maps.Clone`은 복사 또는 별도로 정의한 복제 연산이 있는 타입만 받는다. 파일 핸들은 자동 복제하지 않는다.

`v, ok := m[k]`와 `for _, v := range xs`는 복사 가능한 원소를 복사하고 나머지는 읽기 대여한다. 비복사 원소를 꺼내 소유하려면 새 API `maps.Take(&mut m, k)`를 사용한다. 부재 시 제로값을 만들 수 없는 타입은 존재 확인을 거친 분기에서만 값을 쓸 수 있다. 맵의 키나 값을 빌린 채 맵을 구조적으로 변경할 수 없다.

### 메서드와 종료 처리

```go
func FirstLine(path &string) (string, error) {
    f, err := os.Open(path)
    if err != nil {
        return "", err
    }
    defer f.Close()

    s := bufio.NewScanner(&mut f)
    if s.Scan() {
        return s.Text(), nil
    }
    return "", s.Err()
}
```

일반 `defer`는 등록할 때 인자를 평가하고, 함수가 정상적으로 또는 오류를 반환하며 끝날 때 역순으로 실행한다. `defer f.Close()`처럼 **소유한 지역 변수에 직접 등록한 정리 메서드**는 언어가 지원하는 예약 규칙을 적용한다. 정리 메서드임을 패키지 명세에 선언하며 이름만 보고 판단하지 않는다.

1. 등록할 때 소유 자원을 확정한다. 이후 읽기와 쓰기는 허용하되 소유권 이동, 변수 교체 및 중복 정리 예약은 금지한다.
2. 예약 시점에 배타적 대여를 시작하지 않는다. 종료 시 자원을 빌린 객체의 마지막 사용과 필요한 소멸이 끝났는지 검사하고 정리 호출을 실행한다.
3. 직접 닫은 핸들의 소멸자는 다시 닫지 않는다. 예약 없이 소유권이 남은 자원은 정상적인 범위 종료에서 자동 정리한다. 실패 가능한 쓰기 작업은 `Close()` 오류를 직접 확인한다.
4. 첫 구현에서 반복문 안의 자원 정리 예약과 순서를 검증할 수 없는 여러 예약은 거부하고 작은 함수로 분리하도록 안내한다. 비정상 프로세스 종료에는 정리 실행을 보장하지 않는다.

## 4. 표준 패키지의 이름과 호출 계약

내부 빌드 구성은 `core`, `alloc`, `std`로 나눈다. 사용자에게는 `import "bytes"`처럼 패키지 이름을 그대로 보인다. `core`에서는 힙과 OS에 의존하지 않는 연산만 허용한다. `alloc`은 할당기를 추가하며 `std`는 파일·네트워크 등 운영체제 기능을 추가한다. 사용할 수 없는 연산은 빌드할 때 해당 호출 위치에 표시한다.

| 패키지 | 새 언어에서의 호출 예 | 지켜야 할 동작 |
|---|---|---|
| `fmt` | `fmt.Println(u)`, `fmt.Sprintf("%d", id)` | 출력 중에는 인자를 읽기만 한다. 반환 문자열은 소유한다. |
| `errors` | `errors.Is(err, os.ErrNotExist)`, `errors.As(err, &mut e)` | 감싼 오류를 탐색한다. `As`가 만든 뷰는 원본 오류보다 오래 살 수 없다. |
| `strings`, `strconv` | `strings.TrimSpace(s)`, `strconv.Atoi(s)` | 부분 문자열은 원본과 수명을 연결한다. 숫자 변환은 값과 오류를 반환한다. |
| `bytes`, `bufio` | `b.WriteString(s)`, `b.Bytes()`, `s.Scan()`, `s.Text()` | `Bytes`는 빌린 뷰이고 `Text`는 보관할 수 있는 소유 문자열이다. |
| `io` | `r.Read(&mut p)`, `w.Write(p)`, `io.Copy(&mut dst, &mut src)` | `n > 0`인 데이터를 먼저 처리한다. 다음으로 `io.EOF` 또는 기타 오류를 확인한다. |
| `os`, `io/fs`, `path/filepath` | `os.Open(path)`, `os.ReadFile(path)`, `filepath.Join(dir, name)` | 파일은 소유 핸들이다. `fs.FS`처럼 작은 인터페이스로 테스트 구현을 교체할 수 있다. |
| `encoding/json` | `json.Marshal(u)`, `json.Unmarshal(data, &mut u)` | 공개 필드와 `json` 태그를 컴파일 시 해석한다. 기본 디코딩 결과는 입력과 독립적이다. |
| `encoding/binary` | `binary.LittleEndian.Uint32(p)` | 바이트 순서를 명시한다. 읽기 전에 길이를 검증한다. |
| `slices`, `maps` | `slices.Sort(&mut xs)`, `maps.Clone(m)` | 변경과 복제를 호출부에서 식별할 수 있다. |
| `time`, `context` | `ctx, cancel := context.WithTimeout(parent, 2*time.Second)` | 취소 함수는 `defer cancel()`로 정리한다. 새 서비스 함수는 `ctx`를 첫 인자로 받는다. 취소 상태는 공유가 명시된 핸들로 관리한다. |
| `net/http` | `http.NewServeMux()`, `mux.HandleFunc(pattern, h)`, `r.PathValue("id")` | 요청, 본문과 응답 작성자를 핸들러 밖으로 유출할 수 없다. |
| `database/sql` | `db.QueryRowContext(ctx, q, id).Scan(&mut name)` | 단건 조회 오류는 `Scan`에서 확인한다. 복수 행은 `defer rows.Close()`, `rows.Next()`, `rows.Err()` 순서를 유지한다. |
| `log/slog` | `slog.InfoContext(ctx, "saved", "id", id)` | 키·값 형식을 유지한다. 비동기 저장 시에는 별도 소유 레코드가 필요하다. |
| `sync`, `sync/atomic` | `mu.Lock()`, `defer mu.Unlock()`, `n.Add(1)`, `n.Load()` | 사용 중인 락은 복사·이동할 수 없다. 일반 데이터의 안전한 공유는 별도로 검사한다. |
| `testing`, `net/http/httptest` | `t.Run(name, fn)`, `t.Fatal(err)`, `httptest.NewRecorder()` | 테스트, 벤치마크, 예제, 퍼징을 같은 도구에서 실행할 수 있게 한다. |

### 같은 호출법을 만드는 공개 선언

아래는 패키지별 공개 선언을 모은 발췌다. `Read`는 대상 버퍼를 바꾸고 `Write`는 입력 바이트를 읽기만 한다. `Reader`와 `Writer`의 메서드는 기본적으로 수신자를 변경할 수 있게 한다. 읽기 전용 수신자 메서드도 이보다 약한 권한만 요구하므로 구현에 사용할 수 있다.

```go
// io
type Reader interface {
    Read(p &mut []byte) (n int, err error)
}

type Writer interface {
    Write(p &[]byte) (n int, err error)
}

func Copy(dst &mut Writer, src &mut Reader) (int64, error)

// bytes
func (b &Buffer) Bytes() &[]byte
func (b &mut Buffer) Reset()
func Clone(b &[]byte) []byte

// encoding/json
func Marshal[T any](v &T) ([]byte, error)
func Unmarshal[T any](data &[]byte, dst &mut T) error
```

`func (b &mut Buffer) Read(p &mut []byte) (int, error)`가 있으면 별도의 등록 없이 `io.Reader`로 넘길 수 있다. 입력 버퍼의 소유권이나 수명을 호출 이후까지 보관하는 구현은 이 인터페이스를 충족하지 않는다. `json`의 타입 매개변수는 호출에서 추론한다. 지원하지 않는 필드 타입은 빌드 진단에 필드 경로를 포함한다.

### HTTP와 SQL의 최소 변경 예시

```go
func Register(mux &mut http.ServeMux) {
    mux.HandleFunc("GET /users/{id}", func(w &mut http.ResponseWriter, r &mut http.Request) {
        w.Header().Set("Content-Type", "text/plain")
        io.WriteString(w, r.PathValue("id"))
    })
}

func UserName(ctx &context.Context, db &sql.DB, id int64) (string, error) {
    var name string
    err := db.QueryRowContext(ctx, "SELECT name FROM users WHERE id = ?", id).Scan(&mut name)
    if err != nil {
        return "", err
    }
    return name, nil
}
```

등록은 `Register(&mut mux)`로 한다. 핸들러의 `w`는 이미 변경 권한을 갖고 있어 `io.WriteString`에 그대로 넘긴다. `r`은 요청 본문을 순차적으로 읽을 수 있도록 변경 권한을 갖는다. SQL의 `?`는 예제 드라이버의 규칙을 따른다.

### 컴파일러가 알려 줘야 하는 오류

```go
var b bytes.Buffer
b.WriteString("ok")
v := b.Bytes()
b.Reset()
fmt.Println(len(v))
```

오류는 `b.Reset()`에 표시한다. “`v`가 `b.Bytes()`에서 빌린 데이터를 아래 `len(v)`에서 다시 사용합니다. 출력 뒤에 `Reset`을 호출하거나 `v := bytes.Clone(b.Bytes())`로 보관하세요.”처럼 원인, 마지막 사용과 수정 방법을 안내한다. 컴파일러가 복제를 자동 삽입하지 않는다.

## 5. Go 생태계의 라이브러리 구성

아래 이름은 호출 관례를 비교하기 위한 예시다. 새 모듈은 별도 경로와 버전을 사용한다. 기존 프로젝트의 공식 배포물로 표시하거나 원래 Go 모듈 주소에서 코드를 받아오지 않는다. 실제 공개 패키지 이름이 달라질 때는 `import gin "example.org/router"`와 같은 별칭을 사용할 수 있다.

| 참고 프로젝트 | 유지할 호출 흐름 | 새 언어의 계약 |
|---|---|---|
| Gin | `r := gin.Default()`, `r.GET(path, handler)`, `c.Param("id")`, `c.JSON(http.StatusOK, u)` | `func(c &mut gin.Context)`로 받고 `c.ShouldBindJSON(&mut u)`로 채운다. |
| chi | `r := chi.NewRouter()`, `r.Use(middleware.Logger)`, `r.Get(path, h)` | `net/http`와 핸들러·미들웨어 타입을 공유한다. Gin의 `GET`과 chi의 `Get`은 각 관례를 유지한다. |
| GORM | `user, err := gorm.G[User](db).Where("id = ?", id).First(ctx)` | 조건 빌더가 쿼리 상태를 소유한다. `First(ctx)`에서 실행하고 소유한 행을 반환한다. |
| pgx | `conn.QueryRow(ctx, q, id).Scan(&mut name)` | `ctx`를 첫 인자로 받고 쓰기 대상은 명시한다. |
| go-redis | `rdb := redis.NewClient(&redis.Options{Addr: addr})`, `rdb.Get(ctx, key).Result()`, `rdb.Set(ctx, key, val, ttl).Err()` | 생성 시 연결에 필요한 설정을 자체 보관한다. 임시 옵션 참조를 보관하지 않는다. |
| Cobra | `cobra.Command{Use: "serve", RunE: serve}`, `root.AddCommand(cmd)`, `root.Execute()` | 루트가 등록한 커맨드를 소유한다. `RunE`는 오류를 반환한다. |
| Viper | `v := viper.New()`, `v.ReadInConfig()`, `v.Unmarshal(&mut cfg)` | 인스턴스별 상태를 격리한다. |
| Zap | `logger, err := zap.NewProduction()`, `logger.Info("ready", zap.Int("port", port))` | 구조화 필드를 받는다. 오류를 확인한 다음 `Sync`로 버퍼를 비운다. |
| Testify | `require.NoError(t, err)`, `assert.Equal(t, want, got)` | 테스트 핸들은 다시 빌리고 비교할 값은 소비하지 않는다. |
| errgroup | `g, ctx := errgroup.WithContext(parent)`, `g.Go(fn)`, `err := g.Wait()` | 작업 수명과 취소 범위를 그룹에 묶는다. |
| gRPC | `grpc.NewClient(target, grpc.WithTransportCredentials(creds))` | `With…` 옵션이 설정을 소유한다. 연결과 요청의 수명을 분리한다. |

```go
r := gin.Default()
r.GET("/users/:id", func(c &mut gin.Context) {
    id, err := strconv.Atoi(c.Param("id"))
    if err != nil {
        c.JSON(http.StatusBadRequest, gin.H{"error": "invalid id"})
        return
    }
    c.JSON(http.StatusOK, gin.H{"id": id})
})
```

예시에서 `c.Param`으로 빌린 문자열은 정수로 변환한 시점에 마지막 사용이 끝난다. 따라서 `c.JSON`이 응답을 쓰기 위해 `c`를 배타적으로 빌릴 수 있다. 응답을 별도의 작업에 보관하려면 소유 데이터를 전달한다.

**새 패키지를 설계할 때**는 작은 표준 인터페이스를 먼저 적용한다. 선택 옵션이 적으면 `New…`, 설정이 많으면 `Options{…}`, 조합이 중요하면 `With…`, 쿼리 구성에는 `Where(…).First(ctx)`처럼 마지막 호출에서 실행하는 방식을 사용한다. 하나의 작업에 생성 방식을 여러 개 만들 이유가 없다면 하나만 제공한다.

## 6. 시스템 프로그래밍도 같은 규칙으로

| 필요한 기능 | 제안하는 호출 형태 | 구현 경계 |
|---|---|---|
| 할당기와 아레나 | `a := arena.New()`, `defer a.Free()`, `arena.MakeSlice[byte](&mut a, n, n)` | 새 API다. 아레나보다 오래 쓰는 참조와 일반 힙으로의 자동 전환을 막는다. |
| 메모리 매핑 | `m, err := unix.Mmap(fd, off, n, prot, flags)`, `m.Bytes()`, `unix.Munmap(&mut m)` | 매핑 소유 핸들을 반환한다. 뷰의 마지막 사용 전에 매핑을 해제할 수 없다. |
| C 및 C++ 연동 | `import "C"`, `C.size_t(n)`, `unsafe.Sizeof(p)` | 별도 선언에서 ABI와 레이아웃을 정한다. 원시 포인터 역참조는 `unsafe`에서만 가능하다. C++은 우선 C 경계로 감싼다. |
| 임베디드 | `led := machine.LED`, `led.Configure(machine.PinConfig{Mode: machine.PinOutput})`, `led.High()` | TinyGo의 사용 방식을 참고한다. 실제 보드 지원과 레지스터 접근은 대상별 패키지로 격리한다. |
| 저수준 연산 | `bits.OnesCount64(x)`, `atomic.LoadUint32(p)`, `reg.Get()`, `reg.Set(v)` | CPU 명령, 원자적 메모리 연산, 장치의 volatile 접근을 구분한다. |
| 병렬 작업 | `go work(x)`, `ch <- item`, `v, ok := <-ch`, `select` | 소유 값은 전달 시 이동한다. 별도 작업에는 살아 있지 않을 수 있는 지역 참조를 넘길 수 없다. |
| 비동기·GPU | `job.Wait()`, `stream.Sync()`, `buf.Close()` | 새 확장 API다. 완료 전에는 빌린 버퍼를 재사용하거나 해제하지 못하게 한다. |

새 언어에서 제안한 시스템 API에는 `arena`와 `machine`, GPU 확장이 포함된다. `core`에는 스케줄러, GC, 네트워크, 힙을 강제하지 않는다. `go`와 채널은 선택적 동시성 지원을 요구한다. 언어의 소유권 규칙에 더해 스레드 간 이동 가능 여부와 공유 가능 여부를 타입별로 검사한다. 명시적인 공유 핸들에서만 참조 카운팅을 허용한다.

## 7. 컴파일러와 에이전트 역할

파서가 Go식 호출, 수신자, 태그를 읽으면 타입 검사기가 이동·읽기 대여·쓰기 대여를 구분한다. 중간 표현(MIR)에 이 결정과 원래 코드의 위치를 기록한다. 소유권 검사는 분기와 반복을 따라 마지막 사용을 계산한다. 이어서 `defer`와 소멸 순서를 정하고, 검사를 통과한 코드만 LLVM IR로 변환한다.

`json`, `sql`, `gin`이라는 이름에 의존하는 문법은 만들지 않는다. 라이브러리 인터페이스에 수신자 권한, 인자별 전달 방법, 반환 참조의 원본, 정리 예약 가능 여부, 필요한 실행 환경을 담는다. 컴파일러와 문서 도구가 같은 정보를 읽는다. 이 원칙은 외부 패키지에도 적용한다.

| 역할 | 책임과 완료 기준 |
|---|---|
| ① 총괄 | 공개 API와 동작 예제를 먼저 정한다. 호출 이름 변경, 추가 복제와 수명 규칙 변경의 근거를 검토한다. |
| ② 프런트엔드 | Go식 파서, 포매터, 문서·진단 도구를 담당한다. `:=`, 수신자, 구조체 태그, `&mut`가 함께 작동해야 한다. |
| ③ 타입·인터페이스 | 자동 대여, 제네릭, 다중 반환, 암묵적 인터페이스 충족과 패키지 간 전달 정보를 담당한다. |
| ④ 메모리 안전성 | 마지막 사용, 분기 후 이동, 뷰 무효화, 반환 수명, 정리 예약, 작업 간 참조 유출을 검사한다. |
| ⑤ LLVM | 수신자 대여가 별도 복사·할당을 유발하지 않는지 확인한다. 근거가 확보된 경우에만 최적화 정보를 붙인다. |
| ⑥ 독립 검증 | 비교용 Go 예제, 새 언어의 성공·거부 예제와 진단 위치를 관리한다. 실행 시간과 할당 횟수는 별도로 측정한다. |
| ⑦ 플랫폼·ABI | C 호출, 구조체 레이아웃, `unsafe`, 임베디드, OS·힙 없는 링크를 검증한다. |
| ⑧ 런타임·패키지 | Go식 표준 패키지를 독립 구현한다. Gin·GORM 등에서 참고한 예제는 공개 API만으로 조립한다. |

동시에 네 역할을 운영한다면 ①이 공개 인터페이스를 관리한다. 문법·대여 시범 구현에는 ①②③④, 패키지 사용성에는 ①④⑥⑧, 저수준 검증에는 ①⑤⑥⑦을 배정한다. ⑥은 구현에서 발생한 오류를 통과시키려고 기대값을 임의로 바꾸지 않는다.

## 8. 검증 및 구현 순서

| 단계 | 우선 통과시킬 예제 | 대상 범위 |
|---|---|---|
| P0 | `Snapshot`, `SortedIDs`, `TwoFields`, `ViewAfterReset`, `ConditionalMove` | 기본 문법과 제로값, 소유 슬라이스·맵, 읽기/쓰기 대여, 복제, 무할당 빌드 |
| P1 | `LoadUser`, `FirstLine`, `DropBranch`, `NextScan` | 파일, 스트림, 오류, 구조체 태그와 JSON, 정리 순서 |
| P2 | `Register`, `UserName`, `WriterEscape` | 메모리 내 HTTP 요청, 테스트용 SQL 드라이버, 작업 수명 검사 |
| 이후 | Gin식 라우팅, GORM식 조회, Redis식 명령, CLI | 실제 서비스와 연동하기 전에 외부 패키지 작성자가 같은 패턴을 구현할 수 있는지 확인 |

**검증한 범위**　Go로 직접 작성한 비교 예제 여섯 개를 로컬에서 실행하고 `go vet`로 검사했다. HTTP는 `httptest`, SQL은 메모리 내 시험 드라이버를 사용했다. 각 예제의 Go 비교본과 새 언어 제안에서 `.이름(` 형태의 호출 이름을 등장 순서대로 비교했다. 중복을 포함한 22곳에서 일치했다. 내장 함수와 인자 표기는 이 집계에서 제외했다.

**제안 단계**　새 언어 사례 25개는 허용 14개와 거부 11개의 기대값이다. 새 컴파일러로 실행한 결과가 아니다. 외부 프로젝트는 공개 문서로 호출 형태를 확인했으며 실제 서버나 드라이버와의 호환성, 실행 성능, 메모리 안전성은 검증 전이다.

각 JSON 항목은 독립 패키지다. `stage`와 `profile`에 맞춰 빌드하고 `expect`를 비교한다. `reject`는 단순 문법 오류로 대체하지 않고 `diagnostic.category`와 `primary_line`을 확인한다. `accept`는 `contract_ko`에 따라 실행 결과나 링크 의존성을 추가 검사한다. 미구현 기능은 통과로 집계하지 않는다.

## 참고한 공식 문서와 프로젝트

아래 자료는 명칭과 호출 사례, 기존 구현의 동작을 확인하는 근거다. 새 언어의 이동·대여·정리 규칙은 Gown에서 제안한 설계다.

- **Go 관례**　[언어 명세](https://go.dev/ref/spec) · [Effective Go](https://go.dev/doc/effective_go) · [코드 리뷰 지침](https://go.dev/wiki/CodeReviewComments) · [모듈 배치](https://go.dev/doc/modules/layout) · [오류 래핑](https://go.dev/blog/go1.13-errors) · [defer](https://go.dev/blog/defer-panic-and-recover)
- **표준 패키지**　[os](https://pkg.go.dev/os) · [io](https://pkg.go.dev/io) · [bytes](https://pkg.go.dev/bytes) · [bufio](https://pkg.go.dev/bufio) · [slices](https://pkg.go.dev/slices) · [maps](https://pkg.go.dev/maps) · [encoding/json](https://pkg.go.dev/encoding/json) · [context](https://pkg.go.dev/context) · [net/http](https://pkg.go.dev/net/http) · [database/sql](https://pkg.go.dev/database/sql) · [testing](https://pkg.go.dev/testing)
- **라우팅·데이터**　[Gin](https://gin-gonic.com/en/docs/quickstart/) · [chi](https://github.com/go-chi/chi) · [GORM](https://gorm.io/docs/method_chaining.html) · [pgx](https://pkg.go.dev/github.com/jackc/pgx/v5) · [go-redis](https://redis.io/docs/latest/develop/clients/go/)
- **도구·서비스**　[Cobra](https://pkg.go.dev/github.com/spf13/cobra) · [Viper](https://github.com/spf13/viper) · [Zap](https://github.com/uber-go/zap) · [Testify](https://github.com/stretchr/testify) · [errgroup](https://pkg.go.dev/golang.org/x/sync/errgroup) · [gRPC](https://pkg.go.dev/google.golang.org/grpc)
- **시스템**　[TinyGo GPIO](https://tinygo.org/docs/concepts/peripherals/gpio/) · [unix](https://pkg.go.dev/golang.org/x/sys/unix) · [cgo](https://pkg.go.dev/cmd/cgo) · [Rust 대여 검사](https://rustc-dev-guide.rust-lang.org/borrow-check.html) · [Rust 소멸 처리](https://rustc-dev-guide.rust-lang.org/mir/drop-elaboration.html) · [LLVM 프런트엔드](https://llvm.org/docs/Frontend/PerformanceTips.html)
