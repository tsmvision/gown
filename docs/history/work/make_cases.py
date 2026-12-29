from pathlib import Path
import json, re, textwrap
root=Path(__file__).resolve().parent
out=root.parent/"outputs"
ref=(root/'reference'/'reference.go').read_text()
typ=ref[ref.index("type User"):ref.index("func LoadUser")].strip()
records=[]
def code(deps, body):
    decl = "package sample\n\n"
    if len(deps)>1: decl+='import (\n'+''.join('\t"'+p+'"\n' for p in sorted(deps))+')\n\n'
    if len(deps)==1: decl+='import "'+deps[0]+'"\n\n'
    return decl+textwrap.dedent(body).strip()+'\n'
def case(key,stage,deps,body,reasons,fail=None,**extra):
    s=code(deps,body)
    row={"id":key,"stage":stage,"source":s,"expect":"reject" if fail else "accept","contract_ko":reasons}
    if fail:
        err,at=fail
        matches=[i for i,l in enumerate(s.splitlines(),1) if (l.strip()==at if at=="s.Scan()" else at in l)]
        assert len(matches)==1, (key,at,matches)
        row.update(diagnostic={"category":err,"primary_line":matches[0],"anchor":at})
    row.update(extra)
    records.append(row)
standard=[
("LoadUser","P1",["encoding/json","fmt","os"],[("path string","path &string"),("data, &u","data, &mut u")],"파일의 id=7, name=Jo를 읽는다. 잘못된 JSON은 오류가 나고 누락된 파일의 오류는 errors.Is(err, os.ErrNotExist)로 확인할 수 있다."),
("FirstLine","P1",["bufio","os"],[("path string","path &string"),("NewScanner(f)","NewScanner(&mut f)")],"first와 second 두 줄의 파일에서 first를 반환한다. 스캐너를 마지막으로 사용한 뒤 파일을 한 번만 닫는다."),
("Snapshot","P0",["bytes"],[],"Reset 이후에도 복사본은 두 바이트 ok를 유지한다."),
("SortedIDs","P0",["slices"],[("slices.Sort(ids)","slices.Sort(&mut ids)")],"결과는 [2, 5, 7]이다. append는 기존 소유권을 받아 새 소유권을 돌려준다."),
("Register","P2",["io","net/http"],[("mux *http.","mux &mut http."),("w http.ResponseWriter, r *http.Request","w &mut http.ResponseWriter, r &mut http.Request")],"GET /users/42에 상태 200, Content-Type text/plain과 본문 42를 반환한다. 네트워크 없이 요청을 재현한다."),
("UserName","P2",["context","database/sql"],[("ctx context.Context, db *sql.DB","ctx &context.Context, db &sql.DB"),("Scan(&name)","Scan(&mut name)")],"테스트용 드라이버가 ID 7의 이름 Jo를 반환하고, ID 8은 sql.ErrNoRows를 반환한다. ?는 이 드라이버의 매개변수 표기다.")
]
for fn,stage,deps,changes,desc in standard:
    match=re.search(r'(?ms)^func '+fn+r'\(.*?^\}',ref)
    assert match, fn
    base=(typ+"\n\n" if fn=="LoadUser" else "")+match.group(0)
    new=base
    for src,dst in changes:
        assert new.count(src)==1,(fn,src)
        new=new.replace(src,dst)
    assert len(base.splitlines())==len(new.splitlines())
    delta=[{"go":x.strip(),"proposed":y.strip()} for x,y in zip(base.splitlines(),new.splitlines()) if x!=y]
    case(fn,stage,deps,new,desc,go_baseline={"test":"Test"+fn,"changes":delta,"status":"passed_go_reference_only"})
case("ViewLastUse","P0",["bytes"],"""
    func ViewLastUse() int {
        var b bytes.Buffer
        b.WriteString("ok")
        v := b.Bytes()
        n := len(v)
        b.Reset()
        return n
    }""","마지막 읽기 뒤 Reset은 허용한다. 반환값은 2다.")
