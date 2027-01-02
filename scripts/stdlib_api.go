//go:build ignore

// List the exported names declared by a standard package. Run with the
// pinned Go compiler and compare this output on the three desktop targets.
package main

import (
	"encoding/json"
	"fmt"
	"go/importer"
	"go/token"
	"go/types"
	"io"
	"os"
	"os/exec"
	"sort"
)

func main() {
	if len(os.Args) != 4 {
		panic("usage: stdlib_api package GOOS GOARCH")
	}
	name := os.Args[1]
	list := exec.Command("go", "list", "-deps", "-export", "-json=ImportPath,Export", name)
	list.Env = append(os.Environ(), "GOOS="+os.Args[2], "GOARCH="+os.Args[3])
	list.Stderr = os.Stderr
	data, err := list.StdoutPipe()
	if err != nil {
		panic(err)
	}
	if err = list.Start(); err != nil {
		panic(err)
	}
	paths := map[string]string{}
	decoder := json.NewDecoder(data)
	for {
		var pkg struct{ ImportPath, Export string }
		err = decoder.Decode(&pkg)
		if err == io.EOF {
			break
		}
		if err != nil {
			panic(err)
		}
		paths[pkg.ImportPath] = pkg.Export
	}
	if err = list.Wait(); err != nil {
		panic(err)
	}
	imp := importer.ForCompiler(token.NewFileSet(), "gc", func(path string) (io.ReadCloser, error) { return os.Open(paths[path]) })
	p, err := imp.Import(name)
	if err != nil {
		panic(err)
	}
	result := map[string][]string{"callables": {}, "values": {}, "types": {}, "fields": {}}
	add := func(group, key string) { result[group] = append(result[group], key) }
	for _, key := range p.Scope().Names() {
		obj := p.Scope().Lookup(key)
		if !obj.Exported() {
			continue
		}
		switch v := obj.(type) {
		case *types.Const, *types.Var:
			add("values", key)
		case *types.Func:
			add("callables", key)
		case *types.TypeName:
			add("types", key)
			if v.IsAlias() {
				continue
			}
			t := v.Type().(*types.Named)
			for m := range t.Methods() {
				if m.Exported() {
					add("callables", key+"."+m.Name())
				}
			}
			switch u := t.Underlying().(type) {
			case *types.Struct:
				for field := range u.Fields() {
					if field.Exported() {
						add("fields", key+"."+field.Name())
					}
				}
			case *types.Interface:
				for m := range u.ExplicitMethods() {
					if m.Exported() {
						add("callables", key+"."+m.Name())
					}
				}
			}
		default:
			panic(fmt.Sprintf("unexpected object %s", obj))
		}
	}
	for _, keys := range result {
		sort.Strings(keys)
	}
	encoder := json.NewEncoder(os.Stdout)
	encoder.SetIndent("", "  ")
	if err = encoder.Encode(result); err != nil {
		panic(err)
	}
}
