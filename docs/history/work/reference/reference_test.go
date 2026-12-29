package reference

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"slices"
	"testing"
)

func TestLoadUser(t *testing.T) {
	name := filepath.Join(t.TempDir(), "user.json")
	if _, err := LoadUser(name); !errors.Is(err, os.ErrNotExist) {
		t.Fatal(err)
	}
	if err := os.WriteFile(name, []byte(`{"id":7,"name":"Jo"}`), 0600); err != nil {
		t.Fatal(err)
	}
	u, err := LoadUser(name)
	if err != nil || u.ID != 7 || u.Name != "Jo" {
		t.Fatalf("user=%+v err=%v", u, err)
	}
	if err := os.WriteFile(name, []byte("{"), 0600); err != nil {
		t.Fatal(err)
	}
	if _, err := LoadUser(name); err == nil {
		t.Fatal("invalid JSON accepted")
	}
}

func TestFirstLine(t *testing.T) {
	name := filepath.Join(t.TempDir(), "in.txt")
	if err := os.WriteFile(name, []byte("first\nsecond\n"), 0600); err != nil {
		t.Fatal(err)
	}
	if got, err := FirstLine(name); err != nil || got != "first" {
		t.Fatal(got, err)
	}
}

func TestSnapshot(t *testing.T) {
	if got := string(Snapshot()); got != "ok" {
		t.Fatal(got)
	}
}
func TestSortedIDs(t *testing.T) {
	if got := SortedIDs(); !slices.Equal(got, []int{2, 5, 7}) {
		t.Fatal(got)
	}
}
func TestRegister(t *testing.T) {
	mux := http.NewServeMux()
	Register(mux)
	w := httptest.NewRecorder()
	mux.ServeHTTP(w, httptest.NewRequest("GET", "/users/42", nil))
	if w.Code != 200 || w.Body.String() != "42" || w.Header().Get("Content-Type") != "text/plain" {
		t.Fatal(w)
	}
}

// An in-memory driver checks the SQL API contract without a server.
type connector struct{}

func (connector) Connect(context.Context) (driver.Conn, error) { return connection{}, nil }
func (connector) Driver() driver.Driver                        { return dbDriver{} }

type dbDriver struct{}

func (dbDriver) Open(string) (driver.Conn, error) { return connection{}, nil }

type connection struct{}

func (connection) Prepare(string) (driver.Stmt, error) { return nil, errors.New("unexpected prepare") }
func (connection) Close() error                        { return nil }
func (connection) Begin() (driver.Tx, error)           { return nil, errors.New("unexpected transaction") }
func (connection) QueryContext(_ context.Context, q string, args []driver.NamedValue) (driver.Rows, error) {
	if q != "SELECT name FROM users WHERE id = ?" || len(args) != 1 {
		return nil, errors.New("bad query")
	}
	return &rows{empty: args[0].Value != int64(7)}, nil
}

type rows struct{ empty bool }

func (*rows) Columns() []string { return []string{"name"} }
func (*rows) Close() error      { return nil }
func (r *rows) Next(v []driver.Value) error {
	if r.empty {
		return io.EOF
	}
	v[0] = "Jo"
	r.empty = true
	return nil
}
func TestUserName(t *testing.T) {
	db := sql.OpenDB(connector{})
	defer db.Close()
	ctx := context.Background()
	if name, err := UserName(ctx, db, 7); err != nil || name != "Jo" {
		t.Fatal(name, err)
	}
	if _, err := UserName(ctx, db, 8); !errors.Is(err, sql.ErrNoRows) {
		t.Fatal(err)
	}
}