case("ViewAfterReset","P0",["bytes"],"""
    func ViewAfterReset() int {
        var b bytes.Buffer
        b.WriteString("ok")
        v := b.Bytes()
        b.Reset()
        return len(v)
    }""","v가 이후에 쓰이므로 Reset을 거부한다. 독립 보관이 필요하면 bytes.Clone을 제안한다.",("borrow_conflict","b.Reset()"))
case("MoveReuse","P0",[],"""
    func MoveReuse() int {
        a := []byte{1}
        b := a
        return len(a) + len(b)
    }""","소유 슬라이스가 b로 이동했다. a를 재사용할 수 없다.",("use_after_move","len(a)"))
case("AppendWhileBorrowed","P0",[],"""
    func AppendWhileBorrowed() int {
        a := make([]int, 1, 8)
        first := &a[0]
        a = append(a, 2)
        return *first
    }""","여유 용량과 무관하게 요소 대여가 살아 있는 동안 배열 소유권을 append에 넘길 수 없다.",("borrow_conflict","append(a, 2)"))
case("ImmutableOutput","P1",["encoding/json"],"""
    func Decode(data &[]byte) error {
        var n int
        return json.Unmarshal(data, &n)
    }""","공유 참조를 변경 가능한 출력으로 승격할 수 없다. &mut n을 제시한다.",("mut_required","&n)"))
case("DeferredMove","P1",["os"],"""
    func Transfer(f os.File) {}

    func DeferredMove(path &string) error {
        f, err := os.Open(path)
        if err != nil {
            return err
        }
        defer f.Close()
        Transfer(f)
        return nil
    }""","종료 시 닫기로 예약한 자원은 함수 밖으로 이동할 수 없다.",("deferred_owner_move","Transfer(f)"))
case("LocalEscape","P0",["bytes"],"""
    func LocalEscape() &[]byte {
        var b bytes.Buffer
        b.WriteString("x")
        return b.Bytes()
    }""","지역 버퍼 소멸 후 참조가 남는다. 소유 []byte를 반환하도록 제안한다.",("borrow_escape","return b.Bytes()"))
case("TwoMutable","P0",[],"""
    func Swap(x, y &mut int) {
        *x, *y = *y, *x
    }

    func Twice() {
        n := 1
        Swap(&mut n, &mut n)
    }""","같은 값에 대한 겹치는 배타 대여 두 개를 거부한다.",("borrow_conflict","Swap(&mut n, &mut n)"))
case("TwoFields","P0",[],"""
    type Pair struct {
        X int
        Y int
    }

    func Swap(x, y &mut int) {
        *x, *y = *y, *x
    }

    func Distinct() int {
        p := Pair{X: 1, Y: 2}
        Swap(&mut p.X, &mut p.Y)
        return p.X
    }""","겹치지 않는 필드의 독립적인 쓰기를 허용한다. 결과는 2다.")
case("DropBranch","P1",["os"],"""
    func Finish(f os.File) error {
        return f.Close()
    }

    func DropBranch(path &string, early bool) error {
        f, err := os.Open(path)
        if err != nil {
            return err
        }
        if early {
            return Finish(f)
        }
        return nil
    }""","열기 성공 시 두 경로 모두 닫기 시도 횟수는 정확히 한 번이다. 실패한 Open의 핸들은 닫지 않는다.")
case("ReadOnlyStillOwned","P1",["encoding/json"],"""
    func Parse(data []byte) (int, int, error) {
        var n int
        err := json.Unmarshal(data, &mut n)
        return n, len(data), err
    }""","읽기 인자의 자동 대여는 data를 소비하지 않는다. 두 바이트 42를 입력하면 (42, 2, nil)이다.")
