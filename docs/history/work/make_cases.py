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
    row={"id":key,"stage":stage,"source":s,"expect":"reject" if fail else "accept","contract":reasons}
    if fail:
        err,at=fail
        matches=[i for i,l in enumerate(s.splitlines(),1) if (l.strip()==at if at=="s.Scan()" else at in l)]
        assert len(matches)==1, (key,at,matches)
        row.update(diagnostic={"category":err,"primary_line":matches[0],"anchor":at})
    row.update(extra)
    records.append(row)
standard=[
("LoadUser","P1",["encoding/json","fmt","os"],[("path string","path &string"),("data, &u","data, &mut u")],"Read id=7 and name=Jo from the file. Malformed JSON returns an error. A missing file matches errors.Is(err, os.ErrNotExist)."),
("FirstLine","P1",["bufio","os"],[("path string","path &string"),("NewScanner(f)","NewScanner(&mut f)")],"Return first from a file containing the lines first and second. Close the file exactly once after the last scanner use."),
("Snapshot","P0",["bytes"],[],"After Reset, the copy still contains the two bytes ok."),
("SortedIDs","P0",["slices"],[("slices.Sort(ids)","slices.Sort(&mut ids)")],"Return [2, 5, 7]. The call to append takes ownership and returns the new owner."),
("Register","P2",["io","net/http"],[("mux *http.","mux &mut http."),("w http.ResponseWriter, r *http.Request","w &mut http.ResponseWriter, r &mut http.Request")],"Simulate GET /users/42 without a network. Expect status 200, Content-Type text/plain and body 42."),
("UserName","P2",["context","database/sql"],[("ctx context.Context, db *sql.DB","ctx &context.Context, db &sql.DB"),("Scan(&name)","Scan(&mut name)")],"The test driver returns Jo for ID 7 and sql.ErrNoRows for ID 8. The driver uses ? as its placeholder.")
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
    }""","Allow Reset after the last read. Return 2.")
case("ViewAfterReset","P0",["bytes"],"""
    func ViewAfterReset() int {
        var b bytes.Buffer
        b.WriteString("ok")
        v := b.Bytes()
        b.Reset()
        return len(v)
    }""","Reject Reset because v is used later. Suggest bytes.Clone for independent storage.",("borrow_conflict","b.Reset()"))
case("MoveReuse","P0",[],"""
    func MoveReuse() int {
        a := []byte{1}
        b := a
        return len(a) + len(b)
    }""","The owned slice moved to b. Reject reuse of a.",("use_after_move","len(a)"))
case("AppendWhileBorrowed","P0",[],"""
    func AppendWhileBorrowed() int {
        a := make([]int, 1, 8)
        first := &a[0]
        a = append(a, 2)
        return *first
    }""","Reject transfer to append while an element is borrowed, even with spare capacity.",("borrow_conflict","append(a, 2)"))
case("ImmutableOutput","P1",["encoding/json"],"""
    func Decode(data &[]byte) error {
        var n int
        return json.Unmarshal(data, &n)
    }""","A shared reference cannot become a mutable output. Suggest &mut n.",("mut_required","&n)"))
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
    }""","A resource scheduled for close on exit cannot move out of the function.",("deferred_owner_move","Transfer(f)"))
case("LocalEscape","P0",["bytes"],"""
    func LocalEscape() &[]byte {
        var b bytes.Buffer
        b.WriteString("x")
        return b.Bytes()
    }""","The reference would outlive the local buffer. Suggest returning an owned []byte.",("borrow_escape","return b.Bytes()"))
case("TwoMutable","P0",[],"""
    func Swap(x, y &mut int) {
        *x, *y = *y, *x
    }

    func Twice() {
        n := 1
        Swap(&mut n, &mut n)
    }""","Reject two overlapping exclusive borrows of the same value.",("borrow_conflict","Swap(&mut n, &mut n)"))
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
    }""","Allow independent writes to disjoint fields. Return 2.")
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
    }""","After a successful Open, attempt to close exactly once on either path. A failed Open requires no close.")
case("ReadOnlyStillOwned","P1",["encoding/json"],"""
    func Parse(data []byte) (int, int, error) {
        var n int
        err := json.Unmarshal(data, &mut n)
        return n, len(data), err
    }""","Automatically borrowing the read argument preserves data. The two bytes 42 yield (42, 2, nil).")
case("WriterEscape","P2",["io","net/http"],"""
    func Later(w &mut http.ResponseWriter, r &mut http.Request) {
        go io.WriteString(w, "too late")
    }""","Reject lending a response writer to a detached task that may outlive the request.",("task_escape",'go io.WriteString'))
case("NoAlloc","P0",[],"""
    func AddOne(n uint32) uint32 {
        var slots [2]uint32
        slots[0] = n
        slots[1] = 1
        return slots[0] + slots[1]
    }""","Input 41 yields 42 without heap or OS dependencies.",profile="core")
case("HeapInCore","P0",[],"""
    func Owned(n int) []byte {
        return make([]byte, n)
    }""","Reject a dynamically sized owned buffer that must survive the call in a core-only build.",("allocation_unavailable","make([]byte, n)"),profile="core")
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
    }""","Apply zero initialization and automatic receiver borrowing. Return 1.")
case("ConditionalMove","P0",[],"""
    func Take(a []byte) {}

    func ConditionalMove(flag bool) int {
        a := []byte{1}
        if flag {
            Take(a)
        }
        return len(a)
    }""","Reject reuse at a join if any incoming path transferred ownership.",("possible_move","len(a)"))
case("MapValue","P0",[],"""
    func MapValue() int {
        m := make(map[string]int)
        m["k"] = 3
        n, ok := m["k"]
        if !ok {
            return 0
        }
        return n
    }""","Preserve comma-ok lookup for copyable map values. Return 3.")
case("ReadPartial","P1",["io"],"""
    func ReadPartial(r &mut io.Reader) (int, error) {
        p := make([]byte, 16)
        n, err := r.Read(&mut p)
        return n, err
    }""","When a test Reader returns three bytes and io.EOF together, preserve both n=3 and io.EOF.")
case("NextScan","P1",["bufio","io"],"""
    func NextScan(r &mut io.Reader) int {
        s := bufio.NewScanner(r)
        if !s.Scan() {
            return 0
        }
        token := s.Bytes()
        s.Scan()
        return len(token)
    }""","A borrow of the previous token cannot survive the next scan.",("borrow_conflict","s.Scan()"))
for row in records:
    row.setdefault("profile","std")
    assert row["source"].endswith("\n")
assert len(records)==len(set(r["id"] for r in records))
from collections import Counter
print(len(records), Counter(r["expect"] for r in records),Counter(r["stage"] for r in records))
bundle={"version":"0.1","language":"proposed","status":"design_only","usage":"Check each source as an independent module. Each expectation describes a design target. Compare the diagnostic category and offending statement using one-based locations. Report unimplemented stages as unsupported.","go_reference":"Only cases with go_baseline were tested separately in Go, after replacing each proposed line with its Go equivalent. The target language links neither Go packages nor the Go runtime.","profiles":{"core":"No OS or heap dependencies","std":"Standard packages available at this stage are permitted"},"stages":{"P0":"Basic language and ownership","P1":"Files, streams and JSON","P2":"HTTP, SQL and detached tasks"},"cases":records}
(out/"Go-API-Cases.json").write_text(json.dumps(bundle,indent=2,ensure_ascii=False)+"\n")