case("WriterEscape","P2",["io","net/http"],"""
    func Later(w &mut http.ResponseWriter, r &mut http.Request) {
        go io.WriteString(w, "too late")
    }""","요청 수명이 끝날 수 있는 분리 작업에 응답 작성자를 빌려줄 수 없다.",("task_escape",'go io.WriteString'))
case("NoAlloc","P0",[],"""
    func AddOne(n uint32) uint32 {
        var slots [2]uint32
        slots[0] = n
        slots[1] = 1
        return slots[0] + slots[1]
    }""","입력 41의 결과는 42다. 힙과 OS 의존성이 없어야 한다.",profile="core")
case("HeapInCore","P0",[],"""
    func Owned(n int) []byte {
        return make([]byte, n)
    }""","호출 후에도 살아야 하는 가변 길이 소유 버퍼는 core 전용 빌드에서 허용하지 않는다.",("allocation_unavailable","make([]byte, n)"),profile="core")
case("DeclaringStruct","P0",[],"""
    type Count struct {
        N int
    }

    func (c &mut Count) Inc() {
        c.N++
    }

    func (c &Count) Value() int {
        return c.N
    }

    func Check() int {
        var c Count
        c.Inc()
        return c.Value()
    }""","제로값과 호출 시 수신자 자동 대여를 적용해 1을 반환한다.")
case("ConditionalMove","P0",[],"""
    func Take(a []byte) {}

    func ConditionalMove(flag bool) int {
        a := []byte{1}
        if flag {
            Take(a)
        }
        return len(a)
    }""","한 경로라도 소유권을 옮겼다면 합류점에서 재사용할 수 없다.",("possible_move","len(a)"))
case("MapValue","P0",[],"""
    func MapValue() int {
        m := make(map[string]int)
        m["k"] = 3
        n, ok := m["k"]
        if !ok {
            return 0
        }
        return n
    }""","복사 가능한 map 값의 comma-ok 문법을 보존한다. 결과는 3이다.")
case("ReadPartial","P1",["io"],"""
    func ReadPartial(r &mut io.Reader) (int, error) {
        p := make([]byte, 16)
        n, err := r.Read(&mut p)
        return n, err
    }""","3바이트와 io.EOF를 한 번에 반환하는 시험 Reader에서 n=3과 io.EOF가 모두 보존되어야 한다.")
case("NextScan","P1",["bufio","io"],"""
    func NextScan(r &mut io.Reader) int {
        s := bufio.NewScanner(r)
        if !s.Scan() {
            return 0
        }
        token := s.Bytes()
        s.Scan()
        return len(token)
    }""","다음 스캔을 넘어 이전 토큰의 대여를 유지할 수 없다.",("borrow_conflict","s.Scan()"))
for row in records:
    row.setdefault("profile","std")
    assert row["source"].endswith("\n")
assert len(records)==len(set(r["id"] for r in records))
from collections import Counter
print(len(records), Counter(r["expect"] for r in records),Counter(r["stage"] for r in records))
bundle={"version":"0.1","language":"proposed","status":"design_only","usage_ko":"각 source를 독립 모듈로 검사한다. expect는 새 언어에 대한 기대값이며 실제 컴파일 결과가 아니다. 거부 사례의 위치는 1부터 세며 오류 범주와 원인 문장을 비교한다. 구현 전 단계는 미지원으로 보고한다.","go_reference_ko":"go_baseline이 있는 사례에 한해 changes의 proposed 줄을 go 줄로 바꾼 Go 비교본을 별도로 시험했다. Go 런타임이나 패키지는 대상 언어에 연결하지 않는다.","profiles":{"core":"OS와 힙 미사용","std":"현재 단계에서 제공되는 표준 패키지 사용 허용"},"stages":{"P0":"기본 언어 및 소유권","P1":"파일·스트림·JSON","P2":"HTTP·SQL·분리 작업"},"cases":records}
(out/"Go-API-Cases.json").write_text(json.dumps(bundle,indent=2,ensure_ascii=False)+"\n")
