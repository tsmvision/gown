# Gown language manual

**Version go1.27.5** · [Single-page HTML](gown-one-page.html) · [The example](../examples/counter.gown)

## Quick start

Gown uses Go-style declarations and Rust-style ownership and borrowing. Go code adapted to Gown follows Gown's rules for moves, storage and native calls. Pass small integers by value for calculations. Use `&` for a read-only borrow and `&mut` for exclusive access to the original.

```gown
package main

func next(n int) int {
	return n + 1
}

func bump(n &mut int) {
	*n = next(*n)
}

func main() {
	n := 40
	v := &n
	println(*v)
	bump(&mut n)
	p := &mut n
	bump(p)
	println(n)
}
```

The program prints **40** and **42**. The last use of `v` ends its shared borrow. Both calls to `bump` change the same counter, first through `&mut n` and then through `p`. Inside `bump`, `next(*n)` receives a copy of the integer. The assignment writes the result back to the original.

From the project root, use Rust and Cargo 1.68 or later, Make, and Clang with LLVM opaque pointer support.

```sh
make build
./target/debug/gown run examples/counter.gown
```

## Implemented syntax

For a prebuilt toolchain, follow the [installation guide](./install.md). This section covers the language accepted by Gown `go1.27.5`. The [release record](./go-release-progress.md) tracks the 32 work items for the pinned go1.27.5 source. Each full program starts with `package main`. Short fragments assume the surrounding declarations shown in the text. The design draft below has separate examples for future features.

### Source files and names

An executable has one entry package with one or more UTF-8 files and may import local source packages. Start with `package main`. Declare exactly one `func main()` with no parameters or result. Other functions can appear before or after it. File scope accepts constants, functions, structs, interfaces and methods. Imports precede these declarations. Library mode accepts a package name without an entry point.

Identifiers match `[A-Za-z_][A-Za-z0-9_]*` and are case-sensitive. Names such as `size2` and `_count` work. A lone `_` discards a constant group entry or a position in a multiple-result short declaration. It never introduces a name. Each block has a local scope. Only an `if` initializer may shadow a local or parameter. Types, functions and built-ins cannot be shadowed. Declare a local before reading it. The initializer is evaluated before its new name becomes available.

The parser reserves every word below. Reservation alone does not enable a feature.

```text
_       break     case       chan       const      continue
default defer     else       fallthrough for        func
go      goto      if         import     int        interface
map     mut       package    range      return     select
struct  switch    type       unsafe     var
bool    true      false      byte       extern     export
uint32  error     nil        string     int64
int8    int16     int32      uint8      uint16     uint64
float32 float64
```

`main` has a special entry signature and cannot be called by user code. `println`, `len`, `cap`, `make`, `delete` and `append` are built-ins. `true` and `false` are Boolean literals.

### Tokens and line breaks

Use spaces or tabs between tokens. The lexer accepts LF and CRLF. Outside a string, `//` consumes the rest of the line. Block comments are unsupported. These are all punctuation and operator tokens, with longer tokens recognized first.

```text
...  <<=  >>=  &^=  +=  -=  *=  /=  %=  &=  |=  ^=
:=  ++  --  ==  !=  <=  >=  &&  ||  <-  <<  >>  &^
<   >   !   =   +   -   *   /   %   &   |   ^
(   )   [   ]   {   }   ;   ,   .   :   @
```

Insert an implicit semicolon after an identifier (including a built-in name), a numeric or text literal, a field tag, `)`, `]`, `}`, `++` or `--` at the end of a line or file. Only the keywords `break`, `continue`, `fallthrough` and `return` count as terminators. The scanner recognizes `fallthrough` even though the parser reserves it. A line can continue after `var`, `if` or `&mut`. A blank or comment-only line adds no statement. Explicit semicolons separate statements on the same line. The last one before `}` is optional. Empty statements are rejected.

A single underscore may separate two decimal digits within the integer part, fraction or exponent. For example, `1_000`, `.1_2` and `1_2.5_0e+0_1` represent `1000`, `0.12` and `125.0`. A leading zero keeps decimal interpretation. [Invalid separators](../tests/fail/number-separator.gown) produce `E001` at the first misplaced underscore.

Keep the opening brace on the same line as the function signature. A line can continue after an operator or a comma. A trailing comma before `)` is invalid. Write `&mut n` with a boundary after `mut`. The lexer reads `&mutn` as a shared borrow of a name called `mutn`. Use `x - -y` for subtraction of a negative value because `x--` means decrement.

### Numbers and text

All [integer widths](../examples/widths.gown) are available for scalars, fields, fixed arrays and channel messages. `byte` aliases `uint8`. `int` and `int64` share the same signed 64-bit type on every target.

| Bits | Signed type | Range | Unsigned type | Range |
|---|---|---|---|---|
| 8 | `int8` | −128 to 127 | `uint8`, `byte` | 0 to 255 |
| 16 | `int16` | −32,768 to 32,767 | `uint16` | 0 to 65,535 |
| 32 | `int32` | −2,147,483,648 to 2,147,483,647 | `uint32` | 0 to 4,294,967,295 |
| 64 | `int64`, `int` | −9,223,372,036,854,775,808 to 9,223,372,036,854,775,807 | `uint64` | 0 to 18,446,744,073,709,551,615 |

A decimal integer literal uses `int` up through `9223372036854775807`. Larger literals through `18446744073709551615` use `uint64`. Larger magnitudes fail with `E001`. A unary minus can spell `-9223372036854775808` directly. An `int` constant can take the expected integer type if it fits. Use an explicit conversion such as `int16(x)` for a variable of a different width or signedness. `println` prints all widths in decimal.

The [compound assignments](../tests/pass/go-assign.gown) `+=`, `-=`, `*=` and `/=` update integers and floating-point values. Strings support `+=`. Integers also support `%=`, `&=`, `|=`, `^=`, `&^=`, `<<=` and `>>=`. Each operator is one token. Supply one writable destination and one value. The right operand follows the same type and shift-count rules as the binary operation. For example, `a[index()] &^= mask()` evaluates the index once, reads the element, calls `mask` once and clears the selected bits. A [shared reference](../tests/fail/assign-shared.gown) cannot be updated (`E202`).

Comparisons, division and right shifts use the operand's signedness. Variable arithmetic wraps at the operand width. For example, `var n uint32 = 4294967295` followed by `n++` gives zero. Constant overflow fails with `E106`. Conversions preserve the mathematical value. A [bad constant](../tests/fail/byte-width.gown) fails with `E102`. A [known invalid variable](../tests/fail/signed-width.gown) fails with `E105`. A dynamic conversion checks both sign and range as needed before discarding any bits.

`[]uint8` and `[]byte` describe the same owned buffer. A byte buffer read still returns `int`. Store or append a `byte` or an `int` in range. A fixed `[N]byte` array reads and writes `byte`. A conversion never moves or copies a backing buffer.

```gown
package main

func main() {
	var marker byte = 255
	data := []byte{marker}
	data[0] = marker &^ 15
	println(uint16(data[0]) << 8)
}
```

This prints `61440`. The current generic type sets and scalar callback signatures retain their existing `int`, `uint32` and `bool` choices. At the C boundary pass 8- and 16-bit values by reference or widen them to 32 bits. Narrow values passed directly across that boundary fail with `E301`.

For integers, `/` computes the quotient rounded toward zero and `%` computes the remainder. In the [division example](../examples/division.gown), `-17 / 5` gives `-3` and `-17 % 5` gives `-2`. A nonzero signed remainder has the sign of the dividend. A divisor known to be zero fails with `E107` before code generation. A zero discovered at runtime traps.

The [math/bits division functions](../tests/pass/go-bits-div.gown) accept the high and low words of an unsigned dividend and a divisor. `Div32`, `Div64` and `Div` return the quotient and remainder. If the divisor is no greater than the high word, the quotient cannot fit (`E106`). `Rem32`, `Rem64` and `Rem` allow an overflowing quotient. A known zero divisor fails with `E107` for all six functions. Dynamic errors trap before returning. Desktop word operations use `uint64`.

Dividing the minimum signed integer of any width by `-1` overflows in a constant expression (`E106`). With variable operands the quotient wraps to the same minimum. The remainder is zero in both cases.

Use `int(word)` or `int64(word)` to widen a `uint32` without changing its value. Use `uint32(n)` when `n` is in `0..=4294967295`. The [conversion example](../examples/conversions.gown) prints `2147483648`, `4294967295` and `0`. Each conversion evaluates its integer argument once. Converting to the same type preserves the value.

A constant such as `uint32(-1)` fails with `E102`. If the compiler can prove a local value out of range, the conversion fails with `E105`. Other signed inputs pass through a runtime range check before narrowing. An invalid input traps. Check the range first to handle a possible error in the program.

### Floating-point numbers

`float32` and `float64` use IEEE 754 binary32 and binary64. Decimal fractions and exponents such as `.5`, `2.`, `1.25e-3` and `1E6` default to `float64`. A literal in a `float32` context rounds directly to that precision. Each operation rounds to the nearest representable result, with ties to even. Gown keeps the declared precision in both constant evaluation and native arithmetic. Crossing between numeric variables of different types requires a conversion.

```gown
package main

func half(x float32) float32 {
	return x / 2
}

func main() {
	println(half(2.5))
	println(float32(16777217))
}
```

The program prints `1.25` and `16777216`. The [arithmetic example](../examples/floats.gown) also tests signed zero, infinities and NaN. Use `+`, `-`, `*`, `/` and the six comparisons. Bit operations, shifts and remainder require integers. A floating-point value can be a scalar variable, function argument, result or constant. Floating-point elements, record fields and C parameters remain unsupported.

If `z` is a positive zero held in a variable, `1.0 / z` gives positive infinity and `1.0 / -z` gives negative infinity. Dividing zero by zero gives NaN. Negative and positive zero compare equal. Every ordered comparison with NaN is false, and `!=` is true. The compiler preserves signed zeros, subnormals and nonfinite values at both optimization levels. A nonfinite constant fails with `E106` and division by zero in a constant expression fails with `E107`.

Use `float32(x)` or `float64(x)` to round at the indicated precision. An [integer conversion of a floating constant](../tests/fail/fractional-int.gown) requires an integral value in range. For variable input, discard the fractional part toward zero. A known nonfinite or out-of-range result fails with `E105`. Dynamically invalid values trap before conversion. `println` uses up to 9 significant digits for `float32` and 17 for `float64`. It prints `NaN`, `+Inf` and `-Inf` for special values.

**Text.** A double-quoted UTF-8 literal fits on one source line and can supply a map key or an argument to `println`, `errors.New` or `bytes.Buffer.WriteString`. The five escapes are `\n` for newline, `\r` for carriage return, `\t` for tab, `\"` for a quote and `\\` for a backslash. Embedded NUL is rejected. A percent sign is ordinary text.

```gown
package main

func main() {
	println("Gown\t\"100%\"")
	println(-4 + 9)
}
```

Each `println` call prints a number, string or error followed by a newline. Format strings with substitutions, runes and hexadecimal literals are outside this version.

### File constants

Declare a file constant with `const Name = expression`. Its initializer may refer to a later constant. Uppercase constants are visible through local imports, as in `config.Size`. The compiler evaluates all declarations, including unused ones. Each name has one value and no address. Initialize a variable with `n := Size` before taking a borrow or changing it.

Use decimal integers, floating-point literals, Booleans, constant names, parentheses, numeric conversions, arithmetic, comparisons and the Boolean operators `!`, `&&` and `||`. Constant arithmetic checks the range of the result type. An integer constant also fits a `uint32` context when its value is in range. Function calls, strings, explicit constant types and local constants are outside this subset.

```gown
package main

const Size = Last + 1
const Enabled = !(Size < 3)
const Last = 2
const MaxWord = 4294967295

func total(a &[Size]int) int {
	var sum int
	for i := 0; i < Size; i++ {
		sum = sum + a[i]
	}
	return sum
}

func main() {
	a := [Last + 1]int{10, 20, 12}
	if Enabled { println(total(a)) }
	println(a[Last])
	var word uint32 = MaxWord
	println(word)
}
```

This [example](../examples/constants.gown) prints `42`, `12` and `4294967295`. A fixed array length may be an integer constant expression from 0 through 65536. The compiler checks the length in signatures, declarations and literals. With `Size = 3`, the index `a[Size]` fails with `E104`. A cycle gives `E101` with a related declaration and overflow gives `E106`.

A group starts `iota` at zero. Every declaration advances it once, including a discarded `_` entry. The first entry requires an initializer. A later entry without `=` repeats the preceding expression with its own `iota` value. Each new group starts over. A standalone constant also uses zero. A group entry declares one name.

```gown
package main

const (
	Idle = iota
	Ready
	_
	Done
)

const (
	First = Base + iota * 2
	Second
	Third
)

const Base = 40
const Reset = iota

func main() {
	states := [Done + 1]int{10, 20, 30, 40}
	println(states[Idle])
	println(states[Ready])
	println(states[Done])
	println(First)
	println(Second)
	println(Third)
	println(Reset)
}
```

In this [group example](../examples/constant-groups.gown), `Idle`, `Ready` and `Done` are 0, 1 and 3. The second group produces 40, 42 and 44. If an omitted initializer overflows, the compiler points to the failing entry and shows the original expression with the current value of `iota`.

### Functions and returns

Write `func name(parameters)`, optionally followed by one result type or a parenthesized result list, then a body in braces. Put names before types. Adjacent names can share a type, as in `a, b int`. Each group takes a value `T`, a shared borrow `&T` or an exclusive borrow `&mut T`. Calls are positional and must supply exactly the declared number of arguments.

```gown
package main

func main() {
	println(sum(6, 7))
	show()
}

func sum(a, b int) int { return a + b }

func show() {
	println("done")
	return
}
```

Every path through a function with results must return all declared values in order. Returning in both arms of an `if` suffices. A loop can fall through for this check. A function without a result can use bare `return` or fall off the end. An empty body is valid only without a result. An unconditional transfer ends its block. A call may discard a result. Arithmetic accepts calls that return `int` or `uint32`. A bare expression such as `x + 1` is invalid as a statement.

The compiler collects signatures before checking bodies. This permits forward calls and recursive calls between ordinary functions. Use a terminating condition to bound recursion.

A named free function may take a final variadic parameter. In `func sum(values ...int) int`, `values` is an owned `[]int`. Call `sum()` for an empty slice or `sum(1, 2, 3)` to pack three integers. Fixed arguments come first. Each expression runs once from left to right. See the [running example](../examples/variadic.gown).

Use `sum(xs...)` to transfer one existing slice without copying. The caller cannot [read it after the call](../tests/fail/variadic-moved.gown). A deferred call takes ownership at registration. A borrowed view cannot supply the owner. Mixing individual trailing values with an expanded slice fails with `E102`.

The supported elements are `int`, `int64`, `byte`, `uint8`, `string`, `[]int`, `[]int64`, `[]byte` and `[]uint8`. A parameter such as `chunks ...[]byte` owns a `[][]byte`. Each supplied buffer moves into the collection, including when the function returns a scalar. The same checks apply as in a slice literal. A final `parts ...string` parameter owns a `[]string`. Each named string moves into the slice. To keep `name`, pass `strings.Clone(name)`. Use the `alloc` or `std` profile. Methods, interfaces, generic declarations, function literals and C signatures do not yet accept variadic parameters.

### Multiple results and error values

Write multiple result types in parentheses after the parameters. An explicit return supplies one expression per result or a single call that provides the complete ordered list. `return decode(data)` evaluates the call once and forwards both results if their types match the enclosing signature. `n, err := decode(data)` binds both results to fresh names for further processing. A multiple-result call cannot share a return list with other expressions. See the [owner forwarding example](../tests/pass/results.gown). A call statement discards all its results. Each owned result moves to its new binding or is released if discarded. Borrowed views require a single result. C functions allow at most one result. Generic functions can return multiple scalars.

Use `_` for a result you do not need. In `_, values, _ := produce()` the call runs once. The two discarded owners run cleanup in reverse result order before the next statement. The middle result belongs to `values`. Each nonblank name must be new and at least one is required. To discard every result of a call, write `produce()` as a statement. See the [complete example](../examples/discard-results.gown).

Named results are zero-initialized local variables. Put all names and types in parentheses, even for one result. `func bounds() (low, high int)` declares two integer results. `func packet(code int) (data []byte, err error)` starts with an empty buffer and `nil`. A bare `return` reads those variables in declaration order. An explicit `return data, nil` supplies the returned values directly. Every path must still return.

```gown
package main

func bounds() (low, high int) {
    high = 42
    return
}

func main() {
    first, last := bounds()
    println(first)
    println(last)
}
```

In the [buffer example](../examples/named-results.gown), a bare return transfers the named buffer to the caller. On an explicit return of another buffer, the previous owner is released. A moved result must be reinitialized on every path to a bare return. A bare return also fails when an inner binding hides a result name. Use distinct names for parameters and results. Keep borrowed results and imported C prototype results unnamed.

An `if` initializer such as `if err := read(); err != nil { return err }` evaluates the right side in the surrounding scope. The new names are visible in the condition and both branches. An initializer may hide outer scalar or error bindings. It cannot hide an owner or a view. The outer bindings become visible again after the conditional.

For a [multiple-result initializer](../examples/if-results.gown), use `if v, ok := m["count"]; ok { println(v) }` or `if _, found := slices.BinarySearch(values, key); found { return }`. The initializer runs once. Any owners still held by its bindings are cleaned up when control leaves the conditional, including a return or a jump out of the block.

An `error` value is a copyable status. Its zero value is `nil`. Use `err != nil` to test for failure. Import `"errors"` for `errors.New("message")`, which gives a non-nil error backed by a text literal. Import `"fmt"` for `fmt.Errorf("read: %w", err)`. The literal must end in a single `%w` without other percent signs. A non-nil result keeps the original cause, any input offset and the latest prefix. `errors.Is` compares the causes and their offsets. `println(err)` prints the prefix, cause and any input offset, or `<nil>` for success. Wrapping `nil` preserves `nil`.

`int64` and `int` name the same signed type. A struct field can hold any integer, `string`, `[]byte`, `[]int`, a slice of strings, buffers or earlier owning records, a named field of an earlier ordinary record or an exported record from an imported package or an `os.File` handle. For example, `type Line struct { Start Point; End Point }` stores two separate points. A plain point copies by value. Naming a field keeps its keys inside that field. Put a tag such as `json:"id"` between backticks to specify a JSON key for one field. Keys must be unique and nonempty. Use letters and decimal digits from Unicode 17.0.0 or any of the characters in `!#$%&()*+-./:<=>?@[]^_{|}~`. For example, `json:"text/html%"` and `json:"色は匂へど"` are valid. Spaces, commas, quotes and backslashes produce `E002` at the tag. A duplicate key produces `E101`. A vertical bar belongs to the key and remains in the field path of a decoding error. Untagged fields use their exact names.

Embed an earlier record by writing just its type name. In `type Envelope struct { Payload }`, the field has the name `Payload`. If `Payload` declares `Bytes []byte`, then `Envelope{Bytes: data}` constructs the same value as `Envelope{Payload: Payload{Bytes: data}}`. The first form uses a promoted key. A direct field wins. Otherwise the shallowest unique embedded field wins. Use explicit inner literals for ties. Named fields such as `Body Payload` keep their own scope.

[Initializer expressions](../tests/pass/promoted.gown) run in source order, including moves. Omitted fields keep their zero values. A key cannot overlap an earlier key or specify both a parent and a child. Imported keys must be public along the entire embedding path. Read the result through the embedded name, for example `p := &envelope.Payload`. This rule applies to literal keys. It does not promote methods or change JSON keys. Embed a plain scalar record or an earlier owning record without files or custom cleanup. Native records can embed earlier `@repr(C)` records.

A struct with an owning field or an `@drop` annotation moves as a unit. Use `println(p.Name)`, `len(p.Name)`, `p.Name == "Jo"` or `r := &p.Name` to read a field. Replacing a field releases its previous value. Moving an individual owning field fails with `E205`. See the [owned record example](../tests/pass/owned-record.gown).

Import `"encoding/json"` to use `json.Unmarshal(data, &mut dst)`. Use an `int`, `int64`, `uint32`, `string`, supported collection or data struct as the destination. A struct can contain these integers, owned strings, buffers, owner slices and earlier owning records. An [unsigned destination](../examples/json-uint32.gown) accepts decimal values from 0 through 4294967295. A minus sign, even in `-0`, or a larger value returns a decoding error. Signed destinations accept `-0`. The decoder borrows the input. A read-only destination fails compilation. The call replaces the destination only after validating the entire input, including trailing whitespace. A decoding error leaves its old value intact.

Object keys must match the field names or their JSON tags. Missing fields take their zero values. For repeated keys the last value wins. Strings support JSON escapes and Unicode surrogate pairs and must contain valid UTF-8 without NUL. Unknown struct keys, floats, Booleans and `null` return an error. Decoded strings own their storage and survive the input buffer.

`json.UnmarshalRequired(data, &mut dst)` additionally requires every declared field, including nested fields. The input is borrowed. A failed conversion releases all temporary owners and leaves the old destination intact. A buffer, map, owner slice or string destination must be the whole owner or a field of an owned record. A writable slice view cannot replace the original allocation.

`data, err := json.Marshal(value)` borrows its input and returns an owned byte slice and a status. Use a named value, field or string literal. A record codec belongs in the package declaring the type. The [two-package converter](../examples/convert/main.gown) reads `input.json` and only writes `output.json` after validation. Its [configuration package](../examples/convert/config/convert.gown) handles both directions.

| Gown value | JSON rule |
|---|---|
| `int`, `uint32`, `string` | Decimal integers or escaped UTF-8 text. No embedded NUL. |
| Data record | Object in declaration order with exact field or tag names. Exclude file handles and custom cleanup. |
| `[N]int` | Exactly N array elements. |
| `[]int`, `[]byte` | Integer arrays. Bytes must fit 0 through 255. |
| Slice of strings, buffers or eligible owning records | Array of independently owned elements. |
| `map[string]V` | Object with keys sorted by UTF-8 bytes for output. Values must be supported by both the map and JSON rules. |

An empty collection encodes as `[]` or `{}`. Duplicate object keys use their last value. A fixed array or map may be the top-level value. Existing field-type restrictions still apply.

```gown
package main
import (
    "encoding/json"
    "errors"
    "fmt"
)

type Config struct { Name string }

func main() {
    var config Config
    data := []byte{123, 125}
    err := json.UnmarshalRequired(data, &mut config)
    var issue json.DecodeError
    if errors.As(fmt.Errorf("config: %w", err), &mut issue) {
        println(issue.Path())
        println(issue.Kind())
    }
}
```

The example prints `$.Name` and `1`. `errors.As` checks the underlying cause even after `fmt.Errorf` adds a literal prefix with `%w`. It writes a `json.DecodeError` only on a match. The zero target has an empty path and kind 0. Kind 1 means a required field was absent, 2 marks an invalid value and 3 marks malformed structure. `Path()` returns owned text. Paths identify schema fields, using `[]` for an array item and `.*` for a map value. They omit individual indexes and key contents. The original scalar integer `Unmarshal` retains its existing untyped errors. Use `UnmarshalRequired` for typed scalar diagnostics.

```gown
package main

import "encoding/json"

func decode(data &[]byte) (int, error) {
	var n int
	err := json.Unmarshal(data, &mut n)
	return n, err
}

func main() {
	data := []byte{52, 50}
	n, err := decode(data)
	if err != nil {
		return
	}
	println(n)
	println(len(data))
}
```

This prints `42` and `2`. The original byte buffer is still available after decoding.

### Decoding a tagged record

The following [program](../examples/load-user.gown) reads the [fixture](../tests/data/user.json) and prints `7` and `Jo`. The returned name remains valid after `data` goes out of scope.

```gown
package main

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

func main() {
	user, err := LoadUser("tests/data/user.json")
	if err != nil {
		println(err)
		return
	}
	println(user.ID)
	println(user.Name)
}
```

### Choosing an output destination

```gown
package main

import "fmt"

func main() {
    name := "items"
    fmt.Println(name, 3, true)
    bytes := []byte{35}
    bytes = fmt.Appendf(bytes, "%04d", 7)
    fmt.Println(name, len(bytes))
}
```

The lines are `items 3 true` and `items 5`. Printing borrows `name`. Appending takes ownership of `bytes` and returns the replacement.

| Destination | Plain | With newline | Integer format | Return |
|---|---|---|---|---|
| New text | Sprint | Sprintln | Sprintf | Owned string |
| Existing byte buffer | Append | Appendln | Appendf | Updated byte owner |
| Exclusive writer | Fprint | Fprintln | Fprintf | Byte count and error |
| Standard output in std | Print | Println | Printf | Byte count and error |

For plain and newline calls, direct arguments can mix `int`, `bool` and borrowed strings. Plain calls add a space between adjacent non-string arguments. Newline calls separate all arguments and add a final newline. The compiler evaluates each expression once. An expanded `[]int` moves as a unit. Calls using the mixed argument path must be synchronous.

Use `n, err := fmt.Fprintf(&mut w, "%d", value)` with a writer that implements `Write(&[]byte) (int, error)`. One call passes the entire rendered byte slice. A partial count and error reach the caller unchanged. A negative count or a count above the slice length returns zero and an error. Append operations preserve any existing binary prefix. Standard output uses a fixed native format with a byte limit of 2,147,483,647 per call. A failed write reports an error.

### Integer formatting

In `alloc` or `std`, import `"fmt"` and pass signed integers. Each function returns an owned UTF-8 string. `fmt.Sprint(10, -2)` returns `"10 -2"`. `fmt.Sprintln` appends a newline. `fmt.Sprintf(format, args...)` borrows the format and takes ownership of the expanded `[]int`. Individual integer arguments also work.

| Call | Result |
|---|---|
| `fmt.Sprintf("%b", int64(-1 << 63))` | A minus sign, a 1 and 63 zeros |
| `fmt.Sprintf("%#x %04d", 42, 7)` | `"0x2a 0007"` |
| `fmt.Sprintf("%*.*d", 8, 4, 42)` | `"    0042"` |
| `fmt.Sprintf("%d%%", 45)` | `"45%"` |

Use `%b`, `%o`, `%d`, `%v`, `%x` or `%X`. The flags are `#`, `0`, `+`, `-` and space. An asterisk takes the next integer as the width or precision. Missing or extra arguments and invalid verbs produce diagnostic text in the result. A width or precision with magnitude above 1,000,000 produces `%!(BADWIDTH)` or `%!(BADPREC)` to bound padding. A wrong argument type fails during compilation. Mixed arguments in formatted calls, rune formatting and scanning remain open. See the [integer cases](../tests/pass/go-fmt.gown).

### Checking local paths

```gown
package main

import (
    "fmt"
    fp "path/filepath"
)

func main() {
    fmt.Println(fp.IsLocal("a/../b"))
    name, err := fp.Localize("assets/icons")
    if err == nil { println(fp.ToSlash(name)) }
}
```

This prints `true` and `assets/icons`. In `alloc` or `std`, both calls borrow a string. `IsLocal` checks a nonempty relative name and rejects any parent that would take it above the starting directory. It can accept redundant components. `Localize` first requires [a valid slash-separated path](#file-system-paths-and-modes), so `a/../b` fails. It returns an owned host path and `nil` on success or an empty string and an `invalid path` error on failure.

On Windows, `IsLocal` treats both separators as native and rejects colons and reserved device names. `Localize` also rejects a literal backslash in the input. For a device name with a suffix the result follows the installed Windows version. Neither call opens a file or follows symbolic links. These lexical checks cannot establish where a symbolic link points.

### File system paths and modes

```gown
package main

import "io/fs"

func main() {
    if fs.ValidPath("assets/icons") {
        dir := fs.FileMode(fs.ModeDir | 493)
        println(dir.String())
    }
}
```

This prints `drwxr-xr-x`. In `alloc` and `std`, `fs.ValidPath(name)` borrows a string. It accepts `.` for the root and rejects empty components, `.` and `..` inside a path. Only `/` separates components, including on Windows. A colon or backslash is ordinary text. A valid name can still be unsuitable for the host filesystem. Gown strings already exclude NUL and invalid UTF-8.

`fs.FileMode(bits)` wraps a `uint32`. Use `m.Bits` for the raw word. `IsDir()` tests `ModeDir`. `IsRegular()` checks that no `ModeType` bit is set. `Perm()` and `Type()` return modes with only the `ModePerm` or `ModeType` bits. `String()` returns an independent string with the flags in Go order followed by nine permission characters. The example uses decimal 493 for octal 755.

### Strings and host files

Import `"unicode/utf8"` in `alloc` or `std`. The [UTF-8 examples](../tests/pass/go-utf8.gown) use integer code points and borrowed inputs.

- `r, size := utf8.DecodeRune(p)` reads the first code point in a byte slice. `DecodeLastRune` reads the last. Empty input returns `RuneError, 0`. A malformed sequence consumes one byte. `FullRune` distinguishes incomplete input from a complete result, including a known error. Use `RuneCount` to count and `Valid` to reject overlong encodings, surrogates and code points above U+10FFFF.
- For strings use `DecodeRuneInString`, `DecodeLastRuneInString`, `FullRuneInString`, `RuneCountInString` and `ValidString`. Gown guarantees complete, NUL-free UTF-8 strings. A valid byte slice can still contain NUL. `bytes.Buffer.ReadString` returns an error on NUL or malformed text. `ReadBytes` preserves the original bytes.
- `n := utf8.EncodeRune(&mut dst, r)` writes one encoding. Allocate `utf8.UTFMax` bytes to fit any result. `utf8.ValidRune(r)` accepts 0 through `MaxRune` except the surrogate range U+D800–U+DFFF. Other integers encode as `RuneError`. A provably short destination fails with `E104`. `RuneLen` returns the width in bytes or -1 for an invalid scalar. `RuneStart(b)` tests whether the byte can begin a sequence. `RuneSelf` is 128.

Import `"unicode"` in any profile for Unicode 17.0.0. Use `unicode.IsLetter`, `IsDigit`, `IsLower`, `IsUpper`, `IsTitle`, `IsMark`, `IsNumber`, `IsPunct`, `IsSymbol`, `IsControl`, `IsPrint` and `IsGraphic` with one `int` code point. Each returns `bool` and accepts the same callback position as `unicode.IsSpace`. For example, `strings.IndexFunc("A๐", unicode.IsDigit)` returns byte offset `1`. `IsNumber` also accepts fractions and Roman numerals. `IsGraphic` includes all Unicode space separators. `IsPrint` includes only ASCII space among the separators.

`unicode.IsSpace(r)` follows the 25 Unicode white space characters. U+180E stays in the input. `strings.Fields`, `strings.TrimSpace` and `bytes.TrimSpace` use this same set. Pass an integer code point to `unicode.ToUpper(r)`, `unicode.ToLower(r)` or `unicode.ToTitle(r)`. For example, `unicode.ToLower(65)` returns `97`. Use `unicode.To(kind, r)` with `unicode.UpperCase`, `unicode.LowerCase` or `unicode.TitleCase`. Each result is one `int`. An unknown case returns `unicode.ReplacementChar`. An unmapped integer is preserved. The package also exports `MaxRune`, `MaxASCII`, `MaxLatin1`, `MaxCase` and `UpperLower`.

An owned `string` holds immutable UTF-8 bytes. `var s string` starts empty. Assigning a string to another name, returning it or passing it by value transfers ownership. Pass a named string or a literal to a parameter such as `path &string` for shared access. A literal used directly as a shared argument has static storage.

A [function returning `&string`](../examples/text-views.gown) lends text from its one borrowed input. Return the input, a string field of a borrowed record or another call with the same origin. The result is read-only. Bind it with `:=`, call a reader, print it, take its byte length or copy its bytes into a buffer.

```gown
package main

import "strings"

func view(s &string) &string { return s }

func main() {
    text := "aλb"
    v := view(text)
    println(len(v))
    saved := strings.Clone(v)
    text = "new"
    println(saved)
}
```

This prints `4` and `aλb`. The view uses the original storage until its last use. Replacing or moving `text` earlier gives `E201`. A literal argument such as `view("abc")` has static storage. Bind a call that produces an owned string to a local before lending it. An escaping local or a view of an owned temporary gives `E205`.

`unicode.SimpleFold(r)` returns the next equivalent code point in increasing order and wraps to the first. For example, `K` becomes `k`, then `K`, then `K`. `strings.EqualFold(s, t)` compares borrowed text one code point at a time using those cycles. `strings.EqualFold("K", "k")` returns `true` and `strings.EqualFold("ß", "ss")` returns `false`. The comparison leaves both inputs intact and performs no normalization.

`strings.ToUpper(s)`, `strings.ToLower(s)` and `strings.ToTitle(s)` map every code point to its Unicode 17.0.0 simple case. `ToTitle` applies to each character. `strings.Title(s)` maps the first character of each word and preserves the rest. For example, `strings.Title("my_app-test")` returns `"My_app-Test"`. ASCII letters, digits and underscores keep a word together. Among non-ASCII characters only Unicode 17.0.0 white space starts a new word. Use `strings.Map(f, s)` with `func f(r int) int` for a custom transform. A negative result drops the character. Zero, a surrogate or a value above `unicode.MaxRune` becomes the replacement character so the result remains NUL-free UTF-8. The input is borrowed. Even an unchanged [result](../tests/pass/go-case.gown) has an independent owner.

Search borrowed text by code point with `strings.IndexRune(s, r)` and `ContainsRune`, by set with `IndexAny(s, chars)`, `LastIndexAny` and `ContainsAny`, or by a `func(int) bool` predicate with `IndexFunc(s, test)` and `LastIndexFunc`. Positions are byte offsets. For example, `strings.IndexAny("λ猫", "猫")` returns 2. An unsuccessful search returns -1. The tagged ASCII fast path converts negative integer arguments to their low byte.

Use `strings.FieldsFunc(s, test)` to split on matching characters and return independent nonempty fields. `strings.Trim(s, chars)`, `TrimLeft` and `TrimRight` strip a set of code points and return an owned string. `strings.TrimFunc(s, test)`, `TrimLeftFunc` and `TrimRightFunc` return shared views of the one text input. Keep its owner alive through the last use or take an explicit copy with `strings.Clone`.

`strings.Repeat(s, count)` returns `count` copies of the borrowed text. `strings.Replace(s, old, replacement, n)` replaces up to `n` non-overlapping matches. A negative `n` replaces all matches. An empty pattern matches before each code point and at the end. For example, `strings.Replace("λ猫", "", ".", 2)` returns `".λ.猫"`. Each result has independent storage even if the contents stay the same.

`parts := strings.Split(s, sep)` returns an owned `[]string`. `strings.SplitAfter(s, sep)` keeps each separator with the previous piece. Add a final limit to `SplitN` or `SplitAfterN`. A negative limit keeps all pieces, zero returns an empty list and a positive limit leaves the remaining text in the last piece. An empty separator splits at Unicode code points. `strings.Fields(s)` omits empty pieces and splits on runs of whitespace. `strings.Join(parts, sep)` borrows both arguments and returns independent text. Changing a piece leaves the input and any earlier join intact.

Use `copy := strings.Clone(s)` to get a separate owner. The signature is `func Clone(text &string) string`. A literal, an owner or a shared reference can supply the input. A nonempty result owns a UTF-8 copy. An empty result needs no allocation. In the [clone example](../examples/string-clone.gown), replacing the original leaves the copy of `λ猫` intact with a length of five bytes.

Use `s[low:high]` to borrow [part of a string](../examples/text-slices.gown). The offsets count UTF-8 bytes. The lower bound defaults to zero and the exclusive upper bound defaults to `len(s)`. Both must be code point boundaries, including for an empty slice.

```gown
package main

func part(s &string, lo, hi int) &string { return s[lo:hi] }

func main() {
    text := "xλ猫y"
    middle := part(text, 1, 6)
    println(middle)
    println(middle[:2])
    println(middle[2:])
}
```

The three lines are `λ猫`, `λ` and `猫`. The view shares the original storage. Use `strings.Clone` for an independent result. A known invalid interval or an endpoint inside a code point gives `E104`. For example, `text[:2]` would split `λ`. Unknown bounds are checked at runtime before the view becomes available. A writable string slice gives `E202`.

When appending to a byte buffer, the compiler can track both previously written bytes and each new value. In a [cloned prefix](../tests/fail/byte-append-search.gown), the first appended byte occupies the position immediately after that prefix. The source's suffix remains separate. An [indexed write](../tests/fail/byte-neighbor.gown) leaves neighboring zeros intact. In this [clone example](../tests/fail/byte-append.gown), appending zero to a two-byte copy sets position 2 to zero even though the next byte in the source is 255. Dividing by the appended value fails with `E107`.

Every initialized byte of `x := make([]byte, n)` starts at zero. Reading `x[i]` still requires a valid index. A division by an unchanged byte fails with `E107`, even through a shared slice or an independent clone. [This program](../tests/pass/zero-byte.gown) updates the original and the clone separately.

A byte read produces an `int` from 0 through 255. When both the bytes and the index are known, the compiler uses the value to check later indices, arithmetic and byte stores. In [this example](../tests/pass/byte-values.gown) the two bytes of `λ` give 206 and 187. A saved byte retains its value after a write to the source.

The [string operators](../tests/pass/go-string-ops.gown) borrow both inputs. `full := first + last` produces an independent UTF-8 string. `s += suffix` replaces the owned value after reading both sides. `s += s` is valid. Updating an owned string field or a string map entry works the same way. A missing entry starts empty. A map write moves a named string key. A [live view](../tests/fail/string-append-loan.gown) prevents replacement (`E201`).

String order uses unsigned UTF-8 bytes. `"a" < "ab"`, `"z" < "λ"` and `"λ" <= "λ"` are true. Results from calls, shared slices and concatenations can participate in comparisons. Use a named owner when a later operation needs a view of the result. String addition in a constant declaration remains unsupported.

For a named string or string reference `s`, `len(s)` counts bytes and `s[i]` reads one byte as an `int`. `println(s)` borrows the string. Use `==` or `!=` with string names, fields, literals and [call results](../tests/pass/string-results.gown). For example, `html.EscapeString(s) == want` borrows `want` and releases the escaped result after comparison. Each call runs once in left-to-right order. A borrowed result keeps its source live through the comparison. Strings have no `cap` and their individual bytes cannot be changed or borrowed. Use `[]byte` for mutable contents. Map writes transfer a named string key. `errors.New` takes a text literal.

On Windows, Linux and macOS, `import "os"` provides `os.ReadFile(path)` in the `std` profile. It borrows the path and returns an owned `[]byte` and an `error`. An empty file succeeds with length zero. A failed read or close returns an empty buffer and a non-nil error. Import `"errors"` and use `errors.Is(err, os.ErrNotExist)` to distinguish a missing file.

The `os` package exposes `ErrInvalid`, `ErrPermission`, `ErrExist` and `ErrNotExist`. Use `os.IsPermission(err)`, `os.IsExist(err)` and `os.IsNotExist(err)` to inspect the cause of a failed open. The predicates preserve a cause wrapped with `fmt.Errorf("load: %w", err)`. A nil error or a new error with the same message returns false. Windows access denial and Unix `EACCES` or `EPERM` match `os.ErrPermission`.

```gown
package main

import (
	"encoding/json"
	"errors"
	"os"
)

func readNumber(path &string) (int, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return 0, err
	}
	var n int
	err = json.Unmarshal(data, &mut n)
	return n, err
}

func main() {
	path := "tests/data/answer.json"
	n, err := readNumber(path)
	if errors.Is(err, os.ErrNotExist) {
		println("missing file")
		return
	}
	if err != nil {
		println("read or decode failed")
		return
	}
	println(n)
	println(path)
}
```

Run from the project root with the [sample file](../tests/data/answer.json). The program prints `42` and `tests/data/answer.json`. The caller still owns `path` after the call.

### Borrowed interfaces

`read := counter.Read` binds the receiver once. Call `read()` before mutating `counter`. A shared receiver borrows it until the last use of `read`. An exclusive receiver reserves write access for that interval. A value receiver copies a scalar record or moves an owner into the binding. Calling a method that consumes that owner twice fails. Use a concrete argument such as `pick := box.Pick[int]` when binding a generic method.

In [the method value example](../tests/pass/method-value.gown), `add := c.Add` borrows `c` exclusively. `relay(add, 1)` forwards the callback to a local function. A borrowed method can serve as a synchronous scalar callback when the compiler can check the Gown bodies in the same package. It cannot escape into a task, a deferred registration or a foreign function pointer. Binding a method of a borrowed interface keeps its receiver alive. A smaller interface can take a subset of methods with identical permissions and signatures.

Declare at least one method. The default receiver is shared. Use `mut` for a method that needs exclusive access. The caller passes the original record to a parameter of type `&I` or `&mut I`. Method names, receiver permissions, parameter types and modes, and the result list must match. Parameter and result names may differ. No registration is needed.

```gown
package main

type Counter interface {
    Value() int
    mut Add(n int)
}

type Sum struct { N int }
func (s &Sum) Value() int { return s.N }
func (s &mut Sum) Add(n int) { s.N = s.N + n }

func report(c &Counter) { println(c.Value()) }
func update(c &mut Counter) { c.Add(42) }

func main() {
    var sum Sum
    update(&mut sum)
    report(sum)
}
```

This prints `42`. The body of `report` may call `Value`. Calling `Add` there fails with `E203`. A larger interface can provide the methods of a smaller one. Across packages use exported methods. A designated cleanup method cannot satisfy an interface.

A method may return `&string`, `&[]byte` or `&[]int` borrowed from its receiver when it has no other borrowed input. The [label example](../examples/interfaces.gown) reads a string through the interface and updates its owner after the last use. A live view prevents a conflicting write. Interfaces are borrowed parameters. Returning an interface by value, storing it in a field or sending it to a detached task would let the borrow escape and fails at compile time.

### TCP streams

Import `"net"` under the std profile. The following program binds a loopback listener to an available port, prints its address and waits up to one second for a client.

```gown
package main
import (
    "net"
    "time"
)
func main() {
    l, err := net.Listen("tcp", "127.0.0.1:0")
    if err != nil { println(err); return }
    defer l.Close()
    println(l.Addr())
    start := time.Now()
    l.SetDeadline(start.Add(time.Second))
    c, problem := l.Accept()
    if problem != nil { println(problem); return }
    defer c.Close()
    c.SetDeadline(start.Add(2 * time.Second))
    p := []byte{42}
    n, failure := c.Write(p)
    if failure != nil { println(failure); return }
    println(n)
}
```

| Call | Result and permissions |
|---|---|
| `net.Listen(network, address)`, `net.Dial(network, address)` | Return a `net.Listener` or `net.Conn` owner and an error. Check the error before using the handle. |
| `l.Addr()`, `l.Accept()` | Borrow the listener to get an owned address string. Accept requires exclusive access and returns a connection and an error. |
| `c.Read(&mut data)`, `c.Write(data)` | Borrow the connection exclusively. A read exclusively borrows its output and returns the available prefix. A write borrows its input until it finishes or fails. Both return a byte count and an error. |
| `l.SetDeadline(at)`, `c.SetDeadline(at)` | Set an absolute deadline for accepts or both directions of I/O. The socket converts calendar times to the monotonic clock when you set the deadline. `c.SetReadDeadline(at)` and `c.SetWriteDeadline(at)` affect one direction. Each returns an error. |
| `net.DialContext(ctx, network, address)`, `l.AcceptContext(ctx)`, `c.ReadContext(ctx, &mut data)`, `c.WriteContext(ctx, data)` | Borrow a context during the operation and observe cancellation while waiting. |
| `l.Close()`, `c.Close()` | Consume the owner and return a status. Use `defer` for cleanup on function exit. |

Use `"tcp"` or `"tcp4"`, an IPv4 literal or `localhost` and a decimal port. An empty host listens on all IPv4 interfaces and dials loopback. Only listeners accept port 0. Use `127.0.0.1:0` to limit a test to the local machine. DNS lookup, IPv6, UDP and TLS are outside this release.

`start.Add(d)` returns a new `time.Time`. A zero `time.Time` clears a deadline. Expiration returns `context.DeadlineExceeded` and cancellation returns `context.Canceled`. Process the completed prefix even on error. An orderly disconnect returns `io.EOF` on a nonempty read. The [framed echo example](../examples/tcp.gown) moves a connection to a worker and loops over short reads via `io.Reader`. Connections also implement `io.Writer`.

### Hexadecimal buffers and strings

Import `"encoding/hex"` in `alloc` or `std`. Use `hex.EncodedLen(n)` for twice the input length and `hex.DecodedLen(n)` for half rounded toward zero. `hex.Encode(&mut dst, src)` writes lowercase hexadecimal digits and returns the number of bytes written. `hex.Decode(&mut dst, src)` accepts upper and lower case and returns `(int, error)`. Each destination must be exclusive and separate from the source. A provably short destination gives `E104`.

```go
package main

import "encoding/hex"

func main() {
	data, err := hex.DecodeString("476F776E")
	if err == nil { println(hex.EncodeToString(data)) }
}
```

The example prints `476f776e`. `hex.Dump(data)` returns an owned string with an eight-digit hexadecimal offset, two groups of eight bytes and an ASCII column on each line.

`hex.Decode` returns the number of complete pairs written before an error. `hex.DecodeString` returns the same prefix as an owned buffer. A final valid digit without a partner produces `hex.ErrLength`. An invalid digit takes priority, even in the last position. Use `var bad hex.InvalidByteError` and `errors.As(err, &mut bad)` to obtain the offending byte with `int(bad)`. `bad.Error()` returns an owned message with the hexadecimal value and a quoted character when printable.

`hex.AppendEncode(dst, src)` and `hex.AppendDecode(dst, src)` take ownership of the destination and borrow the source. The first returns a new owner. The second returns the new owner and an error, preserving the original contents and any successfully decoded prefix.

For hexadecimal streams, `hex.NewEncoder(&mut writer)` returns a local writer and `hex.NewDecoder(&mut reader)` returns a local reader. Use them directly or pass an exclusive borrow to `io.CopyBuffer` or `io.ReadAll`. The original stream becomes available again after the adapter's last use. Neither adapter closes it.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "io"
    "strings"
)

func main() {
    src := strings.NewReader("414243")
    reader := hex.NewDecoder(&mut src)
    data, err := io.ReadAll(&mut reader)
    if err != nil { return }
    var out bytes.Buffer
    writer := hex.NewEncoder(&mut out)
    n, issue := writer.Write(data)
    if issue == nil { println(n); println(out.String()) }
}
```

This prints `3` and `414243`. A lone final digit causes `io.ErrUnexpectedEOF`. An invalid final digit preserves `hex.InvalidByteError`. The reader returns complete pairs before exposing a pending input error. The writer reports complete input bytes and retains its first output error. [Tests](../tests/pass/go-hex-stream.gown) include split digits and partial writes.

For streaming output, `d := hex.Dumper(&mut writer)` borrows an `io.Writer` exclusively until the last use of `d`. Use `n, err := d.Write(data)` with a byte slice. Call `err = d.Close()` to flush a partial row. Both `&mut d` and `&mut buf` for a `bytes.Buffer` can supply `io.Writer`. The writer stays open. The dumper stays in its declaring scope. A short write or writer error stops output and subsequent calls return the first error. Closing twice is safe. Writing after close fails.

### Replacing regular expression matches

Name a group with `(?P<key>...)` or `(?<key>...)`. A name has one or more ASCII letters, digits or underscores. `re.SubexpNames()` returns an owned list beginning with the empty name for the whole expression. `re.SubexpIndex(name)` returns the first group's number, or `-1` for an empty or unknown name.

```gown
package main

import (
	"bytes"
	"regexp"
)

func tag(src &[]byte) []byte {
	out := bytes.Clone(src)
	return append(out, 33)
}

func main() {
	re, err := regexp.Compile("(?<key>[a-z]+)=(?P<value>[0-9]+)")
	if err != nil { return }
	println(re.ReplaceAllString("age=42", "${value} ($key)"))
	data := bytes.NewBufferString("age=42")
	out := re.ReplaceAllFunc(data.Bytes(), tag)
	println(len(out))
}
```

This prints `42 (age)` and `7`. A replacement template accepts `$0` for the full match, `$1` or `${1}` for the first capture, named references and `$$` for a dollar sign. The longest possible name is read, so use `${1}x` to append a literal x. Missing groups expand to empty text. Duplicate names use the first matching group.

| String input | Byte input | Meaning |
|---|---|---|
| `ReplaceAllString` | `ReplaceAll` | Borrow the source and template and return an owned replacement. |
| `ReplaceAllLiteralString` | `ReplaceAllLiteral` | Copy the replacement verbatim, including dollar signs. |
| `ReplaceAllStringFunc` | `ReplaceAllFunc` | Invoke a synchronous callback once per match. The callback output is literal. |
| `ExpandString` | `Expand` | Pass an owned destination byte slice, a template, a source and a borrowed match index slice in that order. The returned byte slice owns the appended result. |

A byte mapper has type `func(&[]byte) []byte`. The `uint8` spelling also works. It can read a borrowed match and must return an owner. The text form is `func(&string) string`. Use a named function, a noncapturing function literal or a method bound to a local variable. These parameters need alloc or std and cannot be stored or passed across a C boundary.

`re.Copy()` clones the compiled state, including Longest. `MarshalText()` returns owned pattern bytes and an error. `AppendText(dst)` consumes and extends a byte slice. `UnmarshalText(data)` exclusively borrows the receiver and replaces it only after successful compilation. Pattern text must be valid UTF-8 without NUL. This representation records the pattern alone. Apply Longest again after loading it. See the [replacement examples](../tests/pass/go-regexp-replace.gown).

### Extracting regular expression captures

Capturing parentheses are numbered by opening parenthesis from one. Entry zero is the entire match. In an index result each entry uses two integers, the byte start and exclusive end. A group that did not participate gives `-1, -1`. A successful empty group has equal nonnegative offsets. A failed search returns an empty slice.

```gown
package main

import (
	"regexp"
	"slices"
)

func main() {
	re, err := regexp.Compile("(π)([0-9])?")
	if err != nil { return }
	parts := re.FindStringSubmatch("π4")
	digit := slices.Take(&mut parts, 2)
	println(digit)
	pair := re.FindStringSubmatchIndex("π")
	if len(pair) == 6 {
		println(pair[3])
		println(pair[4])
	}
}
```

The three lines are `4`, `2` and `-1`. The pi character takes two bytes. On the second call the optional digit is absent. Repeated groups keep the final capture along the winning path.

| String input | Byte input | Result |
|---|---|---|
| `FindStringSubmatch(s)` | `FindSubmatch(b)` | One owned `[]string` or `[][]byte`. An absent group has empty content. |
| `FindStringSubmatchIndex(s)` | `FindSubmatchIndex(b)` | A flat `[]int` of positions. |
| `FindAllStringSubmatch(s, n)` | `FindAllSubmatch(b, n)` | One row per match in `[][]string` or `[][][]byte`. |
| `FindAllStringSubmatchIndex(s, n)` | `FindAllSubmatchIndex(b, n)` | One `[]int` row per match in `[][]int`. |

Use the [same limits and priority rules](#finding-and-splitting-regular-expression-matches) as FindAll. Each result owns every row and buffer. The [capture example](../tests/pass/go-regexp-captures.gown) changes the original input after matching and uses `slices.Take` twice to extract one group's bytes. Captures reuse the search queues with an additional search per group.

### Finding and splitting regular expression matches

Search methods on `regexp.Regexp` borrow their input. Results own their storage and can outlive both the input and the expression. By default the first alternative that succeeds at the earliest start wins. Call `re.Longest()` with exclusive access to prefer the longest match at that start for later searches.

```gown
package main

import "regexp"

func main() {
	re, err := regexp.Compile("a|ab")
	if err != nil { return }
	println(re.FindString("πabc"))
	re.Longest()
	println(re.FindString("πabc"))
	pair := re.FindStringIndex("πabc")
	if len(pair) == 2 {
		println(pair[0])
		println(pair[1])
	}
}
```

The four lines are `a`, `ab`, `2` and `4`. Indices count UTF-8 bytes and the end is exclusive.

| Text method | Byte method | Owned result |
|---|---|---|
| `FindString(s)` | `Find(b)` | First matching string or bytes. A miss returns empty text or an empty slice. |
| `FindStringIndex(s)` | `FindIndex(b)` | A pair in `[]int`. A miss gives an empty slice. Equal offsets mean a successful empty match. |
| `FindAllString(s, n)` | `FindAll(b, n)` | Up to n nonoverlapping matches as `[]string` or `[][]byte`. |
| `FindAllStringIndex(s, n)` | `FindAllIndex(b, n)` | A `[][]int` of start and end pairs. |

A negative limit selects all results and zero selects none. An empty match directly after a previous match is skipped. After an empty match, advance by one decoded rune. `re.Split(s, n)` returns up to n owned strings separated by matches, leaving the remainder in the last result. A negative limit keeps every piece. See the [search and splitting examples](../tests/pass/go-regexp-find.gown) for multibyte boundaries, empty expressions and malformed byte input.

### Compiling and matching regular expressions

Use `regexp.Compile(pattern)` to build an owned `regexp.Regexp` and check the returned error. A successful expression keeps an independent copy of the pattern. Its `MatchString` and `Match` methods borrow a string or byte slice for one call and report whether any substring matches. Anchor both ends for a whole input match. The package functions `regexp.MatchString(pattern, text)` and `regexp.Match(pattern, data)` compile on each call and return `(bool, error)`.

```gown
package main

import "regexp"

func main() {
	re, err := regexp.Compile("^(ab|π+)(?:[0-9]+)\\b$")
	if err != nil { return }
	if re.MatchString("π42") { println(re.NumSubexp()) }
	data := []byte{97, 98, 49}
	if re.Match(data) { println(re.String()) }
}
```

This prints `1` followed by the original pattern. The first parentheses count as a capture. The `(?:...)` group only groups digits. `String()` returns an owned copy. Changing or moving the compiled expression during a live borrow is a compile-time error. A malformed pattern, including a literal supplied to `Compile`, produces a library error when the call runs.

| Pattern | Meaning |
|---|---|
| Literals, `.`, `[a-z]`, `[^0-9]` | Match a Unicode code point. Dot excludes newline. A negated class includes newline unless explicitly excluded. |
| `xy`, `x\|y`, `(x)`, `(?:x)` | Concatenation, alternatives, capturing and noncapturing groups. Empty alternatives are allowed. |
| `*`, `+`, `?` | Zero or more, one or more, or optional. A trailing `?` makes a repetition lazy. Boolean results do not distinguish priorities. |
| `^`, `$`, `\A`, `\z`, `\b`, `\B` | Start or end of text, ASCII word boundary or its complement. |
| `\d`, `\s`, `\w` | ASCII digits, space characters and word characters. Uppercase escapes take the complement. |
| `\n`, `\t`, `\141`, `\x61`, `\x{3C0}` | Control, octal and hexadecimal escapes. In a Gown string double each backslash. |

The [matching examples](../tests/pass/go-regexp-match.gown) include malformed bytes, empty loops and nested groups. Each invalid UTF-8 byte in a byte slice is processed as U+FFFD. This port accepts patterns up to 65,536 bytes and 1,000 nested groups. Counted repetition, inline flags, POSIX classes, Unicode property classes and quoted blocks remain outside this subset. Use the [search methods](#finding-and-splitting-regular-expression-matches) for byte positions and matched text. Use [capture methods](#extracting-regular-expression-captures) for submatches. See [replacement methods](#replacing-regular-expression-matches) for names, templates and callbacks.

### Quoting regular expressions and matching instructions

Use `regexp.QuoteMeta(s)` to quote literal text for a regular expression. The function borrows a string and returns an independent string. It prefixes each of the fourteen Go metacharacters with a backslash. Other bytes, including UTF-8 sequences and hyphens, pass through unchanged. This operation quotes a complete literal outside a character class.

```gown
package main

import (
	"regexp"
	"regexp/syntax"
)

func main() {
	println(regexp.QuoteMeta("a+b?"))
	println(syntax.EmptyOpContext(-1, 95))
	k := syntax.Inst{Op: syntax.InstRune, Out: 1, Arg: syntax.FoldCase, Rune: []int{75}}
	println(k.MatchRunePos(8490))
}
```

This prints `a\+b\?`, `21` and `0`. At the start of an underscore, the beginning of the line, beginning of the text and word boundary bits are set. Kelvin sign U+212A belongs to the same Unicode simple fold cycle as K. Both imports use the `alloc` or `std` profile.

| Operation | Behavior |
|---|---|
| `syntax.IsWordChar(r)` | Accept ASCII letters, decimal digits and underscore. |
| `syntax.EmptyOpContext(before, after)` | Use `-1` at each text edge. Return the bitwise union of matching assertions. |
| `i.MatchEmptyWidth(before, after)` | Check one assertion in `i.Arg`. An unknown or combined assertion returns false. |
| `i.MatchRune(r)`, `i.MatchRunePos(r)` | Test a rune and return a boolean or the zero-based matching pair index. A miss gives `-1`. |

The six assertion bits are `EmptyBeginLine`, `EmptyEndLine`, `EmptyBeginText`, `EmptyEndText`, `EmptyWordBoundary` and `EmptyNoWordBoundary` in increasing order from 1 through 32. A [syntax.Inst](../src/regexp/syntax/prog.gown) uses integers for `Op`, `Out` and `Arg`. Its `Rune` field takes ownership of an integer slice. Supply a single code point with optional `FoldCase`, or sorted, disjoint inclusive pairs. An empty slice or an incomplete list of pairs longer than one returns no match. The methods borrow the instruction for reading. The [examples](../tests/pass/go-regexp.gown) use individual instructions. For complete patterns see [compiling and matching](#compiling-and-matching-regular-expressions).

### Reading and writing CSV batches

Call `r.ReadAll()` to consume the remaining records. A clean end, including an empty file, returns an owned `[][]string` and a nil error. On a parse or input failure the reader releases any accumulated records and returns an empty slice with the error. A preceding `Read` still counts toward width inference and the input offset.

```gown
package main

import (
	"bytes"
	"encoding/csv"
	"strings"
)

func main() {
	input := strings.NewReader("a,b\nc,d\n")
	r := csv.NewReader(&mut input)
	rows, err := r.ReadAll()
	if err != nil { return }
	var out bytes.Buffer
	w := csv.NewWriter(&mut out)
	w.Comma = 124
	if w.WriteAll(rows) != nil { return }
	if out.String() == "a|b\nc|d\n" { println(len(rows)) }
}
```

This prints `2`. The writer borrows each row for reading and stops on the first write error. After writing every record, including an empty batch, it flushes and returns the buffered error. The caller retains the rows. Use `slices.Clone(rows)` for a deep copy or `slices.Take(&mut rows, i)` to transfer a row out of the batch. The [batch example](../tests/pass/go-csv-batch.gown) also covers a failed flush and a record with a slice of rows.

### Reading CSV records

`csv.NewReader(&mut source)` exclusively borrows an input stream. `Read()` returns an owned `[]string` and an error. Keep a row after the next read, or return it from a function. Inspect the error even when the row has fields. A field count mismatch returns the whole row. A malformed field returns the completed prefix. End of input returns `io.EOF`.

```gown
package main

import (
	"encoding/csv"
	"strings"
)

func main() {
	src := strings.NewReader("id,name\r\n7,Ada\r\n")
	r := csv.NewReader(&mut src)
	header, first := r.Read()
	row, next := r.Read()
	if first != nil || next != nil { return }
	line, column := r.FieldPos(1)
	println(line)
	println(column)
	println(r.InputOffset())
	println(len(header))
	println(len(row))
}
```

`FieldPos` takes a zero-based field index and returns the one-based line and byte column where that field started in the last record. `InputOffset` includes every original byte read through that record, including both bytes of CRLF. The example prints 2, 3, 16, 2 and 2 on separate lines.

Set `Comma` and optional `Comment` to distinct Unicode code points. Zero disables comments. `FieldsPerRecord` defaults to zero, which learns the first record's size. Set it to a positive count to enforce a size or a negative number to accept variable counts. `TrimLeadingSpace` skips leading Unicode whitespace and `LazyQuotes` accepts loose quoting. Use `errors.Is` with `csv.ErrBareQuote`, `csv.ErrQuote` or `csv.ErrFieldCount`. Field data must be valid UTF-8 without NUL.

### Writing CSV records

`csv.NewWriter(&mut dst)` borrows a writer exclusively and buffers output. `Write` borrows one `[]string` and returns an error. Call `Flush` before reading the destination and inspect `Error` for a failed write or flush. An invalid delimiter fails the current Write before any field is emitted. It does not set the stored output error.

```gown
package main

import (
	"bytes"
	"encoding/csv"
)

func main() {
	var dst bytes.Buffer
	w := csv.NewWriter(&mut dst)
	w.Comma = 124
	row := []string{"id", "name|label"}
	if w.Write(row) != nil { return }
	w.Flush()
	if w.Error() == nil { println(dst.Len()) }
}
```

This record contains 16 bytes including the line feed. `Comma` is an integer Unicode code point with default 44. Set `UseCRLF` to true for CRLF records. This also converts embedded LF to CRLF and drops embedded CR. Empty fields stay unquoted. The writer quotes a leading Unicode space, a delimiter, a quote, a line break or the exact text `\.`. Pass `&mut csv.Writer` for updates or `&csv.Writer` to inspect settings and errors. Register a deferred file close before a deferred flush.

### Formatting JSON

`json.Compact(&mut dst, data)` removes insignificant whitespace. `json.Indent(&mut dst, data, prefix, indent)` starts each nonempty element on a new line and preserves trailing whitespace. Both append to a `bytes.Buffer`. On invalid syntax they return an error and leave its previous contents intact. `json.HTMLEscape(&mut dst, data)` appends the input with `<`, `>`, `&`, U+2028 and U+2029 escaped. It accepts arbitrary bytes without validating JSON.

```gown
package main

import (
	"bytes"
	"encoding/json"
)

func main() {
	values := []int{1, 2}
	data, err := json.MarshalIndent(values, "", "  ")
	if err != nil { return }
	var out bytes.Buffer
	if json.Compact(&mut out, data) == nil {
		println(out.String())
	}
}
```

`json.MarshalIndent(value, prefix, indent)` accepts the same types as `json.Marshal` and returns owned bytes and an error. All four calls share their inputs. The three buffer operations require exclusive access to the destination. A view of that buffer cannot serve as its input.

### Validating JSON syntax

`json.Valid(data)` borrows a byte slice for the call. It returns true for one complete JSON value with optional surrounding spaces, tabs, carriage returns and newlines. It accepts numbers outside the range of Gown integers. Use `json.Unmarshal` separately to check whether the value fits a destination.

```gown
package main

import "encoding/json"

func main() {
	data := []byte{91, 49, 93}
	if json.Valid(data) { println("valid") }
	data[1] = 44
	if !json.Valid(data) { println("invalid") }
}
```

The first value is `[1]`. Replacing the digit with a comma produces `[,]`. Matching Go's scanner, the limit is 10,000 nested arrays and objects combined. Unescaped control bytes and malformed escapes fail validation. Invalid UTF-8 inside a string and isolated surrogate escapes pass this syntax check.

### Copying XML elements

An `xml.Name` holds namespace text in `Space` and the local name in `Local`. An `xml.Attr` owns a name and a string value. The `Attr` field of an `xml.StartElement` is an owned slice of these attributes. Use `Copy()` to keep the element after its source changes and `End()` to obtain a matching `xml.EndElement`.

```gown
package main

import "encoding/xml"

func main() {
    var attrs []xml.Attr
    attrs = append(attrs, xml.Attr{Name: xml.Name{Local: "lang"}, Value: "en"})
    start := xml.StartElement{Name: xml.Name{Local: "hello"}, Attr: attrs}
    saved := start.Copy()
    end := start.End()
    start = xml.StartElement{}
    name := &end.Name
    println(name.Local)
    list := &saved.Attr
    for _, a := range list { println(a.Value) }
}
```

This prints `hello` and `en` on separate lines. An `xml.ProcInst` owns `Target` text and `Inst` bytes. Its `Copy()` method preserves even non-UTF-8 bytes. Use `xml.SyntaxError{Msg: "unexpected EOF", Line: 17}` and its `Error()` method for a line-numbered message. These operations construct and copy values in memory. Document parsing and a general XML token interface remain open.

Declare an owning record before storing a slice of it in another record. A qualified imported type also works. The element must own data without file handles or custom cleanup. Borrow the field to read it. Use `slices.Exchange` on an exclusive borrow to replace one element and take ownership of the previous value. A live field borrow prevents moving its parent.

### Escaping XML text

Import `encoding/xml` in alloc or std. Call `xml.EscapeText(&mut dst, input)` with a writable `io.Writer` and a shared byte slice. The function returns the first write error or `nil`. Use `xml.Escape` only when the caller deliberately discards that error.

```gown
package main

import (
    "bytes"
    "encoding/xml"
)

func main() {
    var dst bytes.Buffer
    input := []byte{65, 38, 66, 60, 67}
    if xml.EscapeText(&mut dst, input) == nil {
        println(dst.String())
    }
}
```

This prints `A&amp;B&lt;C`. Quotes, apostrophes, ampersands, angle brackets, tab, newline and carriage return become XML references. A malformed UTF-8 byte or a code point outside the XML character range produces the replacement character U+FFFD. Already escaped text is treated as ordinary input. The function emits no tags.

The destination stays exclusively borrowed through the call. A view from `dst.Bytes()` cannot be the input while the same buffer is being written. Copy that view first if the output must go back into the original buffer.

### ASCII85 buffers

Import `"encoding/ascii85"` in the `alloc` or `std` profile. Both operations take an exclusive destination and borrow the input. The [buffer examples](../tests/pass/go-ascii85.gown) include consecutive zero blocks, short tails and whitespace.

- `ascii85.MaxEncodedLen(n int) int` returns five bytes per group of up to four input bytes.
- `ascii85.Encode(dst &mut []byte, src &[]byte) int` returns the prefix length. Four zero bytes consume one output byte, `z`. Each group still needs five writable bytes at the current output position. A provably short destination fails with `E104`. Dynamic sizes retain checked indexing.
- `ascii85.Decode(dst &mut []byte, src &[]byte, flush bool) (int, int, error)` returns bytes written, bytes consumed and an error. The decoder requires four free output bytes to start a group. It ignores bytes through ASCII space. With `flush` false, pass the unconsumed suffix back with the next input. On the final call, set `flush` to true. A lone final digit, a misplaced `z` or an invalid digit returns zero counts and an error.

```gown
package main

import "encoding/ascii85"

func main() {
    src := make([]byte, 8)
    dst := make([]byte, ascii85.MaxEncodedLen(len(src)))
    n := ascii85.Encode(&mut dst, src)
    out := make([]byte, 8)
    wrote, read, err := ascii85.Decode(&mut out, dst[:n], true)
    if err != nil { println(err); return }
    println(wrote)
    println(read)
}
```

This prints `8` and `2`. The caller supplies unwrapped data. `errors.As` recovers the byte offset through `ascii85.CorruptInputError`. A single final digit reports the end of the input.

Use `ascii85.NewEncoder(&mut writer)` for a series of writes. The encoder keeps up to three source bytes between calls. Call `Close` to finish the final block, even when the input fits in one write. Repeated close succeeds after a successful flush. A write after close fails. The underlying writer remains open.

```gown
package main

import (
	"bytes"
	"encoding/ascii85"
	"io"
)

func main() {
	var output bytes.Buffer
	writer := ascii85.NewEncoder(&mut output)
	data := []byte{0, 0, 0, 0, 65}
	a, first := writer.Write(data[:3])
	b, last := writer.Write(data[3:])
	if first != nil || last != nil || writer.Close() != nil { println("write"); return }
	println(a+b)
	println(output.String())
	reader := ascii85.NewDecoder(&mut output)
	restored, err := io.ReadAll(&mut reader)
	if err == nil { println(len(restored)) }
}
```

This prints `5`, `z5l` and `5`. The four zeros compress to `z`. Closing the encoder emits the remaining two characters. `ascii85.NewDecoder(&mut reader)` keeps partial groups and skips whitespace. Empty reads have no effect. A corrupt digit preserves the error type. See [streaming cases](../tests/pass/go-ascii85-stream.gown).

### ASN.1 integers

Import `"encoding/asn1"` in `alloc` or `std`. `encoded, err := asn1.Marshal(-129)` returns an owned `[]byte` with bytes `2, 2, 255, 127`. `next, err := asn1.Unmarshal(encoded, &mut value)` decodes one signed integer and returns the number of bytes consumed. On success, read any remaining input from `encoded[next:]`. On error, `next` is zero and `value` retains its old contents. The [integer cases](../tests/pass/go-asn1.gown) exercise both limits of `int64`.

The header parser rejects indefinite lengths, excess leading zeros and lengths above 2,147,483,647. It checks the declared size against the input before reading a value. A [missing exclusive borrow](../tests/fail/asn1-target.gown) fails at compile time. The current public calls handle `int` and `int64`. Other ASN.1 values and field parameters remain open.

### Streaming checksums

Use `adler32.New()`, `crc32.NewIEEE()`, `crc32.New(table)` or `crc64.New(table)` to own the running state. A CRC constructor copies the polynomial and releases the shared table loan. The six FNV constructors are `fnv.New32()`, `fnv.New32a()`, `fnv.New64()`, `fnv.New64a()`, `fnv.New128()` and `fnv.New128a()`.

```gown
package main

import (
    "hash"
    "hash/crc32"
)

func checksum(h &mut hash.Hash32) uint32 {
    part := []byte{97, 98, 99}
    written, err := h.Write(part)
    if err != nil || written != len(part) { return 0 }
    return h.Sum32()
}

func main() {
    h := crc32.NewIEEE()
    println(checksum(&mut h))
    h.Reset()
    println(h.Sum32())
}
```

This prints `891568578` and `0`. All ten constructors yield concrete values that implement `hash.Hash`. Pass a shared borrow to read `Size`, `BlockSize` or `Sum`. Writing and resetting require an exclusive borrow. `result := h.Sum(prefix)` appends the current big-endian checksum, moving the prefix and preserving the running state. Use `hash.Hash32` and `hash.Hash64` for the corresponding integer results. See the [split-write cases](../tests/pass/go-checksums.gown).

Use the six interfaces in `encoding` for binary and text representations. `MarshalBinary()` and `MarshalText()` return a new `([]byte, error)`. `AppendBinary(dst []byte)` and `AppendText(dst []byte)` consume the prefix and return the updated buffer and an error. `UnmarshalBinary(data &[]byte)` and `UnmarshalText(data &[]byte)` take an exclusive receiver and return an error. A checksum supports all three binary operations. A failed restore preserves the state. For the exact signatures and saved bytes see [encoding](../src/encoding/encoding.gown) and [state tests](../tests/pass/go-encoding.gown).

### Iterating over slices and maps

Use these producers directly in a `range` loop. A sequence borrows its source for the loop. Its elements follow normal range ownership rules. A scalar is copied and a string, buffer or other owned element is lent for reading. The sequence cannot be stored or returned as a function value.

| Expression | Values yielded |
|---|---|
| `slices.All(a)` | Index and element in order |
| `slices.Backward(a)` | Original index and element from the end toward zero |
| `slices.Values(a)` | Element only |
| `slices.Chunk(a, n)` | Shared integer or byte slice of at most `n` elements. Its capacity equals its length. Empty input yields no chunks. |
| `maps.All(m)` | Key and value in unspecified order |
| `maps.Keys(m)`, `maps.Values(m)` | Key only or value only, in unspecified order |

A pair allows a single binding for its first value. A single-value sequence rejects a second binding. Each source and chunk size is evaluated once. A known nonpositive size fails with `E105`. A dynamic invalid size traps before iteration, even for empty input. You can use `break` or `continue` normally.

```gown
package main
import (
    "maps"
    "slices"
)

func main() {
    var counts map[int]int
    data := []int{4,2,4,1}
    for v := range slices.Values(data) { counts[v]++ }
    saved := maps.Collect(maps.All(counts))
    maps.DeleteFunc(&mut counts, func(k, v int) bool { return v < 2 })
    println(counts[4])
    maps.Insert(&mut counts, maps.All(saved))
    println(len(counts))
    for part := range slices.Chunk(data, 3) { println(len(part)) }
}
```

### Default logging

```gown
package main

import "log"

func main() {
    log.SetFlags(0)
    log.SetPrefix("api: ")
    log.Println("ok", 200)
    println("ok")
}
```

This writes `api: ok 200` to standard error and `ok` to standard output. In `std`, the package functions `log.Print`, `log.Println`, `log.Printf` and `log.Output` use the process default logger. Its initial prefix is empty and its flags are `log.LstdFlags`. The formatting rules and flag options match the [writer methods](#logging-to-a-writer).

Use a string literal with `log.SetPrefix` so the process retains only immutable program data. `log.Prefix()` returns a separate string. `log.Flags()` and `log.SetFlags(bits)` access the current options. Prefix and flags are updated independently. Use a local logger for a dynamic prefix or a different destination.

Only `log.Output(depth, text)` returns errors. It rejects file lookup flags, records longer than 2,147,483,647 bytes including the header and newline, and failed or short writes. Each record uses one write. Ordering between concurrent writers is unspecified.

### Logging to a writer

```gown
package main

import (
    "bytes"
    "log"
)

func main() {
    var out bytes.Buffer
    events := log.New(&mut out, "api: ", 0)
    events.Println("status", 200)
    println(out.Len())
}
```

This prints `16`. In `std`, `log.New(&mut writer, prefix, flags)` takes ownership of the prefix string and borrows the writer exclusively until the last use of the logger. Keep the logger in its declaring scope. Use `Prefix()` for an independent string and `SetPrefix(text)` to move in a replacement. `Flags()` reads the options and `SetFlags(bits)` replaces them.

`Print` and `Println` have the same direct argument and spacing rules as fmt. `Printf` accepts the integer formats. Each call sends one record, adding a newline only if missing from the rendered line. Use `err := events.Output(2, text)` to receive write errors. The three print methods discard that status.

Combine `Ldate`, `Ltime`, `Lmicroseconds`, `LUTC` and `Lmsgprefix` with `|`. `LstdFlags` selects the date and time. Microseconds imply time. The message prefix flag places the prefix after the timestamp. File lookup by call depth is unavailable. `Output` reports an error for `Lshortfile` or `Llongfile` before writing. Concurrent calls, retaining a logger outside its scope and redirecting a live writer are unsupported.

### Appending numbers and quoting text

```gown
package main

import "strconv"

func main() {
    buf := []byte{35}
    buf = strconv.AppendInt(buf, -42, 16)
    println(len(buf))
    text := strconv.QuoteToASCII("λ")
    plain, err := strconv.Unquote(text)
    if err == nil { println(plain) }
}
```

This prints `4` and `λ`. All the append operations consume a byte buffer and return its replacement. They preserve the existing prefix, including binary data. A live loan or a borrowed view prevents transfer. Rebind the returned buffer before using it again.

| Operation | Behavior |
|---|---|
| `strconv.AppendInt(dst, i, base)`, `AppendUint(dst, u, base)` | Append signed or unsigned digits in bases 2 through 36 using the destination as workspace. An invalid base leaves the bytes unchanged. |
| `strconv.AppendFloat(dst, f, format, prec, bitSize)` | Use the same modes and rounding as FormatFloat in the std profile. Unsupported parameters append nothing. |
| `utf8.AppendRune(dst, r)` | Append UTF-8 bytes. Invalid scalar values produce U+FFFD. A zero rune appends a zero byte. |
| `strconv.Quote(s)`, `QuoteToASCII(s)`, `QuoteToGraphic(s)` | Borrow a string and return a double-quoted owner. Select printable, ASCII-only or Unicode graphic output. |
| `QuoteRune(r)`, `QuoteRuneToASCII(r)`, `QuoteRuneToGraphic(r)` | Accept an integer code point and return a single-quoted owner. Invalid scalars become U+FFFD. |
| `AppendQuote`, `AppendQuoteToASCII`, `AppendQuoteToGraphic`, `AppendQuoteRune`, `AppendQuoteRuneToASCII`, `AppendQuoteRuneToGraphic` | Pass the destination first and the string or integer second. |
| `IsPrint(r)`, `IsGraphic(r)`, `CanBackquote(s)` | Test printability, include Unicode spacing characters, or check if backquoting keeps a single line unchanged. |
| `UnquoteChar(s, quote)` | Return an integer value, a multibyte flag, an owned tail and an error. Use byte 34 or 39 to allow the corresponding quote escape, or zero for neither. |
| `QuotedPrefix(s)`, `Unquote(s)` | The prefix includes its original delimiters and escapes. Unquote requires one complete literal and returns the decoded string. Both return an independent owner and an error. |

These are library operations on text. The source lexer keeps its existing escape rules. Unquote accepts double quotes, a single character in single quotes, or backquotes. It removes carriage returns in backquoted data. Octal and hexadecimal byte escapes can form a UTF-8 sequence together. Invalid syntax, decoded NUL or malformed UTF-8 returns an empty string and `strconv.ErrSyntax`. QuotedPrefix can preserve such escapes verbatim. UnquoteChar can return an individual byte as an integer.

### Inspecting error causes

Use `errors.Unwrap(err)` to obtain the cause of a single `fmt.Errorf` wrapper. An ordinary error, a nil input or an already unwrapped cause returns nil. An empty prefix such as `"%w"` still creates a wrapper around a non-nil cause. Gown keeps only the latest prefix, so nested formatting exposes the original cause in one step.

```gown
package main

import (
    "encoding/hex"
    "errors"
    "fmt"
)

func main() {
    _, err := hex.DecodeString("4g")
    wrapped := fmt.Errorf("read: %w", err)
    cause := errors.Unwrap(wrapped)
    if bad, ok := errors.AsType[hex.InvalidByteError](cause); ok {
        println(int(bad))
    }
}
```

The example prints `103`, the byte value of `g`. A direct call to `errors.AsType[T](err)` evaluates its argument once and returns a value and a boolean. A miss returns the zero value of `T` and false. Use the boolean even if a byte or offset is zero. A matching `error` target returns the whole non-nil input. Concrete targets are `json.DecodeError`, `hex.InvalidByteError` and `CorruptInputError` from `encoding/ascii85`, `encoding/base32` or `encoding/base64`. Import the target's package and use its local alias. Matching preserves field paths, input offsets and offending bytes across wrapping. A plain error with the same message cannot impersonate a decoder error.

The compiler rejects a missing or unsupported type, a non-error input, an unknown package and an asynchronous or deferred call. To update a concrete target only on a match, use `errors.As(err, &mut target)`. Custom error methods, multiple causes and general type assertions remain outside this implementation.

### Pulling values from slices

Import `iter` and `slices`. A short declaration creates two local functions backed by one cursor. Each call to `next()` advances only that cursor. `stop()` ends the sequence and is safe to call more than once. A call after the end or after a stop returns zero for each result and false. Use `defer stop()` for cleanup on early return.

| Declaration | Successful call |
|---|---|
| `next, stop := iter.Pull(slices.Values(s))` | `value, ok := next()` |
| `next, stop := iter.Pull2(slices.All(s))` | `index, value, ok := next()` |
| `next, stop := iter.Pull2(slices.Backward(s))` | The same pair, starting at the last index |

The input can be an integer or byte slice or a shared view. The source expression runs once. The compiler holds a shared borrow through the last possible use of `next`. Do not modify or move the input until then. The functions cannot escape, be reassigned or run in another task. A deferred stop needs no separate worker because the cursor is local. Arbitrary yielding functions are outside this subset.

```gown
package main

import (
    "iter"
    "slices"
)

func main() {
    data := []int{3, 5, 8}
    next, stop := iter.Pull2(slices.Backward(data))
    defer stop()
    for {
        i, value, ok := next()
        if !ok { break }
        println(value)
        if i == 1 { break }
    }
}
```

### Pulling entries and owned pieces

`iter.Pull` and `iter.Pull2` also support the direct producers below. They keep their inputs and separators borrowed through the last possible call to `next`. Each successful call returns independent text or slice storage for the requested item. Mutating the source after the final call leaves these results intact. Calling `stop` prevents any later scan, including calls to the field predicate.

| Producer | Use | Result before the final boolean |
|---|---|---|
| `maps.Keys(m)`, `maps.Values(m)` | Pull | One integer or string key or value |
| `maps.All(m)` | Pull2 | Key and associated value, each an integer or string |
| `slices.Values(words)` | Pull | A string from a string slice |
| `slices.All(words)`, `slices.Backward(words)` | Pull2 | Original index and string |
| `slices.Chunk(data, size)` | Pull | An independent integer or byte slice with capacity equal to length |
| `Lines`, `SplitSeq`, `SplitAfterSeq`, `FieldsSeq`, `FieldsFuncSeq` from `strings` or `bytes` | Pull | A string or byte slice, possibly empty |

Map order is unspecified. Use `maps.All` to keep keys paired with values. Chunk size must be positive, even for empty input. Source and size expressions run once. A false boolean distinguishes exhaustion from a valid empty string, slice or zero value.

```gown
package main

import (
    "iter"
    "strings"
)

func main() {
    next, stop := iter.Pull(strings.SplitSeq("red,green,blue", ","))
    defer stop()
    first, ok := next()
    if ok { println(first) }
}
```

### Special case conversion and zero values

`unicode.TurkishCase` and `unicode.AzeriCase` provide `ToUpper(r)`, `ToLower(r)` and `ToTitle(r)` on integer code points. They preserve dotted and dotless I and use the regular Unicode mapping elsewhere. Pass either table directly to `ToLowerSpecial(table, s)`, `ToUpperSpecial(table, s)` or `ToTitleSpecial(table, s)` in `strings` or `bytes`. Each call borrows its input and returns an independent result. Invalid UTF-8 bytes decode as U+FFFD. Custom tables and stored table values are outside this subset.

`cmp.Or(a, b, ...)` evaluates all arguments once in order and returns the first nonzero value, or the zero value if none qualifies. Use one type throughout a call. Supported types are `int` (also `int64`), `uint32`, `bool` and `string`. The zero values are 0, false and empty text. Give an explicit type when there are no arguments, as in `cmp.Or[string]()`. Expanding `values...` moves an entire `[]int` or `[]string`. String arguments move as well. Use `strings.Clone` to retain a copy. Scalar choices work in core. This operation requires a synchronous call.

```gown
package main

import (
    "cmp"
    "strings"
    "unicode"
)

func main() {
    label := strings.ToUpperSpecial(unicode.TurkishCase, "izmir")
    println(cmp.Or("", label, "unknown"))
    numbers := []int{0, 7, 12}
    println(cmp.Or(numbers...))
}
```

### String builders and replacers

A zero `strings.Builder` is ready to write. `Len()` and `Cap()` count bytes. `Grow(n)` reserves room for at least `n` additional bytes. `Reset()` releases storage. A move transfers ownership and invalidates the old name. `String()` returns an independent, validated snapshot that survives later writes and resets. The current contents must form complete, NUL-free UTF-8 at that point.

`Write(data)`, `WriteString(text)` and `WriteRune(r)` return a byte count and an error. Invalid rune values encode as U+FFFD. `WriteByte(c)` accepts an integer from 0 through 255 and returns an error value. Writes take exclusive access to the builder. Pass `&mut b` as an `io.Writer`.

`strings.NewReplacer(old, new, ...)` takes ownership of search and replacement pairs. Expanding `pairs...` moves a string slice. The first matching pair wins at each position. Matches do not overlap and replacement text is never scanned again. Empty keys match at code point boundaries, including the end, at most once per position. `Replace(s)` returns an owned string. `WriteString(&mut dst, s)` streams the same output to a writer, returning the number of accepted bytes and the first error, including `io.ErrShortWrite` for a silent short write.

```gown
package main

import "strings"

func main() {
    var b strings.Builder
    b.Grow(20)
    b.WriteString("one cat")
    b.WriteByte(33)
    text := b.String()
    b.Reset()
    r := strings.NewReplacer("one", "a", "cat", "kitten")
    r.WriteString(&mut b, text)
    println(text)
    println(b.String())
}
```

### Cutting strings and bytes

`strings` and `bytes` share these operations. Inputs are shared borrows. A returned string or byte slice owns its storage, including an unchanged input on a miss. You can reuse or edit the original byte slice after the call.

| Operation | Result |
|---|---|
| `Cut(s, sep)`, `CutLast(s, sep)` | Return the parts before and after the first or last match and a boolean. A miss returns the whole input, an empty part and false. An empty separator matches at the start or end respectively. |
| `CutPrefix(s, prefix)`, `CutSuffix(s, suffix)` | Remove one matching affix and report whether it matched. Empty affixes match. |
| `TrimPrefix(s, prefix)`, `TrimSuffix(s, suffix)` | Return just the remaining part. |
| `ReplaceAll(s, old, replacement)` | Replace non-overlapping matches. Empty patterns match before the first code point and after each code point. |
| `ContainsFunc(s, test)` | Stop at the first rune accepted by `func(int) bool`. |
| `ToValidUTF8(s, replacement)` | Replace each maximal run of malformed bytes once. A well-formed U+FFFD ends a run. Gown strings already contain valid UTF-8. |

`bytes.ContainsAny(data, chars)` takes a byte slice and a string. `bytes.ContainsRune(data, r)` searches for one integer code point. Malformed bytes decode as U+FFFD. The compiler checks known result lengths and rejects proven overflow or out-of-range indexing. Unknown bounds are checked at run time.

```gown
package main

import "strings"

func main() {
    dir, file, ok := strings.CutLast("src/text/main.gown", "/")
    if ok {
        println(dir)
        println(strings.TrimSuffix(file, ".gown"))
    }
}
```

### Lines, splits and fields

Both `strings` and `bytes` support the following single-value sequences. Each loop borrows its input and separator once. Each step lends a read-only string or byte slice. Byte views have capacity equal to their length. A `break` stops the scan without calling the predicate on later fields.

| Producer | What it yields |
|---|---|
| `Lines(s)` | Lines including any terminating newline. Empty input yields nothing. A final newline adds no extra line. |
| `SplitSeq(s, sep)` | Pieces between nonoverlapping matches, including empty pieces at either end |
| `SplitAfterSeq(s, sep)` | The same pieces with the separator retained at the end of each matched piece |
| `FieldsSeq(s)` | Nonempty fields separated by runs of Unicode whitespace |
| `FieldsFuncSeq(s, test)` | Nonempty fields separated by runes for which `test(r int) bool` returns true |

An empty separator splits at UTF-8 rune boundaries. In a byte sequence each invalid encoding consumes one byte. The predicate receives U+FFFD for that byte. The original bytes remain unchanged.

```gown
package main
import (
    "bytes"
    "strings"
    "slices"
)

func main() {
    for line := range strings.Lines("one\ntwo") { println(len(line)) }
    parts := slices.Collect(strings.SplitSeq("a::b::", "::"))
    println(len(parts))
    raw := []byte{97,32,98}
    for field := range bytes.FieldsSeq(raw) { println(field[0]) }
}
```

Use `slices.Collect` or `slices.AppendSeq` to keep independent pieces as `[]string` or `[][]byte`. The string sequences also work with `slices.Sorted`. In a plain range loop, explicitly clone any part that must outlive its input. Storing a producer as a function value remains unsupported.

### Collecting and sorting a sequence

Pass `slices.Values(a)`, `maps.Keys(m)` or `maps.Values(m)` directly to a consumer. A slice can supply integers, bytes or strings. A map can supply integer or string entries. Collecting materializes an independent result. Strings in the new slice own their text, so later writes to the source cannot invalidate them.

```gown
package main
import (
    "maps"
    "slices"
)

func main() {
    var counts map[string]int
    counts["tea"] = 4
    counts["coffee"] = 2
    names := slices.Sorted(maps.Keys(counts))
    delete(counts, "tea")
    for _, name := range names { println(name) }

    scores := []int{3,1,2}
    first := []int{9}
    first = slices.AppendSeq(first, slices.Values(scores))
    println(first[1])
    values := slices.Collect(maps.Values(counts))
    println(values[0])
}
```

- `slices.Collect(seq)` preserves the order in which elements are yielded. Map order is unspecified.
- `slices.AppendSeq(dst, seq)` consumes the destination and returns its new owner. The sequence must match its element type. Use an independent source so the call never borrows the moved destination.
- `slices.Sorted(seq)` returns a new sorted slice. For direct in-place sorting use `slices.Sort(&mut data)` on integers, bytes or strings. String order compares UTF-8 bytes.
- `slices.SortedFunc(seq, compare)` and `slices.SortedStableFunc(seq, compare)` accept integer elements and a `func(int, int) int`. A negative result places the first element before the second. The stable variant preserves the relative order of equal elements.

### Editing integer slices

The editing functions take ownership of an `[]int` and return its new owner. Assign the result back to the same name to keep using it. End any borrow of the old slice before the call. To keep the original, pass `slices.Clone(original)` explicitly.

```gown
package main
import "slices"

func main() {
    a := slices.Grow([]int{1,4,4}, 2)
    a = slices.Insert(a, 1, 2, 3)
    a = slices.Compact(a)
    a = slices.Replace(a, 1, 3, 7)
    a = slices.Delete(a, 2, 3)
    a = slices.Clip(a)
    b := slices.Repeat(a, 2)
    combined := slices.Concat(a, b)
    for _, value := range combined { println(value) }
}
```

- `Insert(s, i, values...)` inserts before index `i`. `Replace(s, i, j, values...)` replaces the half-open range `[i, j)`. `Delete(s, i, j)` removes it. These calls require `0 <= i <= j <= len(s)`, with `j = i` for insertion. Expanding an existing values slice moves it.
- `DeleteFunc(s, remove)` drops elements for which `remove(x)` is true. `Compact(s)` keeps the first element of each adjacent run. `CompactFunc(s, equal)` calls `equal(current, previous)` on original neighbors. Shrinking clears the unused tail.
- `Grow(s, n)` reserves space for at least `n` more elements. `Clip(s)` keeps the underlying allocation and makes the visible capacity equal to the length.
- `Repeat(s, count)` borrows its input and returns an independent slice with length and capacity `len(s) * count`. `Concat(parts ...[]int)` moves each input in order. `slices.Concat(rows...)` transfers an existing `[][]int`.
- Known invalid ranges fail with `E104`. A provably negative count or oversized result fails with `E105`. Unknown bounds are checked at runtime. A moved owner cannot be read again and a borrowed view cannot supply an owner.

### Lists and rings

A `list.List` owns its elements. Start with its zero value or `list.New()`. Use `PushFront`, `PushBack`, `InsertBefore` and `InsertAfter` for integer values. A `list.Element` is a handle. Supply the list when reading or navigating so the operation can check the list identity and the element generation.

```gown
package main

import "container/list"

func main() {
	var l list.List
	first := l.PushBack(1)
	last := l.PushBack(3)
	middle := l.InsertBefore(2, last)
	next := first.Next(l)
	value, ok := next.Value(l)
	if ok { println(value) }
	l.Remove(middle)
	l.PushBack(4)
	if !middle.Valid(l) { println("removed") }
}
```

This prints `2` and `removed`. `Front`, `Back`, `Next` and `Prev` return an invalid handle beyond the ends. Check `e.Valid(l)` or the Boolean from `e.Value(l)`. To update an element use `e.SetValue(&mut l, value)`. `l.Remove(e)` returns the removed value and success. An invalid or foreign handle cannot change a list. Handles remain valid when their list moves or grows. Removing the element or calling `l.Init()` invalidates them. `Len` reports the number of live elements.

Use `MoveToFront`, `MoveToBack`, `MoveBefore` and `MoveAfter` for reordering. `PushBackList` and `PushFrontList` copy values from a separate shared list. Using the same list for both arguments fails with `E201`.

A `ring.Ring` owns a cycle of integers. The zero value holds one element. `ring.New(n)` creates an empty ring when `n <= 0`. Read or assign the current `Value`. `Next()`, `Prev()` and `Move(n)` change the current position. `Do` visits each value once, starting at that position.

```gown
package main

import "container/ring"

func show(value int) { println(value) }

func main() {
	r := ring.New(3)
	for i := 1; i <= 3; i++ {
		r.Value = i
		r.Next()
	}
	part := r.Unlink(1)
	part.Do(show)
	r.Link(part)
	r.Move(-1)
	r.Do(show)
}
```

This prints `2`, `3`, `1` and `2` on separate lines. For positive `n`, `Unlink(n)` detaches the next `n % r.Len()` items into an independent ring. An empty receiver, a nonpositive count or a whole number of turns yields an empty ring. `Link(part)` consumes a separate ring and inserts its values just after the current element. It returns the distance to the original successor. An empty receiver takes the entire cycle and returns zero. A use of the transferred ring fails with `E204`.

### Sorting and priority queues

Use `sort.Sort(&mut data)` or `sort.Stable(&mut data)` for a record with shared `Len() int` and `Less(i, j int) bool` methods and an exclusive `Swap(i, j int)` method. The stable form preserves the relative order of equal items. `sort.IsSorted(data)` borrows the record for reading. For integer and string slices use `Ints` or `Strings` with an exclusive destination, `IntsAreSorted` or `StringsAreSorted` for inspection, and `SearchInts` or `SearchStrings` to find the first insertion point in sorted data.

Import `"container/heap"` and add two exclusive methods to the record. `Push(x int)` appends a value, and `Pop() int` removes the final value. Call the **package** functions to maintain heap order. The example reserves room for one push.

```gown
package main

import (
	"container/heap"
	"sort"
)

type Queue struct {
	data []int
	n int
}

func get(a &[]int, i int) int { return a[i] }
func set(a &mut []int, i, value int) { a[i] = value }
func swap(a &mut []int, i, j int) { a[i], a[j] = a[j], a[i] }

func (q &Queue) Len() int { return q.n }
func (q &Queue) Less(i, j int) bool { return get(q.data, i) < get(q.data, j) }
func (q &mut Queue) Swap(i, j int) { swap(&mut q.data, i, j) }
func (q &mut Queue) Push(x int) {
	set(&mut q.data, q.n, x)
	q.n++
}
func (q &mut Queue) Pop() int {
	q.n--
	return get(q.data, q.n)
}

func main() {
	q := Queue{data: []int{4, 7, 2, 0}, n: 3}
	heap.Init(&mut q)
	heap.Push(&mut q, 1)
	println(heap.Pop(&mut q))
	sort.Sort(&mut q)
	if sort.IsSorted(q) { println("sorted") }
}
```

This prints `1` and `sorted`. Use `heap.Init` after bulk insertion. `heap.Push` inserts one value and `heap.Pop` removes the minimum from a nonempty heap. `heap.Remove(&mut q, i)` removes an existing element. After changing a priority, call `heap.Fix(&mut q, i)`. Compute the index before lending the queue. Known negative indices fail with `E104`. The implementation accepts integers, including indices into records owned separately. See the [sorting and heap cases](../tests/pass/go-heap.gown).

### Seeded map hashing

Use `"hash/maphash"` in the `std` profile for hash tables. A seed is private to the process. Create one per table with `maphash.MakeSeed()` and share it with `maphash.Bytes(seed, data)`, `maphash.String(seed, text)` or `h.SetSeed(seed)`. A known zero seed fails with `E105`.

```gown
package main

import "hash/maphash"

func main() {
	seed := maphash.MakeSeed()
	var h maphash.Hash
	h.SetSeed(seed)
	h.WriteString("ab")
	h.WriteByte(99)
	if h.Sum64() == maphash.String(seed, "abc") { println("ok") }
}
```

This prints `ok`. The zero value of `maphash.Hash` lazily creates a seed. `Seed()` returns an independent seed value. `Reset()` preserves it, and `SetSeed` discards pending input. `Write`, `WriteString` and `WriteByte` accept arbitrary chunk boundaries. `Sum64()` returns the current result and `Sum(dst)` appends eight little-endian bytes to a moved prefix. Each operation needs exclusive access because the first call may initialize the state. `Size()` and `BlockSize()` only read it and return 8 and 128. `other, err := h.Clone()` explicitly copies the state and buffer. Assignment moves the owner. See the [grouping and ownership tests](../tests/pass/go-maphash.gown).

### Base32 buffers and strings

Import `"encoding/base32"`. The standard and extended hexadecimal alphabets are `base32.StdEncoding` and `base32.HexEncoding`. Encoding maps each group of up to five bytes to eight characters using `=` padding. Both provide the eight methods listed for Base64 below, with Base32 lengths. `DecodedLen` allows five bytes per complete group of eight.

```gown
package main
import "encoding/base32"

func main() {
    data := []byte{102, 111, 111}
    text := base32.StdEncoding.EncodeToString(data)
    println(text)
    restored, err := base32.StdEncoding.DecodeString(text)
    if err == nil { println(len(restored)) }
}
```

This prints `MZXW6===` and `3`. Decoding skips CR and LF before calculating the byte offset in a `base32.CorruptInputError`. On malformed input, complete groups are preserved. The [native cases](../tests/pass/go-base32.gown) cover both alphabets, all padding lengths, appends and typed errors.

### Base64 buffers and strings

Import `"encoding/base64"`. Choose `base64.StdEncoding` for the standard alphabet or `base64.URLEncoding` for the alphabet with `-` and `_`. Both use `=` padding. Use `base64.RawStdEncoding` or `base64.RawURLEncoding` for unpadded data. All four support the following calls. See the [native examples](../tests/pass/go-base64.gown).

| Method | Result |
|---|---|
| `EncodedLen(n int) int` | Four bytes per three input bytes. A raw tail of one or two bytes takes two or three characters. |
| `DecodedLen(n int) int` | Three bytes per full group of four. Raw groups of two or three digits yield one or two extra bytes. |
| `Encode(dst &mut []byte, src &[]byte)` | Fill the output from the beginning. |
| `EncodeToString(src &[]byte) string` | Return a new ASCII string. |
| `Decode(dst &mut []byte, src &[]byte) (int, error)` | Return the number of bytes written before success or failure. |
| `DecodeString(s &string) ([]byte, error)` | Return an owned copy of the decoded prefix and the status. |
| `AppendEncode(dst []byte, src &[]byte) []byte` | Consume the destination and append the encoded bytes. |
| `AppendDecode(dst []byte, src &[]byte) ([]byte, error)` | Consume the destination and append the successfully decoded prefix. |

Both buffer operations require independent loans. `E104` reports a destination that is provably too short. A padded group may need only one or two bytes. The decoder skips CR and LF when reading digits. It counts byte offsets in the original input, starting at zero. The missing second padding byte in `"AA="` is at offset 3. Incorrect padding in `"AA=A"` points to the first equals sign at offset 2. Trailing data in `"AAA=AAAA"` fails at offset 4 after writing two bytes. Raw decoders reject `=`.

```gown
package main

import (
    "encoding/base64"
    "errors"
)

func main() {
    data, err := base64.StdEncoding.DecodeString("AAAAAA=")
    var where base64.CorruptInputError
    if errors.As(err, &mut where) {
        println(len(data))
        println(int(where))
    }
}
```

The first group yields three bytes. The second group needs another padding byte at offset seven. This example prints `3` and `7`. Use `ascii85.CorruptInputError` for an ASCII85 input. A mismatch leaves the target unchanged. Both positions survive `fmt.Errorf` wrapping.

### Base32 and Base64 streams

Use `base64.NewEncoder(base64.StdEncoding, &mut writer)` or `base32.NewEncoder(base32.StdEncoding, &mut writer)`. The first argument must name one of the selected package's encodings, including through an import alias. A number or a selector from the other package fails with `E102`. Write complete or partial groups and call `Close` to flush the last group. The encoder can retain two source bytes for Base64 or four for Base32.

```gown
package main

import (
	"bytes"
	"encoding/base32"
	b "encoding/base64"
	"io"
)

func main() {
	raw := []byte{251, 255}
	var dst bytes.Buffer
	enc := b.NewEncoder(b.RawURLEncoding, &mut dst)
	enc.Write(raw)
	enc.Close()
	println(dst.String())
	dec := b.NewDecoder(b.RawURLEncoding, &mut dst)
	decoded, err := io.ReadAll(&mut dec)
	if err == nil { if bytes.Equal(decoded, raw) { println("ok") } }

	var wire bytes.Buffer
	w := base32.NewEncoder(base32.HexEncoding, &mut wire)
	w.Write(raw)
	w.Close()
	println(wire.String())
	r := base32.NewDecoder(base32.HexEncoding, &mut wire)
	result, issue := io.ReadAll(&mut r)
	if issue == nil { if bytes.Equal(result, raw) { println("ok") } }
}
```

This prints `-_8`, `ok`, `VFVG====` and `ok` on separate lines. Both constructors hold an exclusive borrow through the adapter's last use. Reusing the underlying reader or writer earlier fails with `E201`. A decoder skips CR and LF. It accepts short reads, retains pending output and reports `io.ErrUnexpectedEOF` for a truncated padded group. The raw Base64 variants accept a final group of two or three digits. The [stream cases](../tests/pass/go-block-stream.gown) cover all six encodings. Custom alphabets, configurable padding and strict Base64 decoding remain open.

### MIME headers

Import `"mime"` in `alloc` or `std`. Use `kind, params, err := mime.ParseMediaType(header)` to parse a content type or disposition. It borrows the header. The caller owns both the returned text and the `map[string]string`. A type such as `Text/Plain` becomes `text/plain`. A parameter such as `Charset=UTF-8` has key `charset` and value `UTF-8`.

An invalid type, duplicate key or malformed parameter returns empty text, a zero map and a non-nil error. No partial parameters escape. The [header cases](../tests/pass/go-mime.gown) include quoted values and numbered RFC 2231 continuations. A single extended value takes precedence over ordinary text. Percent escapes use UTF-8 or US-ASCII. A decoded value containing NUL or invalid UTF-8 becomes empty.

`mime.FormatMediaType(kind, params)` reads both arguments and returns a new string. Supply a type and subtype separated by a slash. Invalid tokens or non-ASCII parameter values yield empty text. Parameter order is unspecified. A [live lookup](../tests/fail/mime-loan.gown) prevents updating the map until its last use.

`mime.TypeByExtension(ext)` borrows the extension and returns an owned type or `""`. The Go 1.0.1 built-ins match `.css`, `.gif`, `.htm`, `.html`, `.jpg`, `.js`, `.pdf`, `.png` and `.xml` exactly. For example `.js` yields `application/x-javascript`. Lookup uses no host MIME database or custom registrations.

### Multipart readers

Import `"mime/multipart"` in `alloc` or `std`. Use `r := multipart.NewReader(&mut source, boundary)` with an `io.Reader` and a string. The constructor reads the input into owned storage and copies the boundary. The input loan ends when it returns. Use `part, err := r.NextPart()` in order. A complete closing boundary returns `io.EOF` even if the final newline is absent. An incomplete header, body or boundary returns an error.

Each `multipart.Part` owns its raw `Header` bytes and body. `part.FormName()` returns the `name` of a `form-data` part. `part.FileName()` returns the host base name, preferring a valid `filename*` over the plain fallback. Both produce owned strings. Numbered continuations and extended field names are ignored for these accessors. Conflicting duplicates or malformed parameters yield empty names. A file name remains untrusted input. Use `n, err := part.Read(&mut dst)` or pass `&mut part` to a nested reader. `part.Close()` skips any unread body. The next outer part leaves earlier owners intact. Moving the reader transfers its position and storage. See the [nested example](../tests/pass/go-multipart.gown).

### PEM blocks

Import `"encoding/pem"` in `alloc` or `std`. The [PEM example](../tests/pass/go-pem.gown) reads two blocks with different line endings and writes the first one again.

```gown
package main

import "encoding/pem"

func main() {
    text := "-----BEGIN TEST-----  \nQQ==\n-----END TEST-----\ntail"
    data := make([]byte, len(text))
    copy(&mut data, text)
    label, headers, payload, next := pem.Decode(data)
    if next > 0 {
        encoded := pem.EncodeToMemory(label, headers, payload)
        println(len(encoded))
        println(len(data) - next)
    }
}
```

`Decode` borrows `[]byte`. It returns an owned `string`, `map[string]string` and `[]byte` corresponding to the three fields of Go's `pem.Block`. The final `int` is the number of bytes consumed, including skipped input. Pass `data[next:]` to read the next block. Stop at zero. On a miss the first three results are empty and all input remains available. Gown currently exposes these fields separately because a record cannot own a map field.

`EncodeToMemory` borrows the three fields and returns the complete byte buffer. `pem.Encode(&mut dst, label, headers, payload)` writes to an `io.Writer` and returns an error for a failed or short write. Each Base64 line holds at most 64 characters. Like the tagged reader, `Decode` recognizes the closing marker by its prefix. This operation parses text and bytes only.

### Command-line flags

In `alloc` or `std`, use a local `flag.FlagSet` with `flag.ContinueOnError`. Its zero value is ready for use. Declare `Int`, `Bool` and `String` flags before parsing the argument list. The set owns the values. Each declaration returns a typed name. Call `ip.Get(flags)` to read the integer from that set after parsing. This replaces the pointer dereference in the Go 1.0.1 example. Keep the descriptor with the set that declared it. A name and kind must match.

```gown
package main

import "flag"

func main() {
	flags := flag.NewFlagSet("demo", flag.ContinueOnError)
	ip := flags.Int("flagname", 1234, "help message for flagname")
	args := []string{"-flagname=42", "report"}
	if flags.Parse(args) != nil { return }
	value, err := ip.Get(flags)
	if err == nil { println(value) }
	println(flags.Arg(0))
}
```

This prints `42` and `report`. `Parse` takes ownership of the argument slice, which excludes the executable name. Use `-name=value`, `--name=value` or a separate value after a non-boolean flag. A bare boolean selects true. Parsing stops at the first positional argument or after `--`. `Arg(i)` returns `""` outside the remaining range. `Args()` returns an independent list. `NArg()`, `NFlag()` and `Parsed()` report remaining arguments, distinct flags set and whether parsing was attempted.

`Set(name, value)` validates before replacing a value. `item, ok := flags.Lookup(name)` returns a snapshot with `Name`, `Usage`, `DefValue` and `Value` strings. Invalid declarations, including duplicate names, make subsequent parsing and setting fail. Handle missing values, unknown flags, help requests and invalid conversions through the returned error. Automatic command-line acquisition, global flag variables, process exit and generated usage output remain open.

#### Numeric flags and initialization

```gown
package main

import "flag"

func main() {
    var options flag.FlagSet
    options.Init("serve", flag.ContinueOnError)
    limit := options.Uint64("limit", 0, "request limit")
    if options.Parse([]string{"-limit=0xff"}) != nil { return }
    n, err := limit.Get(options)
    if err == nil { println(n) }
}
```

This prints `255`. In `alloc` and `std`, `Int64` shares the signed 64-bit descriptor with `Int`. `Uint` and `Uint64` accept and return `uint64` on desktop hosts. Text inputs use base zero, including binary, octal and hexadecimal prefixes. In `std`, `Float64` accepts the decimal forms supported by `strconv.ParseFloat`. A number's lookup snapshot contains its normalized spelling. A failed conversion preserves the previous value and distinct flag count.

`Name()` returns an owned copy and `ErrorHandling()` returns the selected policy. Calling `Init` changes those two settings while retaining the declarations and their values. Use `flag.ContinueOnError` for parsing. The identifiers `ExitOnError` and `PanicOnError` can be inspected. They cause parsing and setting to return an error because this implementation leaves termination to the caller.

### Scalar reflection

Import `"reflect"` under `alloc` or `std`. The call `reflect.TypeOf(x)` returns a copyable, opaque `reflect.Type`. Compare it with another type or with `nil`. Both `reflect.TypeOf(nil)` and the initial value of `var t reflect.Type` are nil. Zero numbers, `false` and the empty string have non-nil types.

The [supported inputs](../tests/pass/go-reflect.gown) are `nil`, integers, floating-point values, Booleans and strings. `reflect.DeepEqual(a, b)` evaluates both arguments in order. Two nil inputs compare equal. Different types compare unequal. Matching scalar types compare by value. Gown treats `byte` as `uint8` and `int64` as `int`. A named string is borrowed, so `reflect.DeepEqual(s, strings.Clone(s))` preserves `s`. An [earlier transfer](../tests/fail/reflect-moved.gown) prevents even a type query. Aggregate reflection and dynamic method lookup remain unsupported.

### Writing JPEG files

Pass a mutable writer, a shared image and a jpeg.Options value to `jpeg.Encode`. Choose jpeg.DefaultQuality (75) for the default setting. As with explicit Go options, values below 1 select 1, and values above 100 select 100.

```gown
package main

import (
    "bytes"
    "image"
    "image/color"
    "image/jpeg"
)

func main() {
    p := image.NewRGBA(image.Rect(0, 0, 16, 9))
    p.SetRGBA(3, 4, color.RGBA{R: 255, A: 255})
    opts := jpeg.Options{Quality: jpeg.DefaultQuality}
    var dst bytes.Buffer
    if jpeg.Encode(&mut dst, p, opts) != nil { return }
    cfg, err := jpeg.DecodeConfig(&mut dst)
    if err != nil { return }
    println(cfg.Width)
}
```

This prints `16`. Encode writes baseline 4:2:0 JPEG from premultiplied color channels. JPEG discards alpha. Use EncodeGray with image.Gray for single-channel output or EncodeYCbCr with image.YCbCr to read the source planes directly. Both take the same options. Width and height must each fit in 16 bits and the pixel count must fit jpeg.MaxPixels. A failed write can leave a partial stream. Check the returned error before using the bytes.

### Decoding JPEG pixels

Call `jpeg.Decode(&mut r)` at the start of the JPEG stream. Success returns an owned image.RGBA64 with opaque, 16-bit channels. Use DecodeConfig separately to learn the original color model.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "image/jpeg"
    "strings"
)

func main() {
    frame := "ffd8ffc0000b080001000101011100"
    quant := "ffdb004300"+strings.Repeat("08", 64)
    codes := "ffc40026000100000000000000000000000000000001100100000000000000000000000000000000"
    scan := "ffda0008010100003f005fffd9"
    data, bad := hex.DecodeString(frame+quant+codes+scan)
    if bad != nil { return }
    r := bytes.NewReader(data)
    p, err := jpeg.Decode(&mut r)
    if err != nil { return }
    pixel := p.At(0, 0)
    println(int(pixel.R>>8))
}
```

This single gray pixel prints `129`. The reader handles baseline, extended sequential and progressive frames, restart intervals and 8-bit or 16-bit quantization tables. It converts grayscale, YCbCr, RGB, Adobe CMYK and YCCK to RGBA64. The decoder limits images to jpeg.MaxPixels (16,777,216 pixels) and jpeg.MaxSamples (33,554,432 component samples after padding). Errors return an empty image.

### Reading a JPEG header

Use `jpeg.DecodeConfig(&mut r)` with an io.Reader. The call reads frame dimensions and the color model without allocating pixels.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "image/jpeg"
)

func main() {
    data, bad := hex.DecodeString("ffd8ffe000074a46494600ffc0000b080011002101012200")
    if bad != nil { return }
    src := bytes.NewReader(data)
    cfg, err := jpeg.DecodeConfig(&mut src)
    if err != nil { return }
    println(cfg.ColorModel)
}
```

This header prints `Gray`. The other model names are YCbCr, RGBA and CMYK. The decoder accepts 8-bit baseline, extended sequential and progressive frame headers. It checks component identifiers, table selectors and sampling factors. A JFIF header can return the configuration at the frame marker. Other streams may require the start of a scan. A valid header alone cannot establish that the compressed image is complete. Use a fresh reader from the beginning for a full decode.

### Writing GIF files

Use `gif.Encode(&mut dst, img, opts)` for a borrowed image.Image. The destination implements io.Writer. Choose the number of colors in a gif.Options value. A zero value selects 256 colors.

```gown
package main

import (
    "bytes"
    "image"
    "image/gif"
)

func main() {
    p := image.NewGray(image.Rect(-1, 2, 11, 9))
    var out bytes.Buffer
    opts := gif.Options{NumColors: 8}
    if gif.Encode(&mut out, p, opts) != nil { return }
    cfg, err := gif.DecodeConfig(&mut out)
    if err != nil { return }
    println(cfg.Width)
}
```

This prints `12`. Encode uses Floyd–Steinberg dithering with the first NumColors entries from the Plan 9 palette. Counts outside 1 to 256 select the full palette. Use `gif.EncodePaletted(&mut out, p)` to preserve existing indices. Single-frame output starts at the top left even for a source with an offset.

Use `gif.EncodeAll(&mut out, g)` for a gif.GIF. Frames retain their screen coordinates. Supply one delay per frame. Supply either no disposal values or one per frame. When Config is empty the first frame's maximum point sets the screen size. LoopCount controls sequences of two or more frames. The first fully transparent color gets the transparent index. Use nonempty frames within the screen and check the returned error before reading any output.

### Reading all GIF frames

Use `g, err := gif.DecodeAll(&mut r)` for a gif.GIF. DecodeAll reads through the trailer and returns an empty GIF on any frame error. The returned Image, Delay and Disposal slices follow file order. Borrow a frame to inspect it without removing it.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "image/gif"
)

func main() {
    wire, bad := hex.DecodeString("4749463839610200010080000010203040506021ff0b4e45545343415045322e30030104000021f90409070001002c0000000002000100000202440a002c0000000002000100000202440a003b")
    if bad != nil { return }
    r := bytes.NewReader(wire)
    g, err := gif.DecodeAll(&mut r)
    if err != nil { return }
    delays := &g.Delay
    println(delays[0])
}
```

This prints `7`, a delay of seven hundredths of a second. Use `frames := &g.Image` then `p := &frames[i]` for an image.Paletted. Each frame owns its palette. Config describes the logical screen, including the global palette. BackgroundIndex identifies the background color. DisposalNone keeps the previous image, DisposalBackground restores the background and DisposalPrevious restores the earlier state. The caller applies these operations during playback.

A LoopCount of zero repeats indefinitely. A positive value counts repeats after the first pass. A missing repeat instruction gives -1. The decoder accepts at most gif.MaxFrames (4,096) frames with a combined pixel count up to gif.MaxPixels.

### Reading a GIF

Use `gif.DecodeConfig(&mut r)` to read GIF87a or GIF89a dimensions and the global palette. Use `gif.Decode(&mut r)` from the beginning of the stream to get the first frame as an owned image.Paletted.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "image/gif"
)

func main() {
    data, bad := hex.DecodeString("474946383961020001008000001020304050602c0000000002000100000202440a003b")
    if bad != nil { return }
    r := bytes.NewReader(data)
    p, err := gif.Decode(&mut r)
    if err != nil { return }
    println(int(p.ColorIndexAt(1, 0)))
}
```

This prints `1`. Decode stops after the first frame's data blocks. It preserves the frame offset within the logical screen, applies local palettes and transparency and reorders interlaced rows. Read the returned palette through `t := &p.Palette`. Inspect the error before accessing a frame. A failed read returns an empty result. A frame is limited to gif.MaxPixels (16,777,216 pixels) and gif.MaxDataBytes (67,108,864 compressed bytes).

### Writing PNG files

Use `png.Encode(&mut dst, src)` for a borrowed image.Image. Pass an io.Writer by exclusive reference. Check the returned error before reading the output.

```gown
package main

import (
    "bytes"
    "image"
    "image/color"
    "image/png"
)

func main() {
    p := image.NewNRGBA64(image.Rect(0, 0, 2, 1))
    p.SetNRGBA64(1, 0, color.NRGBA64{R: 15, A: 0})
    var dst bytes.Buffer
    enc := png.Encoder{CompressionLevel: png.BestSpeed}
    if enc.EncodeNRGBA64(&mut dst, p) != nil { return }
    q, err := png.Decode(&mut dst)
    if err != nil { return }
    c := q.At(1, 0)
    println(int(c.R))
}
```

This prints `15`. The generic Encode path receives premultiplied channels. It emits 16-bit RGB for an opaque image and 16-bit RGBA otherwise. Use EncodeNRGBA64 to preserve straight color at zero alpha. Use EncodePaletted for 1 to 256 palette entries. It chooses 1, 2, 4 or 8 bits per index. These three operations are package functions and methods on png.Encoder.

Choose DefaultCompression, NoCompression, BestSpeed or BestCompression from image/png. Other integer levels select the default. Output starts at the upper left of the source bounds. Invalid sizes, bad palette entries, output beyond the PNG limits and short writes return errors. A failed write may leave part of a file.

### Decoding PNG pixels

Call `png.Decode(&mut r)` on a reader positioned at the PNG signature. Success returns an owned image.NRGBA64 with straight 16-bit channels. Use At or NRGBA64At to keep colors at zero alpha. RGBA64At gives premultiplied values for drawing.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "image/png"
)

func main() {
    data, bad := hex.DecodeString("89504e470d0a1a0a0000000d4948445200000002000000010806000000f4227f8a0000001149444154789c63f8dfc0e0c0f05f9001000fe002d01d50771b0000000049454e44ae426082")
    if bad != nil { return }
    r := bytes.NewReader(data)
    p, err := png.Decode(&mut r)
    if err != nil { return }
    pixel := p.At(0, 0)
    println(int(pixel.A))
}
```

The first pixel has 8-bit alpha 64, so this prints `16448`. The decoder supports grayscale, true color, indexed, grayscale with alpha and true color with alpha, including packed samples, transparency keys and Adam7 passes. Errors return an empty image. Decode limits output to png.MaxPixels (16,777,216 pixels) and stored compressed data to png.MaxDataBytes (67,108,864 bytes including four bytes per nonempty IDAT). DecodeConfig can inspect a header above those limits.

### Reading a PNG header

Use `png.DecodeConfig(&mut r)` with an io.Reader. The call consumes the header and returns an owned image.Config and an error. Check the error before using the dimensions.

```gown
package main

import (
    "bytes"
    "encoding/hex"
    "image/png"
)

func main() {
    wire, bad := hex.DecodeString("89504e470d0a1a0a0000000d494844520000000c0000002208060000006bd338a1")
    if bad != nil { return }
    r := bytes.NewReader(wire)
    cfg, err := png.DecodeConfig(&mut r)
    if err != nil { return }
    println(cfg.Width)
}
```

This prints `12`. The example contains just a header. For direct colors, reading stops after IHDR. For indexed colors, reading stops after the transparency table or the first IDAT header. Start again at byte zero to decode the pixels. ColorModel is the name Gray, Gray16, RGBA, RGBA64, NRGBA, NRGBA64 or Palette. For Palette, use `p := &cfg.Palette` and `c, ok := p.At(i)` to read an entry with premultiplied channels. The configuration can outlive the reader. The header check leaves later pixel data and the end marker unchecked.

### YCbCr and alpha planes

Use `image.NewYCbCr(r, ratio)` or `image.NewNYCbCrA(r, ratio)`. Choose image.YCbCrSubsampleRatio444, 422, 420, 440, 411 or 410 with the same prefix. Each constructor owns separate Y, Cb and Cr byte buffers. The second also owns A and stores the first three planes in the embedded YCbCr field.

```gown
package main

import "image"

func main() {
    r := image.Rect(0, 0, 4, 2)
    p := image.NewYCbCr(r, image.YCbCrSubsampleRatio420)
    i := p.COffset(1, 1)
    cb := &mut p.Cb
    cb[i] = 95
    pixel := p.YCbCrAt(0, 0)
    println(int(pixel.Cb))
}
```

This prints `95` because the four pixels at the top left share a chroma sample. YOffset, COffset and AOffset compute indices from the rectangle origin and the corresponding stride. Check coordinates before indexing. At, YCbCrAt and NYCbCrAAt return zero values outside the image. RGBA64At returns the premultiplied conversion of that value. Both images implement image.Image and provide Bounds and Opaque.

Pass the integer ratio constant directly. `s := image.YCbCrSubsampleRatio{Value: ratio}` provides `s.String()` for display. An unrecognized integer selects the 4:4:4 layout. You may borrow distinct planes for writing at the same time. Finish those writes before reading the whole image or moving it. A whole image contains a nested rectangle and owned buffers. This layout cannot be sent to a worker or through a channel.

### Drawing, masks and indexed pixels

Use `"image/draw"` with the alloc or std profile. Borrow a source image and pass an exclusive destination. `draw.Src` replaces the covered region. `draw.Over` places the source over the existing pixels.

```gown
package main

import (
    "image"
    "image/color"
    "image/draw"
)

func main() {
    r := image.Rect(0, 0, 3, 3)
    dst := image.NewRGBA64(r)
    white := image.White()
    mask := image.NewAlpha16(r)
    mask.SetAlpha16(1, 1, color.Alpha16{A: 32768})
    draw.DrawMask(&mut dst, r, white, r.Min, mask, r.Min, draw.Src)
    pixel := dst.At(1, 1)
    println(int(pixel.A))
}
```

This prints `32768`. Both sample points correspond to the original minimum of the destination rectangle. Drawing clips all three rectangles together. Use `draw.Draw(&mut dst, r, src, sp, draw.Over)` without a mask. For a copy inside one image, use `draw.DrawWithin(&mut dst, r, sp, draw.Src)`. A second loan of the destination in the same call fails at compile time.

`image.NewUniform(c)` stores a premultiplied RGBA64 snapshot. Black, White, Transparent and Opaque construct uniform images. `image.NewPaletted(r, table)` takes ownership of a color.Palette. Set chooses the nearest entry. Use SetColorIndex and ColorIndexAt for byte indices. An out-of-bounds read uses index zero. A missing entry gives transparent black. A borrowed `&image.PalettedImage` exposes Bounds, RGBA64At and ColorIndexAt.

A `&mut draw.Image` or `&mut draw.RGBA64Image` supports Bounds, RGBA64At, Set and SetRGBA64. Use `op := draw.Op{Value: draw.Src}` or `var op draw.FloydSteinberg` with `op.Draw(&mut dst, r, src, sp)`. Both implement draw.Drawer. The latter diffuses rounding errors to nearby pixels that have yet to be drawn.

### Images, pixels and rectangles

Import `"image"` and `"image/color"` with the alloc or std profile. `image.Pt(x, y)` returns a Point. `image.Rect(x0, y0, x1, y1)` orders the corners. The minimum belongs to the rectangle and the maximum is excluded. Use `p := r.Min` to copy a point or `p := &r.Min` to read it through a shared reference.

```gown
package main

import (
    "image"
    "image/color"
)

func main() {
    bounds := image.Rect(-2, -1, 4, 8)
    dst := image.NewRGBA(bounds)
    pixel := color.RGBA{R: 21, G: 7, A: 255}
    dst.SetRGBA(2, 0, pixel)
    got := dst.RGBAAt(2, 0)
    println(int(got.R))
}
```

This prints `21`. Point has Add, Sub, Mul, Div, Eq, In, Mod and String methods. Use Mod with positive dimensions. Rectangle has Dx, Dy, Size, Add, Sub, Inset, Intersect, Union, Empty, Eq, Overlaps, In, Canon and String. A rectangle can also act as a mask. Its At method returns an opaque value inside and a transparent one outside.

Use NewRGBA, NewRGBA64, NewNRGBA, NewNRGBA64, NewAlpha, NewAlpha16, NewGray, NewGray16 or NewCMYK. Each buffer owns Pix, with Stride bytes between rows and bounds in Rect. A borrowed `&image.Image` or `&image.RGBA64Image` supplies Bounds and RGBA64At. Concrete buffers also provide At, Set, SetRGBA64, PixOffset and Opaque. Use a format-specific method pair such as NRGBAAt and SetNRGBA to preserve straight channels. Sixteen-bit components use big-endian order.

Writes outside the rectangle have no effect. At returns a zero value of the pixel type there. PixOffset computes an offset without checking it. Use the pixel methods for checked access. Constructors reject reversed or overflowing dynamic dimensions through the checked allocation path. Validate sizes before constructing an image from external input.

### Converting colors and choosing a palette

Import `"image/color"` and `"image/color/palette"` with the alloc or std profile. A borrowed `&color.Color` supplies `RGBA() (uint32, uint32, uint32, uint32)`. It reports 16-bit red, green, blue and alpha channels. Each color channel is multiplied by alpha. RGBA and RGBA64 already store premultiplied values. NRGBA and NRGBA64 store straight channels.

```gown
package main

import (
    "image/color"
    "image/color/palette"
)

func main() {
    pixel := color.NRGBA{R: 255, A: 128}
    c := color.RGBAModel(pixel)
    println(int(c.R))
    web := palette.WebSafe()
    nearest, ok := web.Convert(pixel)
    if !ok { return }
    web.Set(0, nearest)
}
```

This prints `128`. Each model is a typed function. Use `RGBAModel`, `RGBA64Model`, `NRGBAModel`, `NRGBA64Model`, `GrayModel`, `Gray16Model`, `AlphaModel`, `Alpha16Model`, `YCbCrModel`, `NYCbCrAModel` or `CMYKModel` with a shared color. Models read the RGBA channels. An unnecessary round trip through the interface can change straight or YCbCr values, especially at zero alpha. Keep a value of the desired type directly to preserve its original components.

`RGBToYCbCr`, `YCbCrToRGB`, `RGBToCMYK` and `CMYKToRGB` take and return uint8 components. `Black()`, `White()`, `Opaque()` and `Transparent()` return independent values. `palette.Plan9()` and `palette.WebSafe()` return owned palettes with 256 and 216 entries. `color.NewPalette(n)` creates a zeroed table. Use `Len()`, `Set(i, c)`, `At(i)`, `Index(c)` and `Convert(c)`. Set returns false for an invalid index. At and Convert return an RGBA64 and a success flag. Index picks the earliest closest entry, using all four channels. On an empty table Index returns zero and Convert returns false.

### Writing ZIP and ZIP64 archives

`zip.NewWriter(&mut dst)` borrows its destination exclusively in the alloc and std profiles. `Create(name)` copies the name and defaults to DEFLATE. `CreateHeader(header)` consumes a `zip.FileHeader` with `zip.Store` or `zip.Deflate`. A trailing slash creates an empty directory. Give each member a relative path with forward slashes.

```gown
package main

import (
    "archive/zip"
    "bytes"
    "io"
)

func main() {
    var buf bytes.Buffer
    w := zip.NewWriter(&mut buf)
    entry, err := w.Create("note.txt")
    if err != nil { return }
    n, issue := io.WriteString(&mut entry, "hello")
    if issue != nil || w.Close() != nil { return }
    println(n)
}
```

The example prints `5`. Finish using the entry before creating another one, calling `Flush` or closing the archive. The compiler rejects overlapping writes. `SetComment` copies up to 65,535 bytes. `SetOffset` takes the length of a prefix already written to the destination. It returns an error for a negative or late offset. `Flush` synchronizes any active compressor. `Close` finishes the last member and writes the central directory, switching to ZIP64 when required. It leaves the destination open. Check its error to detect incomplete output. Automatic cleanup releases memory without writing a missing directory.

### Reading ZIP and ZIP64 archives

`zip.NewReader(src, size)` reads from a shared `io.ReaderAt` in the alloc or std profile. The returned Reader owns its central directory and the compressed member bytes. The input loan ends at construction. In the std profile, `zip.OpenReader(path)` reads a file and closes the host handle before returning. Close its ReadCloser to release the archive. Independently opened members stay valid.

The example uses [Go's dd.zip fixture](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/testdata/dd.zip). It prints `25` after checking the data descriptor and checksum.

```gown
package main

import (
    "archive/zip"
    "bytes"
    "encoding/hex"
    "io"
)

func main() {
    wire, err := hex.DecodeString("504b0304140008000800ca68423e0000000000000000000000000800000066696c656e616d650bc9c82c5600a2448592d4e21220515192969993aac70500504b0708d3d6e3a21800000019000000504b01021400140008000800ca68423ed3d6e3a2180000001900000008000000000000000000000000000000000066696c656e616d65504b05060000000001000100360000004e0000000000")
    if err != nil { return }
    src := bytes.NewReader(wire)
    r, problem := zip.NewReader(src, int64(len(wire)))
    if problem != nil { return }
    m, issue := r.Open("filename")
    if issue != nil { return }
    body, status := io.ReadAll(&mut m)
    if m.Close() == nil && status == nil { println(len(body)) }
}
```

Use `files := &r.File`, then `f := &files[i]` and `h := &f.FileHeader` to inspect Name, Method, CRC32 and the size fields. File.DataOffset returns the position of the compressed bytes. File.OpenRaw reads those bytes without decompression. File.Open and Reader.Open return an owned Member with Read and Close. Each open copies the compressed data. Use a bounded destination for untrusted input. Read through EOF to validate sizes and CRC-32.

This port supports Store, Deflate, single-disk ZIP64 and UTF-8 text. Use `errors.Is` with `zip.ErrFormat`, `zip.ErrAlgorithm`, `zip.ErrChecksum` and `io.ErrUnexpectedEOF`. Reader.Open looks up exact, valid file paths. Directory enumeration uses Reader.File. No operation extracts paths to disk.

### Reading and writing USTAR archives

Import `"archive/tar"` with the alloc or std profile. `tar.NewWriter(&mut dst)` borrows the output exclusively. `WriteHeader(h)` borrows the header for one call. Write exactly `h.Size` bytes for a regular file. `Flush()` checks the entry and writes block padding. `Close()` finishes the archive with two zero blocks and leaves the destination open. Check its result to detect missing data.

```gown
package main

import (
    "archive/tar"
    "bytes"
    "io"
)

func main() {
    var buf bytes.Buffer
    w := tar.NewWriter(&mut buf)
    h := tar.Header{Name: "note.txt", Size: 3, Mode: 420}
    if w.WriteHeader(h) != nil { return }
    _, err := io.WriteString(&mut w, "abc")
    if err != nil || w.Close() != nil { return }
    r := tar.NewReader(&mut buf)
    item, problem := r.Next()
    if problem == nil { println(item.Size) }
}
```

`Next()` skips any unread body and padding. Its owned Header stays valid across calls. At the end of an entry, Read returns `io.EOF` and Next advances. At the end of the archive, Next returns `io.EOF`. The reader borrows the input exclusively until its last use. Pass these handles to helpers as `&mut tar.Reader` or `&mut tar.Writer`. The body also supports `io.Reader` or `io.Writer`.

The header has Name, Linkname, Uname and Gname strings, Size, Mode, Uid, Gid, Devmajor, Devminor, ModTime in whole Unix seconds, Typeflag and Format. TypeRegA selects TypeReg or TypeDir from the trailing slash. TypeLink, TypeSymlink, TypeChar, TypeBlock, TypeDir and TypeFifo carry no body. TypeCont accepts data. The writer accepts FormatUnknown and FormatUSTAR. This subset uses ASCII names and octal fields. PAX, GNU, sparse entries and filesystem extraction remain outside it. Treat names as untrusted data.

Use `errors.Is` with `tar.ErrHeader`, `tar.ErrFieldTooLong`, `tar.ErrWriteTooLong` and `tar.ErrWriteAfterClose`. An overlong write returns the number of bytes accepted. A short body can be completed after a failed Flush. Underlying I/O failures persist.

### Reading bzip2 streams

Import `"compress/bzip2"` in the alloc or std profile. `bzip2.NewReader(&mut src)` creates a reader for a bzip2 file, including consecutive files. Its first Read validates the file header. The source stays exclusively borrowed through the reader's last use. Pass the handle to helpers as `&mut io.Reader`.

```gown
package main

import (
    "bytes"
    "compress/bzip2"
    "encoding/hex"
    "io"
)

func main() {
    data, err := hex.DecodeString("425a6839314159265359648cbb73000000010038002000219819846177245385090648cbb730")
    if err != nil { return }
    src := bytes.NewReader(data)
    r := bzip2.NewReader(&mut src)
    out, problem := io.ReadAll(&mut r)
    if problem == nil { println(len(out)) }
}
```

Read through EOF to check block and file checksums. Use a bounded destination for untrusted input. A short stream reports `io.ErrUnexpectedEOF`. To inspect structural failures, declare `var cause bzip2.StructuralError`, test `errors.As(err, &mut cause)` and read `cause.Error()`. The reader owns its decoding tables and releases them automatically. The source remains open. The package provides decompression only.

### Reading and writing gzip streams

Use `"compress/gzip"` in the alloc or std profile. `gzip.NewWriter(&mut dst)` returns a writer at the default level. `gzip.NewWriterLevel(&mut dst, level)` also returns an error. Levels use `gzip.NoCompression`, `gzip.HuffmanOnly`, `gzip.DefaultCompression` or the range from `gzip.BestSpeed` through `gzip.BestCompression`.

```gown
package main

import (
    "bytes"
    "compress/gzip"
    "io"
)

func main() {
    var b bytes.Buffer
    w := gzip.NewWriter(&mut b)
    p := []byte{97, 98, 99}
    n, err := w.Write(p)
    if err != nil || n != len(p) { return }
    if w.Close() != nil { return }
    r, problem := gzip.NewReader(&mut b)
    if problem != nil { return }
    r.Multistream(false)
    data, failure := io.ReadAll(&mut r)
    if failure == nil && r.Close() == nil { println(len(data)) }
}
```

The writer emits a default header on its first Write, Flush or Close. Use Flush to make buffered data readable. Close writes the final CRC-32 and byte count. The caller still owns the destination. Dropping the writer skips finalization.

A new reader validates the first header. By default it reads consecutive gzip members. Set `r.Multistream(false)` before reading to stop at the end of one member and leave the next byte in the source. Read through EOF before trusting the output. Read may return bytes together with an error. Use `errors.Is` to check for `gzip.ErrHeader`, `gzip.ErrChecksum` and `io.ErrUnexpectedEOF`. An empty source returns `io.EOF` during construction. Close alone does not validate the trailer.

Both handles borrow their endpoint exclusively through the last use. Pass `&mut gzip.Reader` or `&mut gzip.Writer` to helpers. This subset consumes optional header fields without exposing metadata. Use a fresh stream for another endpoint.

### Reading and writing zlib streams

Import `"compress/zlib"` in the alloc or std profile. Use `zlib.NewWriter(&mut dst)` for the default level. `zlib.NewWriterLevel(&mut dst, level)` and `zlib.NewWriterLevelDict(&mut dst, level, dict)` also return an error. Check it before using the writer. Levels match DEFLATE. The package exports `NoCompression`, `HuffmanOnly`, `DefaultCompression`, `BestSpeed` and `BestCompression`.

```gown
package main

import (
    "bytes"
    "compress/zlib"
    "io"
)

func main() {
    var b bytes.Buffer
    w := zlib.NewWriter(&mut b)
    p := []byte{97, 98, 99}
    n, err := w.Write(p)
    if err != nil || n != len(p) { return }
    if w.Close() != nil { return }
    r, problem := zlib.NewReader(&mut b)
    if problem != nil { return }
    out, failure := io.ReadAll(&mut r)
    if failure == nil && r.Close() == nil { println(len(out)) }
}
```

The writer sends its header on the first Write, Flush or Close. Flush makes pending bytes available. Close writes the final block and Adler-32 checksum. The destination stays open. Use `&mut zlib.Writer` when a helper needs Flush.

`zlib.NewReader(&mut src)` and `zlib.NewReaderDict(&mut src, dict)` validate the header immediately. Test for `zlib.ErrHeader` and `zlib.ErrDictionary` with `errors.Is`. The reader ignores an unused dictionary. It reports `io.ErrUnexpectedEOF` on truncation and `zlib.ErrChecksum` on a wrong trailer. A Read can return bytes and an error together. Read through EOF to verify the checksum. Closing early skips that check. One reader consumes one stream.

Both constructors with a dictionary borrow it only during the call. The writer records the checksum of the entire dictionary and copies the history it needs. Give the reader the same original bytes. The stream keeps exclusive access to its endpoint through the last use, including any deferred Close. Create a new stream to change endpoints.

### Writing raw DEFLATE streams

Use `flate.NewWriter(&mut dst, level)` in the alloc or std profile. Check the returned error before using the writer. Choose `flate.NoCompression` (0), `flate.HuffmanOnly` (−2), `flate.DefaultCompression` (−1) or a level from `flate.BestSpeed` (1) through `flate.BestCompression` (9). Other levels return an error. `flate.NewWriterDict(&mut dst, level, dict)` also accepts a preset dictionary. Supply the original dictionary to the reader. The writer copies the history it needs before the call returns.

```gown
package main

import (
    "bytes"
    "compress/flate"
    "io"
)

func main() {
    var b bytes.Buffer
    w, err := flate.NewWriter(&mut b, flate.DefaultCompression)
    if err != nil { return }
    data := []byte{97, 98, 99}
    n, problem := w.Write(data)
    if problem != nil || n != len(data) { return }
    if w.Close() != nil { return }
    r := flate.NewReader(&mut b)
    out, failure := io.ReadAll(&mut r)
    if failure == nil { println(len(out)) }
}
```

The writer keeps an exclusive loan of the destination through its last use. Pass it as `&mut flate.Writer` or `&mut io.WriteCloser`. Use `Flush()` to let the receiver decode pending bytes while the stream remains open. Call `Close()` to finish the stream and check its result. Repeating a successful Close returns nil. Later writes and flushes fail. A short write without an error becomes `io.ErrShortWrite`. Output errors persist through Close.

The destination stays open. Dropping the writer releases its storage without finishing the stream. Use `defer w.Close()` only if it is safe to ignore the final status. Encoded bytes can differ from Go's output. Create another writer for a new stream.

### Reading raw DEFLATE streams

Import `"compress/flate"` in the alloc or std profile. `flate.NewReader(&mut source)` creates a local reader for a raw DEFLATE bit stream. `flate.NewReaderDict(&mut source, dict)` copies up to the last 32 KiB of a preset dictionary during construction. You can change or release the dictionary after that call. Both readers borrow the source exclusively through their last use.

```gown
package main

import (
    "bytes"
    "compress/flate"
    "io"
)

func main() {
    raw := []byte{1, 3, 0, 252, 255, 97, 98, 99}
    input := bytes.NewReader(raw)
    r := flate.NewReader(&mut input)
    defer r.Close()
    out, err := io.ReadAll(&mut r)
    if err == nil { println(len(out)) }
}
```

Use `Read(&mut dst)` or pass the reader as `&mut io.ReadCloser`. Read can return useful data with an error. Process the byte count first. A truncated stream gives `io.ErrUnexpectedEOF`. Use `var cause flate.CorruptInputError` and `errors.As(err, &mut cause)` to inspect a corrupt stream. Convert the cause to `int` for the number of input bytes consumed when the error was detected. `Close()` reports a previous read failure and leaves the source open.

Stored blocks and blocks with fixed or dynamic Huffman codes share the same window. The reader stops at the end of the raw stream. A zlib or gzip header requires a separate wrapper. Use a new reader for each stream.

### Compressing data with LZW

Import `"compress/lzw"` in the alloc or std profile. Use `lzw.LSB` for least significant bits first and `lzw.MSB` for most significant bits first. Both endpoints must use the same order and literal width. The width ranges from 2 through 8. Each byte must fit that many bits.

```gown
package main

import (
    "bytes"
    "compress/lzw"
    "io"
)

func main() {
    src := []byte{1, 2, 1, 2, 1}
    var dst bytes.Buffer
    w := lzw.NewWriter(&mut dst, lzw.LSB, 2)
    _, err := w.Write(src)
    if err != nil || w.Close() != nil { return }
    r := lzw.NewReader(&mut dst, lzw.LSB, 2)
    defer r.Close()
    out, failure := io.ReadAll(&mut r)
    if failure == nil && bytes.Equal(src, out) { println(len(out)) }
}
```

| Operation | Contract |
|---|---|
| `lzw.NewWriter(&mut sink, order, width)` | Borrows an `io.Writer` exclusively. Each `Write(data)` reads the input, retains the unfinished code and returns the accepted count and an error. |
| `lzw.NewReader(&mut source, order, width)` | Borrows an `io.Reader` exclusively. `Read(&mut dst)` drains decoded bytes before reporting a pending error. Missing end codes give `io.ErrUnexpectedEOF`. |
| `Close()` | Finalizes a writer or stops a reader. The underlying stream remains open. Use an explicit call to check the result. A deferred call keeps the endpoint loan live through scope exit. |

Keep handles local. Pass `&mut lzw.Writer` or `&mut lzw.Reader` to a helper. Both implement the corresponding I/O closer interface. The compiler releases the owned dictionary and scratch buffer when the handle leaves scope. Call `Close` to write the end code and any remaining bytes. Invalid configuration surfaces on the first operation. Create a fresh handle to change streams. Reset and the separate TIFF code-width convention are outside this subset.

### Encoding basic values with gob

Import `"encoding/gob"` in the alloc or std profile. Construct an encoder from an `io.Writer` and a decoder from an `io.Reader`. Each borrows its stream exclusively through the last use. Bind each handle locally and pass it to helpers as `&mut gob.Encoder` or `&mut gob.Decoder`.

```gown
package main

import (
    "bytes"
    "encoding/gob"
)

func main() {
    var b bytes.Buffer
    enc := gob.NewEncoder(&mut b)
    n := 7
    if enc.Encode(n) != nil { return }
    dec := gob.NewDecoder(&mut b)
    var result int16
    if dec.Decode(&mut result) == nil { println(result) }
}
```

`Encode(value)` reads a named value and writes one complete message. `Decode(&mut destination)` consumes one message and assigns the result only on success. Both return an `error`. Reading a new length at the end of the stream returns `io.EOF`. A partially read length or body returns `io.ErrUnexpectedEOF`. A short write without a reported error returns `io.ErrShortWrite`.

| Value | Wire and destination rules |
|---|---|
| `bool` | Its own wire type. |
| `int`, `int8`, `int16`, `int32`, `int64` | Signed integers share a wire type. Reject a result outside the destination range. |
| `byte`, `uint8`, `uint16`, `uint32`, `uint64` | Unsigned integers share a second wire type. Signed and unsigned values cannot be interchanged. |
| `float32`, `float64` | Use the Go float64 representation. Narrowing allows infinities and rejects finite overflow. |
| `[]byte`, `string` | Distinct wire types. Decode into a whole owner or owned field. Strings require valid UTF-8 without NUL. Bytes may contain any value. |

Records, maps, arrays, other slices, interfaces, registration and custom codecs are outside this subset. The decoder checks the singleton field and rejects trailing data within the frame.

### Encoding JSON with encoding/json/v2

Import `"encoding/json/v2"` to bind `json`. The original `"encoding/json"` also binds `json`. Give at least one path an alias when using both. The compiler specializes the following calls for the named input or destination type.

```gown
package main

import (
    "bytes"
    "encoding/json/v2"
)

type Event struct {
    Label string
    Data []byte
}

func main() {
    event := Event{Label: "<ok>", Data: []byte{0, 255}}
    var buf bytes.Buffer
    if json.MarshalWrite(&mut buf, event) != nil { return }
    println(buf.String())
    var saved Event
    if json.UnmarshalRead(&mut buf, &mut saved) == nil {
        println(saved.Label)
    }
}
```

This prints `{"Label":"<ok>","Data":"AP8="}` and `<ok>` on separate lines.

| Call | Ownership and result |
|---|---|
| `data, err := json.Marshal(value)` | Borrow the value and return owned bytes and an error. |
| `json.MarshalWrite(&mut writer, value)` | Borrow the writer exclusively and the value for reading. Write one complete encoding without a newline. A short write returns `io.ErrShortWrite`. |
| `json.Unmarshal(data, &mut result)` | Validate one complete value. Replace the destination only after successful decoding. |
| `json.UnmarshalRead(&mut reader, &mut result)` | Read a finite source through EOF before decoding. A read error leaves the destination unchanged. |

Use the same data shapes as `encoding/json`, including tagged records, signed integers, uint32, strings and supported collections. A standalone `bool` is also accepted. Byte slices encode as padded Base64 strings. Other slices encode as arrays. Text keeps HTML and JavaScript punctuation. Field matching is case sensitive and ignores unknown members. Reject duplicate names, including equivalent escapes, even in ignored objects. Reject malformed UTF-8, invalid surrogate pairs and binary strings containing line breaks.

`null` produces a zero value. Successful decoding replaces the complete destination, including missing fields. An error leaves the old value intact. Maps use sorted keys. Gown strings exclude NUL. There are no stored reader or writer references. [The executable cases](../tests/pass/go-json-v2.gown) cover both import paths. Options, float targets, custom codecs, token streams and merging into a populated destination remain open.

### Parsing text templates

Import `"text/template/parse"` in alloc or std to inspect a single template. For execution use [text/template](#text-templates). Both use the same parser. An empty delimiter selects the default for that side.

```gown
package main

import "text/template/parse"

func main() {
    tree := parse.New("welcome")
    tree.Mode = parse.SkipFuncCheck
    err := tree.Parse("Hi  [[- . | html ]]!", "[[", "]]")
    if err != nil { return }
    root := &tree.Root
    println(root.String())
}
```

This prints `Hi[[. | html]]!`. Use a minus sign with whitespace just inside either delimiter to trim adjacent spaces, tabs and line breaks. In `{{-3}}` the sign belongs to the number. A comment starts with `/*` immediately after the opening delimiter or its trim marker and ends with `*/` immediately before the closing delimiter or its marker.

| Operation | Result |
|---|---|
| `parse.New(name)`, `tree.Parse(text, left, right)` | Set Mode before parsing. A failed parse returns an error and preserves the previous root. |
| `parse.Parse(name, text, left, right)` | Return one owned Tree and an error. A tree has Name, ParseName, Mode and Root. |
| `parse.ParseComments`, `parse.SkipFuncCheck` | Combine mode bits to retain comment nodes and allow function names without a function map. Default parsing skips comments and rejects unknown functions. |
| `parse.IsEmptyTree(root)` | True for a list containing only whitespace and comments. |
| `root.Nodes`, `node.Terms` | Borrow nodes in order. Terms contain operands and pipe separators. Each term owns its spelling in Text. |
| `Type()`, `Position()`, `String()` | Inspect a list, node or term. Offsets count original bytes from zero. String normalizes spacing between operands and preserves delimiters. |
| `tree.ErrorContext(node)` | Return a location and rendered node text. Lines start at one, byte columns at zero. |
| `tree.Copy()`, `root.CopyList()`, `root.Copy()`, `node.Copy()` | Independent snapshots. A tree copy discards parsing mode. |

Lists use `NodeList`. Nodes use `NodeText`, `NodeAction` or `NodeComment`. Terms use `NodeDot`, `NodeField`, `NodeIdentifier`, `NodeNumber`, `NodeString`, `NodeBool`, `NodeNil` or `NodePipe`. [The tests](../tests/pass/go-template-parse.gown) show inspection and execution. The parser covers flat pipelines with signed integers and Gown-representable strings. Function maps, control blocks, nested pipelines and multiple definitions remain open. Execution also checks which operands and functions it can evaluate.

### Reading source tokens with text/scanner

Import `"text/scanner"` in alloc or std. `Init(&mut reader)` reads a finite input into private storage and returns any read error. It keeps the bytes already received. The reader is free for reuse when Init returns.

```gown
package main

import (
    "bytes"
    "text/scanner"
)

func main() {
    input := bytes.NewBufferString("π 0x10")
    var s scanner.Scanner
    if s.Init(&mut input) != nil { return }
    for {
        tok := s.Scan()
        if tok == scanner.EOF { break }
        println(scanner.TokenString(tok))
        println(s.TokenText())
    }
}
```

This prints `Ident`, `π`, `Int` and `0x10` on separate lines. `Scan()` returns an integer code for `EOF`, `Ident`, `Int`, `Float`, `Char`, `String`, `RawString`, `Comment` or an individual code point. `Peek()` looks ahead and `Next()` consumes one code point. Both ignore a leading byte order mark. Next clears the current token and invalidates its position.

| Setting or result | Contract |
|---|---|
| `Mode` | The default `GoTokens` recognizes identifiers, numbers, quoted characters, strings, raw strings and comments. It skips comments. Zero returns individual code points. |
| Mode bits | Combine `ScanIdents`, `ScanInts`, `ScanFloats`, `ScanChars`, `ScanStrings`, `ScanRawStrings`, `ScanComments` and `SkipComments` with bitwise OR. ScanFloats includes integers. SkipComments requires ScanComments. |
| `Whitespace` | A bit mask for code points below 64. `GoWhitespace` selects tab, newline, carriage return and space. |
| `ScanWith(test)` | A synchronous `func(int, int) bool` receives the code point and its zero-based index in a possible identifier. It applies to one Scan call. |
| `Position` and `Pos()` | Use `p := &s.Position` for the start and `q := s.Pos()` for the following character. Positions have Filename, zero-based byte Offset, one-based Line and code point Column, IsValid and String. Init preserves Filename. |
| `TokenText()` and `TokenBytes()` | Both return owned snapshots. Text replaces each invalid UTF-8 byte and NUL with U+FFFD. Bytes preserve the input exactly. |
| `ErrorCount` and `LastError` | Track errors since Init. Lookahead can report an error in the following character. Check Init's returned error for the original I/O failure. |

[The scanner cases](../tests/pass/go-text-scanner.gown) show partial input, custom identifiers and changing modes. The scanner uses memory proportional to the whole input. Lazy streaming and stored callbacks remain outside this port.

### Aligning text columns with tabs

Import `"text/tabwriter"`. Create a writer with `tabwriter.NewWriter(&mut output, minwidth, tabwidth, padding, padchar, flags)`. It borrows the destination exclusively until the last use. The output must implement `io.Writer`.

```gown
package main

import (
    "bytes"
    "text/tabwriter"
)

func main() {
    var dst bytes.Buffer
    w := tabwriter.NewWriter(&mut dst, 0, 8, 1, 32, 0)
    src := bytes.NewBufferString("a\t1\nlong\t2")
    n, err := w.Write(src.Bytes())
    if err != nil || n != src.Len() { return }
    if w.Flush() != nil { return }
    println(dst.String())
}
```

The output is `a    1` and `long 2` on separate lines. Horizontal tabs end hard columns. Vertical tabs end soft columns. Newlines finish rows. A form feed ends the alignment block and starts a new one. Each Unicode code point counts as one column. Widths can differ from a terminal's visual cell widths.

| Option | Effect |
|---|---|
| `FilterHTML` | Count tags as zero width and entities as one code point. |
| `StripEscape` | Remove the `tabwriter.Escape` bytes that bracket literal input. |
| `AlignRight` | Pad before nonempty cells. Tab padding forces left alignment. |
| `DiscardEmptyColumns` | Drop padding for entirely empty soft columns. |
| `TabIndent` | Use tabs for leading empty cells. |
| `Debug` | Mark column and section boundaries with visible separators. |

Combine flags with bitwise OR. Widths and padding must be nonnegative and fit the buffer size limit. A pad byte must lie between 0 and 255. Flags must be nonnegative. An invalid constant fails with `E105`. A dynamic value outside these limits traps before allocation. Zero tab width disables tab padding. `Write` reports the byte count consumed and any error. `Flush` writes outstanding data and returns an error. A short write without an error produces `io.ErrShortWrite`. The caller owns the destination. Flush explicitly to check delivery. An optional `defer w.Flush()` extends the loan through scope exit and discards the result. See [the writer tests](../tests/pass/go-tabwriter.gown).

### Canonical JSON and floating point numbers

Use the std profile for `jsontext.Value.Canonicalize` and `jsontext.AppendFloat`. Quoting and the other [value methods](#owning-and-formatting-json-values) also work with alloc.

```gown
package main

import (
    "bytes"
    "encoding/json/jsontext"
)

func main() {
    b := bytes.NewBufferString("{\"z\":-0,\"a\":1.500}")
    var value jsontext.Value
    if value.UnmarshalJSON(b.Bytes()) != nil { return }
    if value.Canonicalize() != nil { return }
    println(value.String())
}
```

This prints `{"a":1.5,"z":0}`. The method takes exclusive access, rejects malformed input and duplicate decoded names, minimizes string escapes and sorts each object's names by UTF-16 code units. Array order is preserved. Numbers use double precision. Integers beyond the exact range can lose precision. Overflow saturates to a finite limit. Errors leave the receiver unchanged.

`jsontext.AppendFloat(dst, number, bits)` takes an owned byte slice, a float64 and a width of 32 or 64. It returns owned bytes and preserves negative zero. A known invalid width fails with `E105`. A dynamic invalid width traps. The [numeric examples](../tests/pass/go-jsontext-canonical.gown) follow the pinned Go implementation for nonfinite values. Its raw `NaN`, `+Inf` and `-Inf` output cannot be used as JSON numbers. Check `math.IsNaN` and `math.IsInf` before appending untrusted floating point values.

### Owning and formatting JSON values

A `jsontext.Value` owns raw bytes. Use `UnmarshalJSON` to copy bytes into it. The call accepts malformed input for later inspection. Use `IsValid` to check syntax, UTF-8, surrogate pairs and unique object member names. The zero value marshals as `null` and has no input to validate.

```gown
package main

import (
    "bytes"
    "fmt"
    "encoding/json/jsontext"
)

func main() {
    data := bytes.NewBufferString(" { \"a\" : \"\\u0078\" } ")
    var value jsontext.Value
    if value.UnmarshalJSON(data.Bytes()) != nil { return }
    data.Reset()
    original := value.Clone()
    if value.Format() != nil { return }
    println(value.String())
    fmt.Println(original.IsValid())
}
```

The program prints `{"a":"x"}` and `true`. A clone has independent storage. `MarshalJSON()` returns owned bytes and an error. Use this method for binary input. `String()` returns owned text and requires valid UTF-8 without NUL. `Kind()` examines only the first non-space byte. It returns an integer matching one of `KindInvalid`, `KindNull`, `KindFalse`, `KindTrue`, `KindString`, `KindNumber`, `KindBeginObject`, `KindEndObject`, `KindBeginArray` or `KindEndArray`.

| Method | Result on success |
|---|---|
| `Format()` | Check strict validity, remove whitespace and minimize string escapes. Preserve number spelling and object order. |
| `Compact()` | Remove whitespace outside strings. Preserve raw strings and allow duplicate names. |
| `Indent()` | Lay out arrays and objects with tabs. Keep the same permissive string and name rules as Compact. |

Each method borrows the receiver exclusively and preserves it on error. The [value tests](../tests/pass/go-jsontext-value.gown) cover the 10,000-level nesting limit and name collisions after decoding escapes. `AppendFormat(dst, src)` and `AppendFormatString(dst, text)` move a destination byte slice and borrow the input. On error, they append the complete original input and return the error. Supply independent storage for the destination and input.

### Quoting and unquoting JSON strings

Import `"encoding/json/jsontext"` to append a JSON string or decode one. Use `AppendQuote` and `AppendUnquote` for a shared byte slice. Use `AppendQuoteString` and `AppendUnquoteString` for shared text. All four consume the destination and return an owned byte slice and an error. The source must remain independent of that destination.

```gown
package main

import (
    "encoding/json/jsontext"
    "fmt"
)

func main() {
    dst := []byte{62}
    literal, err := jsontext.AppendQuoteString(dst, "a\nb")
    if err != nil { return }
    text, issue := jsontext.AppendUnquote([]byte{}, literal[1:])
    if issue != nil { return }
    fmt.Println(len(literal), len(text), text[1])
}
```

This prints `7 3 10`. The encoded line feed takes two bytes. The decoded one takes a single byte.

- Quoting uses minimal JSON escapes. HTML punctuation and Unicode line separators pass through unchanged. Each invalid UTF-8 byte produces U+FFFD and the function returns an error with the completed result.
- Unquoting requires exactly one quoted value without surrounding whitespace. It combines valid UTF-16 surrogate pairs. The decoded bytes can contain NUL.
- Check the error before using any returned prefix. Invalid sequences can leave partial output, including replacement characters. Use `errors.Is(err, io.ErrUnexpectedEOF)` to identify incomplete input. See [the executable cases](../tests/pass/go-jsontext-quote.gown).

### Template escaping functions

Use the two import paths with distinct local names. Both expose the same seven helpers. They operate on explicitly selected text contexts.

```gown
package main

import (
    page "html/template"
    text "text/template"
)

func main() {
    println(page.HTMLEscaper("<", "A&B", ">"))
    println(text.JSEscapeString("a=b"))
    println(page.URLQueryEscaper("a b", "+"))
}
```

This prints `&lt;A&amp;B&gt;`, `a\u003Db` and `a+b%2B` on separate lines. The [executable cases](../tests/pass/go-template-escape.gown) cover input borrowing, combined imports, writer failures and the `js` pipeline action.

| Function | Input | Result |
|---|---|---|
| `HTMLEscapeString`, `JSEscapeString` | A shared string | An owned escaped string |
| `HTMLEscaper`, `JSEscaper`, `URLQueryEscaper` | Zero or more strings | Join without separators and escape the result |
| `HTMLEscape`, `JSEscape` | An exclusive writer and shared bytes | Write directly and ignore writer errors and short counts |

JavaScript escaping quotes both quotation marks and backslash. It emits uppercase hexadecimal escapes for ASCII controls below space, `<`, `>`, `&`, `=` and nonprinting Unicode characters. The byte writer preserves malformed UTF-8. The HTML writer replaces NUL with U+FFFD. Gown limits variadic arguments to strings. Passing `parts...` moves a `[]string` into the call. Use `slices.Clone` first to retain an independent copy. Callers choose the escape function explicitly. Contextual HTML template execution remains separate work.

### Text templates

Import `"text/template"` with `alloc` or `std`. Use `t := template.New("greeting")` and check the error from `t.Parse("Hello {{. | html}}")`. A successful parse replaces the owned source and instructions. A failed parse preserves the previous program. `t.Name()` returns an independent string. Calling a method on a [moved template](../tests/fail/template-moved.gown) fails with `E204`.

Call `t.Execute(&mut w, "A&B")` with an `io.Writer` to write `Hello A&amp;B`. Check the returned error. Earlier writes survive a later execution error. A template can be executed repeatedly. Syntax and argument errors in a template supplied as data are returned by `Parse` and `Execute` respectively.

Text templates write `{{.}}` verbatim. Use `{{. | html}}` for HTML text. The `html` function does not infer whether an action appears in a URL, script, style or attribute. The [template escaping functions](#template-escaping-functions) in `html/template` require the caller to choose the context.

The [supported actions](../tests/pass/go-template.gown) use string data (`.`), signed integers with base prefixes and separators, escaped double-quoted strings or raw strings between backticks. `len` counts string bytes. `html`, `js` and `urlquery` each escape one input. `printf` takes a format string and integer arguments. The pipe supplies the final argument, so `{{5 | printf "%d:%d" 4}}` produces `4:5`. The engine rejects a mismatched fixed argument or variadic element before calling the function. Call `t.Delims(left, right)` to set delimiters for future parses. Use empty strings to restore the defaults. [Trimming and comments](#parsing-text-templates) work with either form. A final pipe such as `{{. | }}` leaves the preceding expression intact. Consecutive pipes are invalid. User function maps, fields, booleans, variables, conditionals, loops and nested templates remain unsupported.

### HTML text and URL queries

The [escaping cases](../tests/pass/go-escape.gown) use the `alloc` or `std` profile. The string functions borrow text and return independent owners. The result stays valid after its input is replaced.

- `html.EscapeString(s &string) string` escapes ampersands, angle brackets and both quotes. The apostrophe and double quote become the numeric references `&#39;` and `&#34;`.
- Import `"text/template"` for `template.HTMLEscapeString(s &string) string` and `template.HTMLEscape(&mut w, data)`. The [byte version](../tests/pass/go-template.gown) borrows `[]byte` and takes exclusive access to an `io.Writer`. It replaces NUL with U+FFFD, preserves arbitrary bytes outside the six replacements, ignores write errors and has no return value. Use the string result and check the write separately when delivery matters.

- `url.QueryEscape(s &string) string` encodes a query component from UTF-8 bytes. Letters and digits in ASCII and the four characters `-_.~` pass through. A space becomes `+` and a literal plus becomes `%2B`. Each other byte becomes a percent sign and two uppercase hex digits.
- `url.QueryUnescape(s &string) (string, error)` maps plus to space and accepts either case for hex digits. A short or malformed percent sequence returns an empty string and an error. Decoded text must be valid UTF-8 without NUL. All failures discard partial output.

```gown
package main

import (
    "html"
    "net/url"
)

func main() {
    input := "A+B & C"
    println(html.EscapeString(input))
    encoded := url.QueryEscape(input)
    println(encoded)
    decoded, err := url.QueryUnescape(encoded)
    if err != nil { println(err); return }
    println(decoded)
}
```

The three lines are `A+B &amp; C`, `A%2BB+%26+C` and `A+B & C`.

### Readers with a no-op close

```gown
package main

import (
    "io"
    "strings"
)

func main() {
    src := strings.NewReader("abc")
    r := io.NopCloser(&mut src)
    r.Close()
    data, err := io.ReadAll(&mut r)
    if err == nil { println(len(data)) }
    println(src.Len())
}
```

This prints `3` and `0`. Use `io.NopCloser` to pass a reader to an API that borrows an `io.ReadCloser`. Each `Close()` returns `nil` and leaves the original stream open. Reading still advances the original position. In `std`, `io/ioutil.NopCloser` has the same behavior.

The wrapper borrows the source exclusively until its last use. Keep it in its declaring scope and close an owned file separately. A source that exposes both `Read` and the checked `io.WriterTo` signature also supplies `WriteTo` through the wrapper. In this case `io.Copy` forwards to `WriteTo`. A borrow already narrowed to `io.Reader` exposes only `Read`.

### Stream writers and closable readers

```gown
package main

import (
    "bytes"
    "io"
)

func send(dst &mut io.StringWriter, s &string) {
    n, err := dst.WriteString(s)
    if err == nil { println(n) }
}

func main() {
    var dst bytes.Buffer
    send(&mut dst, "λ")
    println(dst.String())
}
```

This prints `2` and `λ`. `io.StringWriter` borrows its receiver exclusively and accepts shared text. Its result counts bytes. `io.ByteWriter` requires `WriteByte(c int) error`. Gown checks the byte range 0 through 255 before dispatch. A known invalid argument fails with `E105`.

A parameter `r &mut io.ReadSeekCloser` provides `Read`, `Seek` and `Close`. It can supply a smaller interface such as `io.ReadSeeker` by borrowing the same receiver. A consuming cleanup method cannot supply a borrowed `Close`.

### Writing at an offset

```gown
package main

import "io"

type Trace struct { Last int }

func (t &mut Trace) WriteAt(p &[]byte, off int) (int, error) {
    t.Last = off
    return len(p), nil
}

func main() {
    var dst Trace
    w := io.NewOffsetWriter(&mut dst, 10)
    w.Seek(3, io.SeekStart)
    data := []byte{65, 66}
    n, err := w.Write(data)
    if err == nil { println(n) }
    println(dst.Last)
}
```

This prints `2` and `13`. In `alloc` or `std`, `io.NewOffsetWriter(&mut target, base)` keeps an exclusive borrow of an `io.WriterAt`. Use `:=` in the declaring scope and pass a live wrapper to helpers as `&mut io.OffsetWriter`. An uninitialized wrapper, a move or a by-value return fails with `E205`.

`Write(data)` borrows its bytes and advances by the accepted count even on a partial write with an error. `WriteAt(data, offset)` uses the original base and leaves the sequential position unchanged. `Seek(delta, whence)` returns the new relative position and an error. Use `io.SeekStart` (0) or `io.SeekCurrent` (1). This writer rejects `io.SeekEnd` (2), an unknown origin or a position before the base. A failed seek preserves the old position. Invalid offsets, unrepresentable write ranges and invalid counts from a target produce errors.

### Discarding output

```gown
package main

import (
    "io"
    "strings"
)

func main() {
    src := strings.NewReader("data")
    n, err := io.Copy(io.Discard, &mut src)
    if err == nil { println(n) }
}
```

This prints `4`. Pass `io.Discard` directly wherever a borrowed writer is required. The legacy spelling `ioutil.Discard` also works in `std`. The writer accepts bytes and strings, reports their byte count and retains no payload. Use it with `io.Copy`, `io.CopyN`, `io.WriteString`, formatting or a multi-writer.

Each package reference supplies an independent sink. Assigning to it or taking its address fails with `E202`. A local `dst := io.Discard` follows ordinary exclusive borrowing rules. For a generic reader, copying to Discard reuses one 8,192-byte block, counts bytes delivered with a final error and treats an exact EOF as success. An invalid count or 100 consecutive empty reads without an error stops the copy with an error.

### Splitting buffered input

```gown
package main

import "bufio"

func main() {
    data := []byte{65, 13, 10, 66}
    advance, line, err := bufio.ScanLines(data, false)
    if err == nil {
        println(advance)
        data[0] = 90
        println(line[0])
    }
}
```

This prints `3` and `65`. Each split function takes a shared byte slice and an end-of-input boolean. It returns an advance in bytes, an owned token and an error. Drop the advanced prefix and keep the remaining bytes for the next read. An empty line still advances past the newline. An empty input returns zero advance and an empty token.

| Function | Token and advance |
|---|---|
| `ScanBytes` | One byte, including NUL or an invalid UTF-8 byte |
| `ScanRunes` | One UTF-8 character. Wait for a possible incomplete character. Invalid input or a truncated final character advances one byte and yields U+FFFD |
| `ScanLines` | One line without LF and an optional preceding CR. A final line can lack LF. An unfinished line waits for more input |
| `ScanWords` | Skip leading Unicode whitespace. Return the next word and consume its first following separator. When waiting for more input, advance only past leading whitespace |

### Choosing a scanner split function

```gown
package main

import (
    "bufio"
    "strings"
)

func main() {
    r := strings.NewReader("red  blue")
    s := bufio.NewScanner(&mut r)
    s.Split(bufio.ScanWords)
    for s.Scan() {
        println(s.Text())
    }
    if s.Err() != nil { println(s.Err()) }
}
```

This prints `red` and `blue` on separate lines. The default is `ScanLines`. Call `Split` with any of the four [split functions](#splitting-buffered-input) before the first `Scan`. The last selection wins. The compiler rejects a change that can follow a scan on the same instance, including on a later loop iteration (`E205`). Arbitrary callbacks and integers are unavailable (`E102`).

Use `Bytes` for binary tokens. It borrows the current token. End the borrow before calling `Scan` again. Use `Text` to keep an independent string. Converting invalid UTF-8 or NUL to text traps, including a single byte of a multibyte character. Line mode reports invalid text through `Err`. Rune mode replaces each malformed byte with U+FFFD.

The default buffer limit is `bufio.MaxScanTokenSize` (65,536 bytes). Leave room for the delimiter. If a full buffer needs another read, `Scan` returns false and `Err` reports a token too long. Check the error before using partial input. An explicit retry can return the buffered prefix once while retaining the error.

### Setting the scanner buffer

```gown
package main

import (
    "bufio"
    "strings"
)

func main() {
    r := strings.NewReader("road map")
    s := bufio.NewScanner(&mut r)
    storage := make([]byte, 0, 8)
    s.Buffer(storage, 64)
    s.Split(bufio.ScanWords)
    for s.Scan() { println(s.Text()) }
    if s.Err() != nil { println(s.Err()) }
}
```

The two words print on separate lines. `Buffer` moves an owned byte slice into the scanner. Its full capacity is available for reading, even if the length is zero. A new buffer can replace it before scanning. Reusing the moved slice fails with `E204`. A live view prevents the move (`E201`). Calling `Buffer` after a possible `Scan` fails with `E205`.

Without a supplied buffer the first read requests up to 4,096 bytes. The scanner compacts unread data and grows by doubling up to the configured limit. A larger supplied capacity remains usable. The scanner can read ahead beyond the last returned token. Keep using that scanner to process buffered data. `Bytes` lends the selected interval without allocating a token. Use `Text` to save an owned copy.

### Buffering output

```gown
package main

import (
    "bufio"
    "bytes"
)

func main() {
    var out bytes.Buffer
    w := bufio.NewWriterSize(&mut out, 8)
    n, err := w.WriteString("hello")
    if err != nil { println(err); return }
    println(n)
    status := w.Flush()
    if status != nil { println(status); return }
    println(out.String())
}
```

This prints `5` and `hello`. `NewWriter` and `NewWriterSize` borrow an `io.Writer` exclusively. A nonpositive size selects 4,096 bytes. The local owns its buffer. Pass `&bufio.Writer` to inspect it and `&mut bufio.Writer` to change it. The destination becomes available after the last use. Constructing a second writer around the first creates a separate buffer. Flush the outer writer first.

| Call | Behavior |
|---|---|
| `Size()`, `Buffered()`, `Available()` | Capacity, queued bytes and remaining space |
| `Write(p)`, `WriteString(s)` | Borrow the payload. Return the accepted byte count and an error. A large byte write can bypass an empty buffer |
| `WriteByte(b)` | Check 0 through 255 and return an error value |
| `WriteRune(r)` | Encode a Unicode scalar or U+FFFD and return the byte count and error |
| `ReadFrom(&mut r)` | Drain the reader, keeping data returned with an error. EOF is normal. A read failure leaves the writer usable |
| `Flush()` | Write pending data and report errors. A partial write retains the unwritten suffix and records the first failure for later calls |

Always flush pending output. Scope cleanup frees the buffer without writing. To check errors directly, use the explicit call above. In the outer function block you can register `defer file.Close()` before `defer w.Flush()`. The flush then runs first on every return and its result is discarded. The target remains borrowed through the deferred call. Reversing that order fails with `E206`.

### Recognizing stream and file errors

```gown
package main

import (
    "bufio"
    "errors"
    "strings"
)

func main() {
    r := strings.NewReader("abcd")
    s := bufio.NewScanner(&mut r)
    s.Buffer(make([]byte, 0, 2), 2)
    if !s.Scan() && errors.Is(s.Err(), bufio.ErrTooLong) {
        println("increase the limit")
    }
}
```

Use `errors.Is` to test a cause, including a wrapped error. A fresh error with the same text has a separate identity. Package errors are read-only. Assigning to one fails with `E202`.

| Package | Error values |
|---|---|
| `io` | `ErrNoProgress` identifies repeated empty reads without an error. EOF remains a separate result |
| `bufio` | The scanner reports `ErrTooLong`, `ErrBadReadCount` or `io.ErrNoProgress`. The package also exports `ErrBufferFull`, `ErrNegativeCount`, `ErrInvalidUnreadByte`, `ErrInvalidUnreadRune`, `ErrNegativeAdvance`, `ErrAdvanceTooFar` and `ErrFinalToken` |
| `io/fs` and `os` | `ErrInvalid`, `ErrPermission`, `ErrExist`, `ErrNotExist` and `ErrClosed` denote the same five causes in both packages |

The split callback protocol is still unavailable. The split error values can be passed and compared. Using a moved or closed Gown file still fails during compilation.

### Buffering input

```gown
package main

import (
    "bufio"
    "strings"
)

func main() {
    src := strings.NewReader("abc")
    r := bufio.NewReader(&mut src)
    first, err := r.ReadByte()
    if err != nil { println(err); return }
    println(first)
    if r.UnreadByte() != nil { return }
    n, status := r.Discard(2)
    if status != nil { println(status); return }
    println(n)
    code, width, end := r.ReadRune()
    if end == nil { println(code); println(width) }
}
```

This prints `97`, `2`, `99` and `1`. A `bufio.Reader` holds one exclusive reader loan and owns its storage. `NewReader` requests 4,096 bytes. `NewReaderSize(&mut src, size)` uses at least 16 bytes. Keep the result in its original local. A new wrapper around an existing buffered reader owns a separate window.

| Call | Behavior |
|---|---|
| `Size()`, `Buffered()` | Capacity and unread count. Both accept a shared receiver |
| `Read(&mut dst)` | Read once at most. A large request can bypass empty storage. A buffered read keeps its terminal error until the data has been consumed |
| `ReadByte()`, `UnreadByte()` | Read a byte and an error, or undo one byte. An invalid undo yields `ErrInvalidUnreadByte` |
| `ReadRune()`, `UnreadRune()` | Read a code point, encoded width and error. A malformed sequence consumes one byte as U+FFFD. Undo requires a preceding rune read |
| `Discard(n)` | Return the discarded count and an error. Zero leaves the state unchanged. Negative counts return `ErrNegativeCount` |

To pass the reader to another function, use `&bufio.Reader` for inspection and `&mut bufio.Reader` for operations that advance it. The reader also implements `io.Reader`, `io.ByteReader`, `io.ByteScanner`, `io.RuneReader` and `io.RuneScanner`. A scanner using that reader keeps the underlying source borrowed.

### Borrowing buffered input

```gown
package main

import (
    "bufio"
    "bytes"
    "strings"
)

func main() {
    src := strings.NewReader("a,b\r\n")
    r := bufio.NewReader(&mut src)
    head, err := r.Peek(1)
    if err != nil { return }
    println(head[0])
    field, status := r.ReadSlice(44)
    if status != nil { return }
    kept := bytes.Clone(field)
    line, prefix, end := r.ReadLine()
    if end == nil && !prefix { println(len(line)) }
    println(kept[1])
}
```

This prints `97`, `1` and `44`. Each operation borrows the reader exclusively and returns a shared byte view as its first result. Read the view before the next operation that can change the buffer. Use `bytes.Clone` to keep an independent copy. A live view blocks advancing either the reader or its source. Discard a result with `_` when you only need the status.

| Call | Results and boundaries |
|---|---|
| `Peek(n)` | Bytes and error. Leave the input in place. A nonnegative count clears the undo state. A negative count yields `ErrNegativeCount`. A count above capacity yields the available prefix and `ErrBufferFull` |
| `ReadSlice(delim)` | Bytes through the delimiter and error. Supply an integer from 0 to 255. An incomplete segment can accompany `ErrBufferFull` or a final read error |
| `ReadLine()` | Bytes, a prefix flag and error. Strip LF or CRLF. Continue reading while the flag is true. A final nonempty fragment succeeds even without a newline. The next read can return `io.EOF` |

### Keeping and transferring buffered input

```gown
package main

import (
    "bufio"
    "bytes"
    "strings"
)

func main() {
    src := strings.NewReader("a,b\nrest")
    r := bufio.NewReader(&mut src)
    first, err := r.ReadBytes(44)
    if err != nil { return }
    second, status := r.ReadString(10)
    if status != nil { return }
    var dst bytes.Buffer
    n, end := r.WriteTo(&mut dst)
    if end != nil { return }
    println(first[0])
    println(len(second))
    println(n)
    println(dst.String())
}
```

This prints `97`, `2`, `4` and `rest`. Both delimiter operations take an integer from 0 to 255 and include the delimiter. The returned values own their storage and survive the next read. If a read ends early, inspect the partial result and its error together.

| Call | Results and boundaries |
|---|---|
| `ReadBytes(delim)` | A mutable byte slice and error. All byte values are preserved across refills |
| `ReadString(delim)` | A string and error. After joining fragments, malformed UTF-8 or NUL yields empty text and a conversion error. Use ReadBytes for binary data |
| `WriteTo(&mut dst)` | The number written and error. Send buffered bytes first. A failed write leaves the unsent buffered suffix available. A short write without an error yields `io.ErrShortWrite` |

The reader implements `io.WriterTo`. A direct `io.Copy(&mut dst, &mut r)` uses this method. When the source exposes a matching WriteTo at construction, the reader can forward the remaining transfer to it. A source passed as `&mut io.Reader` exposes only Read.

### Expanding text with a callback

Use `os.Expand(input, mapping)` to replace shell-style names without reading the environment. The mapping receives one borrowed name at a time and returns an owned string. This example prints `Hello, Gown!`.

```gown
package main

import "os"

func lookup(key &string) string {
    if key == "NAME" { return "Gown" }
    return ""
}

func expand(text &string, mapping func(&string) string) string {
    return os.Expand(text, mapping)
}

func main() {
    println(expand("Hello, ${NAME}!", lookup))
}
```

The scanner visits each complete name once, from left to right. `$A1` and `${A1}` both give the callback `A1`. `$12` gives it `1` and preserves the final `2`. `$$` gives it a single dollar sign. `${}` contributes nothing. An unmatched `${` disappears and scanning resumes after the opening brace. A final `$` stays in the output. Replacement text is copied directly without further expansion.

A local `func(&string) string` parameter works in alloc and std. The `os` package requires std. Use a named function, a noncapturing literal or a borrowed method value. A helper may call or forward the mapping synchronously. Use `strings.Clone(name)` to return an independent copy of the name. Moving the input out of the borrow, returning a view, sending the callback to a task or exposing it through C fails compilation.

### Environment and user directories

```gown
package main

import (
    "fmt"
    "os"
)

func main() {
    key := "GOWN_OPTION"
    value, ok := os.LookupEnv(key)
    if ok && value != os.Getenv(key) { return }
    println(os.ExpandEnv("cost $+tax"))
    fmt.Println(os.IsPathSeparator(os.PathSeparator))
}
```

This prints `cost $+tax` and `true` on each desktop host. Import `os` in the std profile. Keys and expansion inputs are shared. Keep the owned results after changing or dropping the original input.

| Call | Meaning |
|---|---|
| `LookupEnv(key)` | Return a string and a presence flag. A present empty value has a true flag. Empty keys, keys containing an equals sign, missing keys and values that cannot form Gown text yield empty text and false |
| `Getenv(key)` | Return just the value. Both absent and empty values yield empty text |
| `Expand(s, mapping)` | [Call a function](#expanding-text-with-a-callback) for each name and assemble an owned result |
| `ExpandEnv(s)` | Equivalent to `Expand(s, os.Getenv)`. Replace `$NAME` and `${NAME}` once. Unknown names contribute empty text. A single digit or shell special character is one name. Preserve a lone dollar |
| `TempDir()` | Return the Windows temporary path or the Unix TMPDIR value with a fallback of `/tmp` |
| `UserHomeDir()`, `UserCacheDir()`, `UserConfigDir()` | Return a directory name and an error. No directory is created or opened |
| `PathSeparator`, `PathListSeparator`, `IsPathSeparator(c)` | The two host separators and a predicate taking an integer byte. Windows accepts slash and backslash |

Windows uses USERPROFILE, LocalAppData and AppData. macOS uses HOME, with `/Library/Caches` and `/Library/Application Support` for the other two directories. Linux uses HOME, XDG_CACHE_HOME and XDG_CONFIG_HOME. An empty XDG value falls back to `.cache` or `.config` under HOME. A relative XDG value returns an error.

### Embedding package files

```gown
package main

import "embed"

//go:embed message.txt
var files embed.FS

//go:embed message.txt
var message string

func main() {
    data, err := files.ReadFile("message.txt")
    if err != nil { println(err); return }
    println(len(data))
    println(message)
}
```

Place a file named `message.txt` containing the five bytes `hello` beside the source. This prints `5` and `hello`. The executable includes those bytes at build time. Moving the executable or changing the input file after the build leaves its contents unchanged.

| Declaration after `//go:embed` | Meaning |
|---|---|
| `var message string` | One text file. Reject invalid UTF-8 and NUL at compile time |
| `var raw []byte` | One binary file. Read the bytes directly or use `bytes.Clone(raw)` for a mutable copy |
| `var files embed.FS` | One or more files. `files.ReadFile(name)` returns an independent byte slice and an error. Invalid or missing names return `fs.ErrNotExist`. A zero FS is empty |

Import `"embed"` in the declaring file. For text or bytes alone, `import _ "embed"` also works. The directive must precede a package-level declaration. Separate names with whitespace, quote a name containing spaces or repeat the directive. For example, `//go:embed "a note.txt" data/raw.bin` selects two files for an FS. Paths are relative to the declaring package and use forward slashes.

Embedded bindings are read-only shared values in the declaring package. A function can accept `&embed.FS`. Use alloc or std. Every pattern must select at least one regular file. A string or byte binding takes exactly one pattern matching one file. An FS combines the sorted matches and keeps each file once.

| Pattern | Files selected |
|---|---|
| `data` | Files under the directory, skipping names beginning with a dot or underscore at each level |
| `data/*` | All immediate matches including `data/.config`. A matched directory uses the usual recursive exclusions |
| `all:data` | Include dot and underscore names throughout the directory |
| `data/[a-z]?.txt` | Match a lowercase ASCII letter and one Unicode character before the suffix. Use `[^0-9]` to exclude digits |

A star matches zero or more characters within one path component. A question mark matches one character. Neither crosses a slash. Use forward slashes even on Windows. Backslash escapes, absolute paths, empty or dot components, parent traversal, reserved device names and repository metadata directories are invalid. Explicitly selecting symbolic links or crossing a nested `gown.mod` fails. Recursive walks skip both.

### Reading embedded directories

```gown
package main

import (
    "embed"
    "io/fs"
)

//go:embed message.txt
var files embed.FS

func main() {
    entries, err := files.ReadDir(".")
    if err != nil { println(err); return }
    for _, entry := range entries {
        println(fs.FormatDirEntry(entry))
    }
}
```

With the same five-byte file beside the source, this prints `- message.txt`. `ReadDir` returns an owned `[]fs.DirEntry` and an error. It lists only immediate children, sorted by base name. A directory appears once, even if many files share it. The root `"."` exists in a zero FS. Invalid and missing paths return `fs.ErrNotExist`. Reading a file as a directory or a directory as a file gives a separate error.

| Operation | Result |
|---|---|
| `entry.Name()`, `entry.IsDir()`, `entry.Type()` | Owned base name, directory test or type bits without permissions |
| `info, err := entry.Info()` | Independently owned `fs.FileInfo` snapshot |
| `info.Name()`, `info.Size()`, `info.Mode()`, `info.IsDir()` | Owned name, size in bytes, full mode or directory test. Embedded files have mode 0444. Directories have mode 0555 and size zero |
| `fs.FileInfoToDirEntry(info)` | Move the snapshot into an entry. Its previous binding cannot be read again |
| `fs.FormatDirEntry(entry)`, `entry.String()` | Type flags, a space, the base name and a trailing slash for a directory |

Gown represents these two types as records. A snapshot stores `Base string`, `Bytes int64` and `Bits uint32`. The entry keeps its snapshot private. Iterating over the result borrows each element for reading. End the borrow before growing or moving the slice. Modification times and platform-specific metadata remain open.

### Opening embedded files

```gown
package main

import (
    "embed"
    "io"
)

//go:embed message.txt
var files embed.FS

func main() {
    f, err := files.Open("message.txt")
    if err != nil { println(err); return }
    pos, problem := f.Seek(-1, io.SeekEnd)
    if problem != nil { println(problem); return }
    buf := make([]byte, 1)
    n, status := f.Read(&mut buf)
    if n == 1 && status == nil { println(pos); println(buf[0]) }
    f.Close()
}
```

For `message.txt` containing the five bytes `hello`, this prints `4` and `111`. Each successful `Open` returns an owned `embed.File` with its own cursor. Invalid or missing names return `fs.ErrNotExist`. Check the error before using the handle. An empty FS still opens the root directory.

| Operation | Contract |
|---|---|
| `f.Stat()` | Return an independent `fs.FileInfo` and an error |
| `f.Read(&mut buf)` | Advance by the number copied. Return `io.EOF` on a read starting at the end |
| `f.ReadAt(&mut buf, offset)` | Read at an absolute offset without advancing. A short read returns the count and `io.EOF` |
| `f.Seek(delta, origin)` | Use `io.SeekStart`, `io.SeekCurrent` or `io.SeekEnd`. The valid range includes the end. An invalid offset returns `fs.ErrInvalid` and leaves the cursor unchanged |
| `f.ReadDir(n)` | On a directory, return up to `n` entries. For positive `n` at the end, return `io.EOF`. For nonpositive `n`, return all remaining entries and no error |
| `f.Close()` | A successful open holds no host descriptor. As in Go embed, close succeeds repeatedly. Scope exit releases the owned snapshot |

Pass `&mut f` to a parameter of type `&mut fs.File` or `&mut fs.ReadDirFile`. Use a shared `&io.ReaderAt` for positional reads. Moving the handle transfers the cursor. An outstanding shared borrow prevents advancing it. The concrete Gown handle rejects byte operations on directories and directory reads on files.

The direct helpers `fs.ReadFile(files, name)` and `fs.ReadDir(files, name)` borrow a provider implementing `fs.ReadFileFS` or `fs.ReadDirFS`, respectively. Each requires its corresponding read method. Providers offering only `Open` currently need explicit handle operations.

### Querying file metadata

Call `fs.Stat(files, name)` to follow a symbolic link to its target. Call `fs.Lstat(files, name)` to inspect the link itself. Both return an owned `fs.FileInfo` and an error. Use `fs.ReadLink(files, name)` for the destination text stored in a link. The result has its own storage and may be relative. Check the error before using a result.

```gown
package main

import (
    "embed"
    "io/fs"
)

//go:embed message.txt
var files embed.FS

func main() {
    info, err := fs.Stat(files, "message.txt")
    if err != nil { println(err); return }
    println(info.Name())
    println(info.Size())
}
```

With `hello` in the file this prints `message.txt` and `5` on separate lines. The provider and path are shared borrows. A provider for `fs.Stat` implements `fs.StatFS` with `Stat(name &string) (fs.FileInfo, error)`. A provider for `fs.Lstat` and `fs.ReadLink` implements `fs.ReadLinkFS` with `Lstat(name &string) (fs.FileInfo, error)` and `ReadLink(name &string) (string, error)`.

The embedded provider exposes all three methods. Embedded inputs exclude symbolic links, so both metadata calls agree. Invalid paths and missing names yield `fs.ErrNotExist`. Reading a link from this provider yields an empty string and `fs.ErrInvalid`. A provider with only `Open` still needs an explicit handle, `Stat()` and `Close()`.

### Walking a directory tree

Call `fs.WalkDir(files, root, visit)` with an `embed.FS` or another `fs.WalkDirFS` that supplies both `Stat` and `ReadDir`. The walk visits the root first and then each subtree in lexical order. Use slash paths on all hosts.

```gown
package main

import (
    "embed"
    "io/fs"
)

//go:embed message.txt
var files embed.FS

func visit(name &string, entry &fs.DirEntry, err error) error {
    if err != nil { return err }
    if !entry.IsDir() { println(name) }
    return nil
}

func main() {
    if fs.WalkDir(files, ".", visit) != nil { println("walk failed") }
}
```

This prints `message.txt`. A helper can forward the visitor as `fn fs.WalkDirFunc`. It borrows both inputs until the callback returns. Use `entry.Name()` or `entry.Info()` for an independent snapshot. A noncapturing function literal or a bound Gown method also works. The compiler rejects moving the entry out of its borrow, retaining the callback, passing it across a C boundary or launching it in a task.

Check the error first. A failed root lookup supplies a zero `fs.DirEntry`. A failed directory read calls the visitor again with the same entry and the read error. Return `nil` to process any partial results. Return `fs.SkipDir` on a directory to skip its children or on a file to skip the rest of its siblings. Return `fs.SkipAll` to finish successfully. Any other error ends the walk and reaches the caller. The provider must supply sorted single-component children. Invalid child names are ignored.

### Matching directory entries

Use `fs.Glob(files, pattern)` to search an `embed.FS` or another `fs.ReadDirFS`. The function borrows both inputs and returns an owned `[]string` and an error. A provider supplies entries in name order. A successful call preserves that order within each directory, including when a pattern spans multiple levels.

```gown
package main

import (
    "embed"
    "io/fs"
)

//go:embed message.txt
var files embed.FS

func main() {
    paths, err := fs.Glob(files, "*.txt")
    if err != nil { println(err); return }
    for _, name := range paths { println(name) }
}
```

This prints `message.txt`. Use slash paths on every host. Each star matches within one component. No match returns an empty slice. A directory read failure skips that directory and any partial entries. For a literal name this implementation looks in the parent directory, so it needs permission to list that directory. A malformed pattern or more than 10,000 separators after the first wildcard or escape returns `path.ErrBadPattern`. The current implementation uses `ReadDir` directly. Providers with only `Open` and custom `GlobFS` dispatch remain outside this subset.

### Files, readers and deferred cleanup

Use `f, err := os.Open(path)` to open a binary file for reading. A failed open returns an inactive `os.File` and an error. The caller owns a successful file. Passing it by value transfers ownership. `f.Close()` consumes the file and returns an error on failure. A remaining active file closes automatically at scope exit.

`f, err := os.Create(name)` creates or truncates a binary file for reading and writing. `n, err := f.Write(data)` borrows the handle exclusively and the bytes for reading. Check both results. A short write returns the accepted count and an error. Explicitly close the owner to observe any failure flushing buffered output. Automatic and deferred close discard the status.

`os.WriteFile(name, data, perm)` creates or truncates a file and returns the first open, write or close error. It borrows both inputs. A failure can leave partial output. Supply the nine permission bits as a decimal integer from 0 to 511, for example `384` for owner read and write. The host applies its creation mask. Windows uses the owner write bit for the read-only attribute. Existing permissions survive truncation.

`data, err := io.ReadAll(&mut src)` returns a new byte slice containing every valid read, including bytes returned together with an error. EOF becomes `nil`. Other errors preserve the partial result. A reader cannot claim more bytes than it was given. A negative read count or 100 consecutive empty reads without an error also stop the operation. End any active view of the reader before passing it exclusively.

`n, err := io.ReadAtLeast(&mut src, &mut buf, minimum)` reads until it has at least the requested number of bytes. It may use the full length of the slice. An insufficient destination gives `io.ErrShortBuffer` before any read. `io.ReadFull(&mut src, &mut buf)` requests exactly the slice length. Empty requests succeed immediately. An early end gives `io.EOF` before the first byte or `io.ErrUnexpectedEOF` after a partial read. A final read that meets the minimum clears any accompanying error.

`n, err := io.WriteString(&mut dst, text)` borrows the text. A byte buffer, an HTTP response writer or a concrete record implementing both io.Writer and io.StringWriter accepts it directly. Other writers, including a borrow already narrowed to io.Writer, receive one byte slice. `io.CopyN(&mut dst, &mut src, count)` copies up to the requested count and leaves the unread suffix in the source. A nonpositive count leaves both streams untouched. Reaching the requested count clears the final error. A shorter copy reports the original cause or `io.EOF` on early input exhaustion. The [stream examples](../tests/pass/go-io.gown) show how to handle partial results.

`r := io.MultiReader(&mut a, &mut b, &mut c)` reads the inputs in order. An empty list returns EOF. An input that reports `io.EOF` is never read again. If it supplies bytes at the same time, the call returns those bytes with `nil` when another input remains and with `io.EOF` on the last input. An empty EOF advances immediately. Other errors, including wrapped EOF, keep the current input available for retry. `w := io.MultiWriter(&mut x, &mut y)` writes to each output in order. It stops at the first error or short write. An empty list accepts the full byte count. Both constructors take any number of individual exclusive arguments. [Nested streams](../tests/pass/go-multi.gown) retain every endpoint through the last use.

`s := io.NewSectionReader(src, base, length)` shares an `io.ReaderAt` and tracks a position relative to the section. `s.Size()` returns its length. `s.Read(&mut buf)` advances by the returned byte count. `s.ReadAt(&mut buf, offset)` leaves the position unchanged. Both clip reads at the end. A positional read before zero or at or beyond the end returns `io.EOF`. `s.Seek(delta, whence)` accepts origins 0, 1 and 2 for start, current position and end. It returns the relative position and an error. The position can reach either boundary. Invalid seeks leave it unchanged. [Sections can be nested](../tests/pass/go-section.gown).

`limited := io.LimitReader(&mut src, count)` returns a reader that stops after `count` bytes. A nonpositive count gives immediate `io.EOF`. `tee := io.TeeReader(&mut src, &mut dst)` writes each nonempty read to the writer before returning it. A writer error takes priority over the read error. A short write with no error yields `io.ErrShortWrite`. Both adapters implement `Read(&mut buf)` and may supply `&mut io.Reader`. Bind each to a local with `:=`. The [nested example](../tests/pass/go-io-readers.gown) reads exactly three bytes into two destinations. Its input and both outputs are available again after the copy. Using either borrowed endpoint too early gives `E201`.

`n, err := io.Copy(&mut dst, &mut src)` borrows an `io.Writer` and an `io.Reader` exclusively. With concrete `bytes.Buffer` arguments it tries the destination's `ReadFrom` first and the source's `WriteTo` second. The general loop uses 32 KiB of scratch space. It returns the count of accepted bytes. Both endpoints remain owned by the caller. The [copy example](../examples/copy-file.gown) reports output close errors. Run it in a disposable directory with `input file.bin` and an `output` subdirectory. It replaces `output/copy file.bin` and `output/second file.bin`.

Import `"path"` for lexical slash-separated paths on all three hosts. `path.Clean(name)` removes redundant separators and dot elements. It preserves leading unresolved `..` in relative paths. Only the root `/` keeps a trailing slash. `path.Join(elements ...string)` joins any number of elements, skips leading empty elements and cleans the result. With no nonempty element the result is empty. The variadic call takes ownership of its arguments, including in the former two-input form. Use `path.Join(dir, strings.Clone(file))` to keep `file` or `path.Join(parts...)` to move an existing slice. `path.Dir` and `path.Base` return owned strings, and `dir, file := path.Split(name)` copies both components including the last slash in `dir`. `path.Ext(name)` borrows the suffix starting at the last dot in the final component. `path.IsAbs(name)` tests for a leading slash. These functions treat backslashes and drive prefixes as ordinary characters and never resolve symbolic links.

Use `ok, err := path.Match("src/*.gown", name)` to match the entire name. Both inputs are borrowed. A star matches zero or more characters and `?` matches one. Neither crosses `/`. Write `[a-z]` for a range, `[^a-z]` to exclude it and `"\\*"` for a literal star. An ordinary mismatch returns `false, nil`. Test `errors.Is(err, path.ErrBadPattern)` for malformed syntax anywhere in the pattern. Even `path.Match("a*[", "b")` reports the unfinished class.

Import `"path/filepath"` for [host path operations](../tests/pass/go-filepath.gown) in `alloc` or `std`. These calls work on text alone. The `Separator` and `ListSeparator` constants are integer byte values. Windows uses backslash and semicolon. Linux and macOS use slash and colon.

- `filepath.HasPrefix(name, prefix)` checks a text prefix. Windows retries with both strings lowercased. All hosts preserve the original separators. A matching prefix alone does not establish that a path lies inside a directory.
- `ok, err := filepath.Match(pattern, name)` borrows both inputs. Check `errors.Is(err, filepath.ErrBadPattern)` for syntax errors. After a mismatch, the host matcher finishes checking the current portion between stars. It can skip a later portion, so `filepath.Match("a*[", "b")` returns `false, nil`. Wildcards stop at the host separator. On Windows a backslash is a literal separator and escaping is disabled. The matcher does not normalize slash direction.
- `filepath.Clean(name)` removes redundant separators and dot elements. Only a root such as `/` or a Windows drive root keeps its trailing separator. Windows recognizes both slash forms and protects the server and share of a UNC volume. A bare drive such as `C:` cleans to `C:.`.
- `filepath.VolumeName(name)` returns the drive or share on Windows and empty text on other hosts. `filepath.IsAbs(name)` requires a rooted path with a volume on Windows. `filepath.ToSlash(name)` and `filepath.FromSlash(name)` change individual separators without cleaning.
- `filepath.Join(elements ...string)` takes ownership of its arguments like `path.Join` and cleans the joined name with host separators. Expanding `parts...` transfers the slice. `filepath.Base(name)` and `filepath.Dir(name)` return independent strings. `dir, file := filepath.Split(name)` keeps the last separator in `dir` and returns two owners. `filepath.Ext(name)` borrows the final extension. Keep `name` available through its last use.
- `filepath.SplitList(s)` returns an owned `[]string`. Empty input yields an empty list. Separators at the start, end or next to another separator preserve empty entries.
- `s, err := filepath.Rel(base, target)` computes a relative path from cleaned elements. Equal paths yield `"."`. Different volumes, incompatible roots or an unresolved parent in the remaining base return an empty string and an error.

```gown
package main

import "path/filepath"

func main() {
    name := filepath.Join("docs", "readme.txt")
    ext := filepath.Ext(name)
    println(ext)
    next, err := filepath.Rel("docs", name)
    if err == nil { println(next) }
}
```

The output is `.txt` followed by `readme.txt` on all three hosts.

A struct can own one or more files in the `std` profile. Move an open handle into the struct with `job := Input{File: file}`. Borrow its field directly with `bufio.NewScanner(&mut job.File)`. A live scanner prevents replacement of that file and transfer of the whole struct. Other fields remain available. Replacing an active file closes it. Cleanup closes the remaining files in reverse declaration order. An omitted handle starts inactive. A struct containing a file cannot cross the C interface or serve as a JSON destination. File fields cannot have JSON tags.

```gown
package main

import (
	"bufio"
	"os"
)

type Input struct {
	File os.File
	Label string
	Count int
}

func openInput(path &string) (Input, error) {
	file, err := os.Open(path)
	if err != nil { return Input{}, err }
	return Input{File: file, Label: "input"}, nil
}

func main() {
	input, err := openInput("tests/data/lines.txt")
	if err != nil { println(err); return }

	job := input
	lines := bufio.NewScanner(&mut job.File)
	for lines.Scan() {
		job.Count++
		if job.Count == 1 { println(lines.Text()) }
	}
	println(job.Label)
	println(job.Count)
}
```

The [file record example](../examples/file-record.gown) prints `first`, `input` and `2` when run from the project root.

Use `defer` to register an ordinary named call, a method, `cancel()`, `close(ch)` or `println(x)`. The compiler checks the signature at registration. It evaluates arguments once, moves owned arguments immediately and retains copied handles. A borrowed argument stays live until the deferred call. The function prepares its return values, runs the calls in reverse order and discards their results, including owned values. This also applies to early returns. A trap does not unwind.

```gown
package main

func show(n int) {
    defer println(n)
    n++
    defer println(n)
    if n == 2 { return }
}

func main() { show(1) }
```

This prints `2` then `1`. The [deferred call example](../examples/defer.gown) also closes a channel and cancels a context. A deferred `close(ch)` captures the current handle. A second provable close fails with `E208`. The [loop example](../tests/pass/defer-loop.gown) registers a separate call for each executed iteration. Calls wait until the function returns, including across `break` or `continue`. Unexecuted branches register nothing.

In a nested block, use independent values or shared handles. Each registration needs a packet in `alloc` or `std`. An argument that would retain a local borrow fails with `E206`. Register a borrowed call or reserve resource cleanup in the outer function block. Use a local binding for a temporary borrowed input.

Use `defer f.Close()` in the outer function block to reserve an owned file. Temporary borrows remain legal. Moving, replacing, explicitly closing or reserving it again fails with `E206`. On a normal return the function prepares its results, releases dependent scanners, runs the registered calls in reverse order and releases remaining owners. Deferred and automatic closes discard errors. Call `Close` explicitly when its result matters.

The [stream interfaces](../tests/pass/go-section.gown) use borrowed receivers. Use `&io.ReaderAt` for positional input. The other interfaces require `&mut`. All byte counts, offsets, byte values, runes and widths use `int`. A method that consumes its owner cannot satisfy a borrowed `Close`.

| Interface group in `io` | Method set |
|---|---|
| `Reader`, `Writer`, `Closer`, `Seeker` | `Read`, `Write`, `Close` or `Seek` respectively |
| `ReadWriter`, `ReadCloser`, `WriteCloser`, `ReadWriteCloser` | The indicated combination of `Read`, `Write` and `Close` |
| `ReadSeeker`, `WriteSeeker`, `ReadWriteSeeker` | `Seek` with `Read`, `Write` or both |
| `ReadSeekCloser` | `Read`, `Seek` and `Close` |
| `ByteWriter`, `StringWriter` | `WriteByte` or `WriteString` |
| `ReaderAt`, `WriterAt` | `ReadAt` or `WriteAt` with a final offset argument |
| `ReaderFrom`, `WriterTo` | `ReadFrom` with a reader or `WriteTo` with a writer |
| `ByteReader`, `ByteScanner`, `RuneReader`, `RuneScanner` | `ReadByte` or `ReadRune`. A scanner adds the matching `UnreadByte` or `UnreadRune` |

An `&mut io.Reader` parameter accepts a file, a `bufio.Reader`, a `bytes.Buffer`, a `bytes.Reader`, a `strings.Reader` or a struct with `func (r &mut T) Read(p &mut []byte) (int, error)`. Pass `&mut src` or an existing exclusive reference. `n, err := r.Read(&mut p)` can report data and an error together. Process the first `n` bytes even when `err == io.EOF`.

An `&mut io.Writer` parameter accepts an `os.File`, a `bufio.Writer`, a `bytes.Buffer`, a `hex.Dumper` result or a struct implementing `func (w &mut T) Write(p &[]byte) (int, error)`. The writer can update its own state and only read the payload. `n, err := io.CopyBuffer(&mut dst, &mut src, &mut scratch)` borrows the endpoints and a nonempty byte buffer. It writes the returned prefix before reporting a read error, treats EOF as success and reports a short write. See [two implementations](../examples/streams.gown) using the same consumer and the [stream package](../examples/local/demo/stream.gown). Run the example with `--package-root examples/local`.

Bind a line scanner with `s := bufio.NewScanner(&mut f)`. It borrows the reader exclusively through its last use. `s.Scan()` advances one line, removing LF and an optional final CR. Read the last unterminated line before checking `s.Err()`. EOF is a normal stop. A line with invalid UTF-8 or NUL stops scanning with an error. A scanner stays in its original local.

- `s.Bytes()` lends a shared byte view until its last use. Scanning again while the view is still needed fails with `E201`.
- `s.Text()` returns an owned string that survives the next scan and the file close.
- `s.Err()` returns a read or validation error, or `nil` at EOF.

This [example](../examples/first-line.gown) prints `first` from [lines.txt](../tests/data/lines.txt). The returned string is independent of the file and scanner. See the [scanner tests](../tests/pass/scanner.gown) for a user-defined reader.

```gown
package main

import (
	"bufio"
	"os"
)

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

func main() {
	line, err := FirstLine("tests/data/lines.txt")
	if err != nil {
		println(err)
		return
	}
	println(line)
}
```

### Automatic struct cleanup

Place `@drop(Release)` before a struct declaration to designate a method for automatic cleanup. Choose any valid method name. The method takes a shared receiver of that struct type and no arguments. It can return either nothing or a single `error`. The following [example](../examples/cleanup.gown) prints `7` once when `consume` returns.

```gown
package main

@drop(Release)
type Ticket struct { ID int }

func (t &Ticket) Release() {
	println(t.ID)
}

func consume(t Ticket) {}

func main() {
	first := Ticket{ID: 7}
	next := first
	consume(next)
}
```

- Each initialized value has one cleanup obligation, including `var t Ticket` and `Ticket{}`. Check for an inactive ID inside the method if zero means acquisition failed.
- Passing the struct by value or returning it transfers that obligation. A borrow leaves it with the owner. Replacing the whole value runs cleanup on the old owner after evaluating the replacement. Updating a single field leaves the owner active.
- A discarded result runs cleanup immediately. On normal scope exit, including early returns and loop exits, remaining owners run cleanup in reverse declaration order. The method can read the fields before the compiler closes files and releases strings.
- A method with no result runs automatically. Calling it directly fails with `E206`. An ordinary method named `Close` keeps its declared behavior unless `@drop` designates it.
- When the designated method returns `error`, use `err := output.Close()` on the owner to inspect its status. This consumes `output` even if the result is an error. The method can read every field, then the compiler closes file fields and releases strings. Neither a borrowed receiver nor an owner with a live field loan can be consumed.
- Automatic cleanup discards the status. Use a direct call when it matters. A trap ends execution without unwinding.

Use `defer job.Finish()` in the outer function block when `@drop(Finish)` selects a method returning `error`. The [deferred cleanup example](../examples/deferred-cleanup.gown) registers two jobs and changes their fields before return. Registration reserves the owner. The method sees its final fields, and its error is discarded. File closes and struct cleanups run in reverse registration order.

You can read the record and update or borrow individual fields. Moving, replacing, explicitly closing or reserving the same owner again fails with `E206`. An exclusive borrow of the entire record could replace it. End that borrow before registration and use individual field borrows afterward.

The [fallible cleanup example](../examples/fallible-cleanup.gown) reports `close failed` for its second output. Cleanup for the last output runs at scope exit. Reading a field after calling `Close` fails with [`E204`](../tests/fail/close-moved.gown). Reinitialize the owner before using it again.

An integer-only struct with `@drop` can run in `core`. A struct with automatic cleanup cannot use `@repr(C)` or serve as a JSON destination.

### Offline HTTP handlers

`http.DetectContentType(data)` reads at most 512 bytes from a borrowed `[]byte` in `std`. It returns an owned MIME string. Signatures take priority over the text check. Empty input yields `text/plain; charset=utf-8`. Unrecognized binary data yields `application/octet-stream`.

Use `http.StatusText(http.StatusFound)` to obtain the owned string `"Found"`. The `std` profile exposes the 41 status constants from Go 1.0.1. Unknown codes, including 308 and 429 in this release, return `""`. An import alias applies to both the constants and the function.

Use `http.NewServeMux()` or `var mux http.ServeMux` for an empty router in the `std` profile. `mux.HandleFunc(pattern, handler)` stores a literal pattern and a checked function pointer. Use a named function or a function literal with the exact parameters `w &mut http.ResponseWriter, r &mut http.Request` and no result. Function literals have their own scope. A handler literal cannot capture its caller's variables. It may directly launch a worker literal, subject to the same lifetime checks as a named handler.

Register a static directory on a mux with `mux.Handle("/files/", http.StripPrefix("/files/", http.FileServer(http.Dir("site"))))`. A GET for `/files/sub/a.css` reads `site/sub/a.css`. Without `StripPrefix`, the route stays in the name. Use string literals for the route, optional prefix and root. The file route begins and ends with `/`. This form stores static names in the router and needs no captured handler variables.

Use a trusted local directory of regular files. The adapter accepts slash-separated ASCII names with letters, digits, hyphens, underscores, dots and tildes. Missing files, device names, invalid segments, traversal and prefix mismatches produce 404. It follows existing filesystem links. Avoid symlinks in the served tree. Only NUL-free UTF-8 files up to 65536 bytes can be sent. Other contents give 500. Built-in extensions take precedence over content detection. Directory listings, byte ranges, general handler values and the default global mux remain open.

`httptest.Serve(mux, method, path)` runs a handler in memory. It returns a status integer, an owned Content-Type string and an owned body string. The first matching route wins. A miss returns 404 and two empty strings. Supply a path without a query. The method is uppercase. A route may have one `{name}` segment that matches one nonempty segment. `r.PathValue("name")` returns an owned copy, or an empty string for a missing key.

`http.Redirect(w, r, target, http.StatusFound)` borrows the writer exclusively and reads the request and target. Relative targets use the request directory. Path cleanup preserves a trailing slash and leaves the query untouched. The first committed status wins. A GET appends a short HTML link with numeric quote escapes `&#34;` and `&#39;`. Other methods receive no link. The in-memory recorder returns the same three results and releases the unused Location. A network reply carries the unescaped Location. The client returns the response without following it.

`w.Header()` gives exclusive access to the response header. Use the chained form `w.Header().Set("Content-Type", value)` or bind the header to a local. Direct `Set` calls support only this field. `w.WriteHeader(code)` accepts statuses 100 through 599. The first write commits the header and status, defaulting to 200. `io.WriteString(w, text)` appends UTF-8 bytes and returns the byte count and a nil error. The writer and request are borrowed only for the call.

This [runnable example](../examples/http.gown) prints `200`, `text/plain` and `42`. It opens no sockets.

```gown
package main

import (
	"io"
	"net/http"
	"net/http/httptest"
)

func Register(mux &mut http.ServeMux) {
	mux.HandleFunc("GET /users/{id}", func(w &mut http.ResponseWriter, r &mut http.Request) {
		w.Header().Set("Content-Type", "text/plain")
		io.WriteString(w, r.PathValue("id"))
	})
}

func main() {
	mux := http.NewServeMux()
	Register(&mut mux)
	status, content, body := httptest.Serve(mux, "GET", "/users/42")
	println(status)
	println(content)
	println(body)
}
```

### HTTP services

Register handlers before passing the mux to `http.NewServer(mux)`. This call consumes the router. Share the returned `http.Server` handle with the task that serves connections. Only one call to `s.Serve(l)` can start the server. It consumes the listener, accepts up to 16 concurrent connections and returns nil after a clean shutdown. `s.Active()` counts the connections still in service.

`s.Shutdown(ctx)` stops acceptance and waits for accepted connections to finish. If the context expires first, the call returns its error. The server keeps draining. Another shutdown call can wait for completion. Each socket has a five-second deadline. Handler code must return on its own. A deadline bounds I/O and cannot interrupt arbitrary computation.

`code, kind, body, err := http.Get(addr, path)` uses a five-second timeout. `http.GetContext(ctx, addr, path)` also observes caller cancellation. Supply an IPv4 address and port, or `localhost` and a port, separately from the path. Check `err` first. A successful exchange returns the numeric status, owned Content-Type and owned UTF-8 body, including for a 404. If the connection ends before the declared body length, both calls return `0`, two empty strings and `io.ErrUnexpectedEOF`. See the [complete comparison with the recorder](../examples/service.gown).

| Item | Supported wire format |
|---|---|
| Request | One HTTP/1.1 GET, a single Host field, CRLF lines and no body. Each connection closes after the reply. |
| Path | Up to 2048 bytes starting with a slash. ASCII letters, digits, slash, hyphen, underscore, dot and tilde. |
| Headers | Up to 4096 bytes including the terminating blank line. Names use letters, digits and hyphens. Values use printable ASCII. No duplicate Host, Content-Length or Content-Type. |
| Response | Status 200 through 599 excluding 204 and 304. A single decimal Content-Length is required. At most 256 bytes of Content-Type, 2048 bytes of printable ASCII Location and 65536 bytes of UTF-8 body without NUL. |
| Errors | Invalid request returns 400. A full header buffer without a terminator returns 431. Unsupported status, invalid Content-Type or Location, or excessive response data returns 500. |

The network writer returns an error if a write would exceed the bound. The first version omits TLS, request query parsing, automatic redirect following, chunked transfer, streaming bodies, protocol upgrades and persistent connections. Use it for controlled loopback services.

### Executing SQL commands

The in-memory [command example](../tests/pass/sql-exec.gown) uses `db := sql.OpenTest(lookup, execute)` in the `std` profile. The second callback has type `func(query &string, args &[]int) (int64, int64, error)`. Return the last insert ID, the number of rows affected and the driver error. Both callback arguments are shared for the duration of the call.

Use `result, err := db.Exec(query, 42, uint32(7))` for a command. Pass any number of integers or move an existing `[]int` with `db.Exec(query, args...)`. A `uint64` above 9,223,372,036,854,775,807 returns an error naming its one-based position. The driver never sees a failed conversion. A non-integer argument fails compilation.

`result.LastInsertId()` and `result.RowsAffected()` each return `(int64, error)`. After an unsuccessful command both return zero and the original error. The original one-argument `OpenTest` continues to handle queries. A command without a command callback returns a missing-driver error. Connections and prepared statements remain open.

### Single-row SQL queries

Use `context.Background()` for an inert `context.Context` and `sql.OpenTest(driver)` for an in-memory `sql.DB` in the `std` profile. The driver must be a named function or noncapturing literal with signature `func(ctx &context.Context, query &string, id int64) (string, error)`. It receives the original query and the numeric parameter separately. The test driver defines the `?` placeholder.

The call `db.QueryRowContext(ctx, query, id)` borrows its inputs and returns a row that owns the result. Use `row.Scan(&mut name)` or chain `.Scan(&mut name)` immediately. Scanning consumes the row. On success it releases the previous string and moves the result into `name`. On failure it leaves `name` unchanged and returns the driver error, including `sql.ErrNoRows`. Reusing a consumed row gives `E204`.

This [example](../examples/sql.gown) prints `Jo` for ID 7 and `sql: no rows` for ID 8. It needs no external database.

```gown
package main

import (
	"context"
	"database/sql"
)

func UserName(ctx &context.Context, db &sql.DB, id int64) (string, error) {
	var name string
	err := db.QueryRowContext(ctx, "SELECT name FROM users WHERE id = ?", id).Scan(&mut name)
	if err != nil {
		return "", err
	}
	return name, nil
}

func lookup(ctx &context.Context, query &string, id int64) (string, error) {
	if query == "SELECT name FROM users WHERE id = ?" {
		if id == 7 { return "Jo", nil }
	}
	return "", sql.ErrNoRows
}

func main() {
	ctx := context.Background()
	db := sql.OpenTest(lookup)
	name, err := UserName(ctx, db, 7)
	if err == nil { println(name) }
	missing, failure := UserName(ctx, db, 8)
	if failure == sql.ErrNoRows { println(failure) }
}
```

### Declarations and updates

A short declaration introduces a fresh name for each result or two for a comma-ok lookup. Its initializer determines the type. There is no separate mutability marker on an integer binding. In `&mut`, the word `mut` describes the borrow.

```gown
package main

func main() {
	x := 4
	y := x
	x *= 3
	x++
	y--
	p := &mut x
	*p += y
	*p--
	println(x)
}
```

The program prints **15**. The copy in `y` changes independently. The two writes through `p` update `x`.

- `name := expr` infers a type. `var name T = expr` checks the declared type. `var name T` initializes an integer to zero, a Boolean to `false` and every struct field or integer array element to zero. Fixed arrays of owners start with vacant slots.
- `r := &x` and `p := &mut x` bind a new reference to owned storage, including a field or array element.
- `x = expr` and `*p = expr` store a value of the destination type. Integers, Booleans, fixed integer arrays and integer-only structs without `@drop` copy by value. Owned strings, buffers and maps move. A reference cannot be reassigned or copied into another local.
- `x++`, `x--`, `*p++` and `*p--` are statements. They read, add or subtract one, then store. They produce no expression value.
- Parentheses preserve the inner expression kind. For example, `(x) = 2` still targets `x`. A declaration cannot target `*p`.

### Structs and methods

A named struct has its own type even when another struct has identical fields. Use `X, Y int` for grouped fields or declare each field separately. A keyed literal like `Pair{Y: 40}` sets each named field once. Missing fields start at zero. Use a trailing comma when the closing brace is on the next line. Declare the value before using it in an `if` or `for` header, where keyed literals are unavailable.

```gown
package main

type Pair struct {
	X, Y int
}

func exchange(a, b &mut int) {
	t := *a
	*a = *b
	*b = t
}

func (p &mut Pair) Swap() {
	exchange(&mut p.X, &mut p.Y)
}

func (p &Pair) Sum() int {
	return p.X + p.Y
}

func main() {
	p := Pair{X: 2, Y: 40}
	p.Swap()
	println(p.X)
	println(p.Sum())
}
```

The output is **40** and **42**. The call `p.Swap()` borrows the entire pair exclusively. Inside the method, `p.X` and `p.Y` name disjoint locations. Passing `&mut p.X` twice gives `E201`. The receiver in `p.Sum()` borrows for reading. A receiver declared as `(p Pair)` receives an independent copy. Select a field or call a method directly on a named variable or reference.

### Arrays and control flow

An array `[N]int` or `[N]uint32` has a decimal length from 0 to 65536. Its length is part of its type. A literal fills elements in order and zeroes the remainder. `len(a)` accepts an array name or a reference to an array. Indexing starts at zero. An out-of-range literal index gives `E104`. A computed index must pass a runtime bounds check before any access, including a borrow. Failure traps.

```gown
package main

func total(a &[5]int) int {
	var sum int
	for i := 0; i < len(a); i++ {
		if a[i] < 0 {
			continue
		}
		if a[i] == 0 {
			break
		}
		sum = sum + a[i]
	}
	return sum
}

func main() {
	a := [5]int{40, -3, 2, 0, 5}
	println(total(a))
}
```

This prints **42**. The loop skips negative entries and stops at the first zero. A `bool` is `true` or `false`. Conditions require a Boolean expression. Write `if flag { ... } else if !done { ... } else { ... }` with each `else` on the line of the preceding closing brace.

Use `for { ... }` to repeat indefinitely or `for flag { ... }` to test a condition before every iteration. In `for init; test; post { ... }` each clause can be empty. The initial statement runs once. The post statement cannot declare a name. `continue` goes to the post statement, then the next test. `break` exits the nearest loop, switch or select. A name declared by the initial statement is visible through the loop only.

### Switch statements

A [switch](../examples/switch.gown) evaluates its optional short declaration, then its tag exactly once. The tag can be an integer or a `bool`. Omitting it means `true`, so each case expression must then be Boolean. A header declaration follows the same scoping rules as an `if` initializer and is visible throughout the switch.

```gown
package main

func classify(n int) int {
    switch v := n + 1; v {
    case 1, 2:
        return 10
    default:
        return 20
    case 4:
        return 30
    }
}

func main() {
    switch answer := classify(3); {
    case answer > 20:
        println(answer)
    case answer == 10:
        println(1)
    }
}
```

This prints `30`. Case expressions must match the tag type. Tests run from left to right in source order and stop at the first equal value. A single optional `default` can appear anywhere and runs only if every test fails. Repeating a constant value gives `E102`. A second `default` gives `E002`.

Each clause has its own scope. Even an empty matching clause exits the switch. Use commas for alternatives that share a body. Explicit `fallthrough` is unsupported. End the last statement before the next clause with a newline or a semicolon.

`break` exits the nearest loop, switch or select. `continue` goes to the next iteration of the nearest enclosing loop. Both release the owners of every scope they leave. To finish a function with a switch that returns a value on every path, include a default and return in every clause. A `break` that reaches the switch exit requires a return after the switch.

### Scalar channels

In the `std` profile, `make(chan int, 1)` creates a shared channel with one queue slot. The scalar element types include all integer widths and `bool`. Pass handles by value. A bidirectional handle can narrow to `chan<- T` for sending or `<-chan T` for receiving. Giving another function a handle leaves the original usable.

```gown
package main

func produce(out chan<- int) {
	out <- 42
	close(out)
}

func main() {
	ch := make(chan int, 1)
	produce(ch)
	for value := range ch {
		println(value)
	}
}
```

The example prints `42`. The queue preserves send order. `<-ch` receives one value. In `v, ok := <-ch`, `ok` distinguishes a sent zero from a closed and drained channel. After draining, reads return the element zero and false. A range over a named channel receives values until drained. `len(ch)` and `cap(ch)` report queued values and capacity. Only a send-capable handle can close a channel.

A full queue or an empty open channel blocks until another operation makes progress. Capacity zero needs a simultaneous receiver. A nil channel blocks forever on send or receive. Do not use blocking paths in a single task. A known send after close, repeated close or close of nil fails with `E208`. Dynamic violations trap. Keep whitespace in `x < -1` because `<-` is a single token.

### Owned messages

Channels can also carry `string`, `[]byte`, `[]int` and flat [records with integer, string and buffer fields](../tests/pass/owner-queue.gown). Sending transfers ownership of the backing storage. The same rule applies when passing an owner to a worker. A live borrow prevents the move (`E201`). After the move, the next use of the old owner fails with `E204` unless the variable has been reinitialized. Borrowed fields fail with `E205`. Channels, file handles and references cannot be messages.

```gown
package main

func increment(in <-chan []byte, out chan<- []byte) {
    data := <-in
    data[0] = data[0] + 1
    out <- data
    close(out)
}

func main() {
    jobs := make(chan []byte)
    results := make(chan []byte)
    go increment(jobs, results)
    data := []byte{64}
    jobs <- data
    received := <-results
    println(received[0])
}
```

This prints `65`. Reading `data[0]` in `main` after the send would refer to a moved buffer. The receiver owns the value. A discarded receive releases it immediately. An iteration releases any remaining loop value when it ends, including on `break` and `continue`. The last channel handle releases queued values in FIFO order. A drained receive yields the zero value and no cleanup obligation.

The [buffered version](../tests/pass/channel-buffered.gown) enqueues the buffer before starting the receiver. It prints `1`, `65` and `0`. Capacity changes when the sender can proceed. Both forms transfer ownership once. Dereferencing a borrowed buffer [cannot give the sender ownership](../tests/fail/channel-borrowed.gown). A borrowed integer can be copied with `out <- *n`.

### Launching a worker

In the `std` profile, `go f(args)` schedules a named function as an independent task. Host builds share worker threads by default. A CPU loop without a blocking operation runs until it returns or reaches a suspension point. The caller evaluates the arguments once, including any nested calls. The worker receives independent `int`, `uint32`, `bool` and `error` values, moved owners, signals, timestamps, contexts, cancellation functions and retained channel handles with the declared directions. It releases unused results on return. Returning from `main` ends the process without waiting for workers.

```gown
package main

func worker(out chan<- int) {
    out <- 42
    close(out)
}

func main() {
    ch := make(chan int)
    go worker(ch)
    for value := range ch {
        println(value)
    }
}
```

Use `go func() { ... }()` to start a worker literal. Explicit arguments are checked like arguments of a named worker. The [closure example](../examples/closure.gown) prints `41`, `2` and `42`. The worker keeps the launch-time value of `step`. Incrementing the caller's copy does not change the worker's copy.

```gown
package main

func main() {
    ch := make(chan int)
    n := 40
    go func(delta int) {
        ch <- n + delta
    }(2)
    println(<-ch)
}
```

A name bound inside the literal stays local. For a free local name, copy a scalar, retain a shared handle or move an eligible owner at launch. Using that owner again fails with `E204`. A worker cannot capture a borrow, request writer or callback parameter, even when the caller waits for its output. `E207` identifies the launch, original binding and captured use. A literal can launch another worker with `go func() { ... }()`. The child can use an enclosing worker's parameters. A name used only by the child still crosses the outer launch when it comes from the original caller. A parameter or local declaration in the worker hides a same-named variable outside it. Nested literals in ordinary argument position and captures by ordinary callbacks remain unsupported.

The [nested worker](../tests/pass/nested-capture.gown) prints `42`. The first launch moves `data` into the parent. The second moves it to the child. Only the child reads its contents.

```gown
package main

func main() {
	data := []byte{40}
	out := make(chan int)
	go func(delta int) {
		go func() {
			out <- data[0] + delta
		}()
	}(2)
	println(<-out)
}
```

In the named worker example the worker blocks until the receiver accepts `42`. Closing the channel ends the loop. Receiving the final value does not imply that the worker has returned.

The ordinary signature determines argument types and borrow modes. For example, `go io.WriteString(w, "too late")` could use a writer after its handler returns. The compiler reports `E207` at `go` and marks the writer and the argument. Finish that call synchronously instead. Other unsupported launches, including C functions, borrowed literal parameters, unsupported result types and scalar workers outside `std`, fail with `E303`.

### Selecting a channel

Use `select` in `std` to wait for one ready communication. The [two-input example](../examples/select.gown) prints `-1`, `21`, `42` and `0`. Each clause has a separate scope. `break` exits the selection. `continue` targets the enclosing loop.

```gown
package main

func main() {
    jobs := make(chan []byte, 1)
    jobs <- []byte{1}
    data := []byte{65}
    select {
    case jobs <- data:
        println(1)
    default:
        println(data[0])
    }
}
```

The queue is full, so the default prints `65`. A send of a named owner reserves it until a case wins. Only a winning send moves it. Using `data` after this selection would fail because one path moves it. If a send expression calls `build(data)`, that call moves `data` before selection even when a different case wins.

Evaluate each channel operand and send value once in source order. Choose one ready case pseudo-randomly. A nil channel cannot win. An empty closed channel returns the element zero and false. If the compiler can prove that only closed sends can win, it reports `E208` at the first such arrow, even with `default`. When readiness depends on execution, a selected send to a closed channel traps. Only a winning receive evaluates its assignment destinations. Use `case <-ch:`, `case x := <-ch:`, `case x, ok := <-ch:` or assign to existing destinations with `=`. With no ready case, run the single optional `default` or wait. An empty `select {}` waits forever.

### Waiting for workers

A worker can start a second group with `inner.Go(func() { ... })`. The [joined example](../tests/pass/joined-capture.gown) moves one buffer from `main` to the parent and then to the child. It prints `42`, `1` and `2` as the child, parent and caller finish. Waiting guarantees completion. It does not return a moved buffer or authorize capturing a stack reference. [Interface receivers](../tests/fail/capture-interface.gown) and [bound method values](../tests/fail/capture-method.gown) cannot carry a borrowed receiver into the child.

A zero `sync.WaitGroup` is ready to use in `std`. Start a named function or literal with signature `func()` through `group.Go`. It registers a worker before starting it. `group.Wait()` waits for all workers in this group, including their deferred calls and automatic cleanup. Waiting on an empty group returns immediately. After `Wait` returns you can wait again or launch another batch.

```gown
package main

import "sync"

func main() {
    var group sync.WaitGroup
    done := make(chan int, 1)
    group.Go(func() {
        defer close(done)
        done <- 42
    })
    group.Wait()
    println(<-done)
}
```

The channel has a free slot so the worker can finish before the receive. Using an unbuffered channel here would deadlock. The [worker pool](../examples/wait-group.gown) cancels four workers, waits for their deferred sends and reuses the group.

A group stays in place. To add work in a helper, take `g &mut sync.WaitGroup`. A read-only group permits `Wait`. Calling `Wait` leaves captured owners with the workers and grants no permission to capture local borrows. Use `go` for independent work that the group should ignore.

### Counting work with Add and Done

Call `group.Add(n)` before starting a batch. A task can call `group.Done()` or use `defer group.Done()` to subtract one on return. `group.Wait()` returns when both the manual counter and all workers started with `group.Go` have finished. Wait for all previous calls to Wait to return before adding another batch to an empty group.

```gown
package main

import "sync"

func main() {
    var group sync.WaitGroup
    results := make(chan int, 2)
    group.Add(2)
    for i := 0; i < 2; i++ {
        go func() {
            defer group.Done()
            results <- 21
        }()
    }
    group.Wait()
    println(<-results + <-results)
}
```

The example prints `42`. The worker retains the group's shared state without borrowing the caller's stack. The group itself cannot be copied or moved. A borrowed group cannot escape its function. A helper needs `&mut sync.WaitGroup` for Add, Done or Go.

Negative deltas can finish several manually registered tasks at once. Each automatic worker accounts for its own completion, so calling Done for that worker cannot release its automatic registration. The total must fit in 0 through 2,147,483,647. A provably invalid manual counter change fails with `E104`. A dynamic underflow, overflow or detectable early reuse traps.

### Locking shared work

A zero-valued `sync.Mutex` or `sync.RWMutex` starts unlocked. Use `Lock` and `Unlock` for exclusive access. Use `RLock` and `RUnlock` for concurrent readers. `TryLock` and `TryRLock` report success without waiting. Only release a lock you acquired, or one another task explicitly handed over.

```gown
package main

import "sync"

func visit(lock &mut sync.Locker) int {
    lock.Lock()
    defer lock.Unlock()
    return 21
}

func main() {
    var mu sync.Mutex
    var rw sync.RWMutex
    reader := rw.RLocker()
    a := visit(&mut mu)
    b := visit(&mut reader)
    println(a + b)
}
```

The example prints `42`. A helper taking `&mut sync.Locker` can also use `&mut rw` for exclusive access. The adapter returned by `RLocker` retains the same lock and maps Lock and Unlock to read operations. Assign it to a local before borrowing it. A worker can capture a lock or adapter directly. The parent and worker hold references to the same state. Locks cannot be copied or moved. They do not grant access to another task's borrowed storage.

A pending writer blocks new readers. Avoid recursive read locking. Release the old mode before changing modes. A provable conflicting acquisition or unmatched release on a local lock fails with `E210`. Shared locks and unknown modes require runtime checks for invalid releases. A blocking call can still deadlock.

### Initializing exactly once

A zero-valued `sync.Once` runs the first function passed to `Do`. Every caller waits until that function and its deferred calls finish. Later calls skip their functions. Use a separate Once for each independent initialization.

```gown
package main

import "sync"

func main() {
    var setup sync.Once
    answer := 0
    setup.Do(func() { answer = 42 })
    setup.Do(func() { answer = 99 })
    println(answer)
}
```

The example prints `42`. Pass a named Gown function, a `func()` parameter or a function literal with no arguments or results. The initializer runs synchronously. Its literal borrows local values exclusively, preserves existing borrows and retains shared handles such as channels. It cannot move an owner out of the caller or pass a borrowed local to a detached worker.

Pass `&mut sync.Once` to a helper. A worker literal can capture the Once itself and retain its shared state. Call Do inside the worker. Direct `go setup.Do(...)` and `defer setup.Do(...)` are unsupported. Reusing the same Once inside its own initializer fails with `E210` when the capture is visible. Avoid cyclic waits through other functions. Gown has no recoverable panic path for an initializer.

### Calling a function with a cached result

`sync.OnceFunc`, `sync.OnceValue` and `sync.OnceValues` bind an initializer that takes no arguments. Use a named Gown function or a function literal. The returned function starts the initializer on its first invocation. Every call waits for completion and returns the same zero, one or two results.

```gown
package main

import "sync"

func main() {
    load := sync.OnceValues(func() (int, bool) {
        return 42, true
    })
    other := load
    n, ok := other()
    again, ready := load()
    if ok && ready && n == again { println(n) }
}
```

The example prints `42`. Assigning a function to another local shares its state. Separate constructor calls create independent caches. `sync.OnceValue[int](f)` checks an explicit result type. `sync.OnceValues(f)` infers both types. Results must be copyable. Returning a string, buffer or another owner through a cache fails with `E205`.

A stored initializer captures values as a worker does. It copies scalars, retains shared handles and takes ownership of transferable owners at construction. Updating a captured scalar affects only the copy. Use `Once.Do` to change a caller's variable in place. Stack borrows cannot escape into a stored initializer. Discarding a function that never ran releases its captures.

For `start := sync.OnceFunc(f)`, use `start()`, `go start()`, `defer start()`, `group.Go(start)` or `setup.Do(start)`. An outer deferred call keeps the function bound at registration even if the local is reassigned. Gown does not replay recoverable panics.

### Waiting on a condition

Use `sync.NewCond(&mut m)` with a `sync.Mutex`, a `sync.RWMutex` or a local handle returned by `RLocker`. The condition retains the lock. `c.L.Lock()` and `c.L.Unlock()` operate on the same lock. Hold it while testing the condition and when calling `c.Wait()`.

```gown
package main

import "sync"

func main() {
    var m sync.Mutex
    c := sync.NewCond(&mut m)
    result := make(chan int, 1)
    var group sync.WaitGroup
    c.L.Lock()
    group.Go(func() {
        c.L.Lock()
        result <- 42
        c.Signal()
        c.L.Unlock()
    })
    for len(result) == 0 { c.Wait() }
    println(<-result)
    c.L.Unlock()
    group.Wait()
}
```

The example prints `42`. Wait registers the caller, unlocks, waits for a notification and reacquires the lock before returning. Check the condition in a loop because another task may have changed it. `Signal` wakes one registered waiter and `Broadcast` wakes all current waiters. A notification sent before registration has no effect. Either operation can run without the lock.

Use `&mut sync.Cond` in a helper. Workers can capture a condition directly. The read-only field `L` can be bound with `lock := c.L` and passed through `&mut sync.Locker`. A condition requires a concrete retained lock at construction. An arbitrary borrowed Locker cannot supply that lifetime. Missing initialization or a provably unlocked Wait fails with `E210`. Invalid dynamic releases trap.

### Sharing an integer map

The zero value of `sync.Map` starts empty. Use it when workers need to share integer keys and integer values. `Load`, `Swap` and `LoadAndDelete` return the previous value and a presence flag. A missing entry reads as `0, false`. `LoadOrStore` returns the actual value and whether it was already present.

```gown
package main

import "sync"

func main() {
    var m sync.Map
    m.Store(7, 40)
    if m.CompareAndSwap(7, 40, 42) {
        m.Range(func(key int, value int) bool {
            println(value)
            m.Delete(key)
            return true
        })
    }
}
```

This prints `42`. Each comparison and update runs as one operation. `CompareAndDelete` removes only a matching entry. `Clear` removes all entries. `Range` takes a snapshot before calling the visitor. The visitor may call other methods on the same map. Return false to stop early. Iteration order is unspecified.

A worker capture retains the shared map. Pass `&sync.Map` for a lookup and `&mut sync.Map` for updates. Copying the map, letting a borrowed handle escape to a worker or reusing a moved value in a visitor fails during compilation. Dynamic keys and values from Go's `any` interface are outside this implementation.

### Reusing byte buffers

A `sync.Pool` holds spare owned byte buffers. `Put` transfers ownership. Use the buffer returned by `Get` and reset its contents as needed. When the pool is empty, `Get` calls the optional `New` function or returns a buffer of length and capacity zero. `Put(nil)` has no effect.

```gown
package main

import "sync"

func main() {
    pool := sync.Pool{New: func() []byte { return make([]byte, 0, 16) }}
    b := pool.Get()
    b = append(b, 42)
    pool.Put(b)
    reused := pool.Get()
    println(reused[0])
}
```

The example prints `42` with one caller and one cached buffer. Multiple workers may share the pool. Never rely on the order or continued availability of stored buffers. Each pool caches up to 64 allocations. It releases overflow and drops unused buffers when the last handle goes away.

You can also declare `var p sync.Pool` and assign `p.New = fresh` for a named `func() []byte` or a noncapturing literal. Set `p.New = nil` to clear the factory. A direct `p.New()` bypasses the cache. A statically known missing factory causes `E210`. An unresolved missing factory traps at the call. Using a buffer after `Put` fails with `E204`. Finish active borrows before returning a buffer.

### Keeping values across cancellation

Use `context.TODO()` as a root when a caller has yet to provide a context. `context.WithValue(parent, key, value)` adds one integer key and value. `ctx.Value(key)` returns the most recent matching value and a presence flag. A miss returns `0, false`. The flag distinguishes a missing key from a stored zero.

```gown
package main

import "context"

func main() {
    parent, cancel := context.WithCancel(context.TODO())
    request := context.WithValue(parent, 7, 42)
    independent := context.WithoutCancel(request)
    cancel()
    <-request.Done()
    value, ok := independent.Value(7)
    if ok && independent.Err() == nil { println(value) }
}
```

The example prints `42`. A value wrapper shares its parent's Done channel. A context made by `WithoutCancel` keeps the values and has a nil Done channel, no deadline and no cancellation error. A new child can still have its own cancel function or timeout. Use a shared borrow to inspect values in a helper. A task can retain the context itself. Keys and values are currently limited to `int`.

### Reading a context deadline

Use `context.WithDeadline(parent, at)` with an absolute `time.Time`. Use `context.WithTimeout(parent, duration)` for a relative limit. Both return a child and a cancel function. The earlier deadline applies when the parent already has one.

```gown
package main

import (
    "context"
    "time"
)

func main() {
    now := time.Now()
    limit := now.Add(time.Hour)
    parent, cancel := context.WithDeadline(context.Background(), limit)
    child, stop := context.WithTimeout(parent, 2*time.Hour)
    cancel()
    deadline, ok := child.Deadline()
    if ok && deadline == limit && child.Err() == context.Canceled { println(42) }
    stop()
}
```

This prints `42`. Canceling a context preserves the timestamp returned by `Deadline()`. No deadline returns the zero time and `false`. Passing an explicit zero time to `WithDeadline` gives an expired deadline with `true`. A parent canceled before construction takes precedence. A value wrapper keeps its parent's deadline. `WithoutCancel` hides it.

### Finding the cancellation cause

`context.WithCancelCause` returns a child and a `context.CancelCauseFunc` that takes one `error`. The first cancellation wins. Call `ctx.Err()` for the standard status and `context.Cause(ctx)` for the underlying error. A nil argument to the cancel function selects `context.Canceled`.

```gown
package main

import (
    "context"
    "errors"
)

func main() {
    ctx, stop := context.WithCancelCause(context.Background())
    reason := errors.New("input closed")
    stop(reason)
    stop(nil)
    if ctx.Err() == context.Canceled && errors.Is(context.Cause(ctx), reason) {
        println(42)
    }
}
```

The program prints `42`. The cause follows the first cancellation of the child or its parent. A context created by `WithoutCancel` has no inherited cause. An active context returns `nil`. A call such as `defer stop(reason)` saves the handle and error at registration.

Use `context.WithDeadlineCause(parent, at, reason)` or `context.WithTimeoutCause(parent, duration, reason)` for a custom expiry error. Their returned `context.CancelFunc` takes no arguments. Calling it early sets the cause to `context.Canceled`. On expiry, `Err()` returns `context.DeadlineExceeded` and `Cause` returns the supplied error or the standard status if the error was nil.

### Running a callback on cancellation

`stop := context.AfterFunc(ctx, f)` schedules an independent task when the context is canceled or expires. Use a named `func()` or a function literal. Registering on an already canceled context schedules the task immediately. Calling `stop()` returns true only if that call prevented the callback. A false result can mean the callback is running, has finished or was already stopped.

```gown
package main

import "context"

func main() {
    ctx, cancel := context.WithCancel(context.Background())
    done := make(chan int, 1)
    payload := []byte{42}
    stop := context.AfterFunc(ctx, func() {
        done <- payload[0]
    })
    cancel()
    println(<-done)
    stop()
}
```

This prints `42`. Use a channel or a wait group when you need to wait for the callback. The stop function returns without waiting. Each registration is independent. Copied stop handles refer to the same registration. You may use `defer stop()`.

The one-shot callback can take ownership of a buffer at registration. Using `payload` in the caller afterward fails with `E204`, even when the callback is stopped. A borrowed local cannot escape into the callback. Cancel the context or use the stop function to retire a pending registration. Discarding the returned function alone leaves the callback active.

### Sharing an atomic pointer

An `atomic.Pointer` in Gown currently holds a reference to an `atomic.Int64`. Pass `&mut counter` when publishing a target. The compiler retains the counter's shared state during the call, so the pointer can outlive the original binding. Use `nil` to clear it. You can also use `atomic.LoadPointer(&p)`, `atomic.StorePointer(&mut p, &mut counter)`, `atomic.SwapPointer(&mut p, nil)` and `atomic.CompareAndSwapPointer(&mut p, &counter, nil)`.

```gown
package main

import "sync/atomic"

func main() {
	var p atomic.Pointer
	var count atomic.Int64
	count.Store(40)
	p.Store(&mut count)
	held, present := p.Load()
	if present && p.CompareAndSwap(&held, nil) {
		held.Add(2)
		println(count.Load())
	}
}
```

The program prints `42`. Load and Swap return a retained counter and a presence flag. Check the flag before using the counter as the previous target. A successful load keeps that target alive even after replacement. CompareAndSwap checks the identity of the shared state. Only a literal `nil` matches an empty pointer. An integer address, a raw stack pointer or a different target type fails compilation. Use a separately loaded handle when comparing and republishing the same counter, since overlapping read and write borrows are forbidden.

### Publishing an integer value

Use `atomic.Value` when readers must distinguish a missing value from zero. This port accepts an `int`. The second result of `Load` indicates whether a value exists. The second result of `Swap` indicates whether it replaced an existing value. The first result is zero when no prior value exists.

```gown
package main

import "sync/atomic"

func main() {
	var current atomic.Value
	if current.CompareAndSwap(nil, 0) {
		current.CompareAndSwap(0, 42)
	}
	value, present := current.Load()
	if present { println(value) }
}
```

The program prints `42`. Only one task can successfully initialize an empty cell with `CompareAndSwap(nil, value)`. A comparison against the integer zero requires an existing zero. `Store` replaces the value unconditionally. The compiler rejects a nil replacement, a noninteger value and copies of the cell. Workers that capture the cell share its contents.

### Sharing atomic counters

Import `sync/atomic` for a shared counter or flag. Declare one zero-initialized variable. Each worker that captures it uses the same state. Pass a shared borrow to read it in a helper and an exclusive borrow to change it. Copying the variable or sending a borrow to a worker is a compile error.

```gown
package main

import "sync"
import "sync/atomic"

func main() {
	var group sync.WaitGroup
	var total atomic.Int64
	for i := 0; i < 6; i++ {
		group.Go(func() { total.Add(7) })
	}
	group.Wait()
	println(total.Load())
}
```

The program prints `42`. `atomic.Bool`, `atomic.Int32`, `atomic.Int64`, `atomic.Uint32`, `atomic.Uint64` and `atomic.Uintptr` support `Load`, `Store`, `Swap` and `CompareAndSwap(old, new)`. Swap returns the previous value. CompareAndSwap returns whether the exchange succeeded. Integer types add `Add`, which returns the wrapped sum, and `And` and `Or`, which return the previous value. All operations are sequentially consistent.

The integer functions accept checked borrows. For a local `var n int32`, use `atomic.LoadInt32(&n)` and `atomic.AddInt32(&mut n, 1)`. Capturing an ordinary integer copies it into the worker. Choose a typed atomic variable for a shared counter. The Uintptr operations take `uint64` on the supported desktops. They provide integer arithmetic without converting an address to a pointer.

### Cancellation and deadlines

In `std`, import `"context"` and `"time"`. A task can wait for its output channel or for cancellation. In the [producer example](../examples/cancel.gown) the output has no receiver. Canceling the parent lets the child report `7`.

```gown
package main

import (
    "context"
    "time"
)

func main() {
    parent := context.Background()
    ctx, cancel := context.WithTimeout(parent, time.Second)
    cancel()
    <-ctx.Done()
    if ctx.Err() == context.Canceled { println(1) }
}
```

| Expression | Meaning |
|---|---|
| `context.Background()` | Return a root `context.Context`. Both `Done()` and `Err()` return `nil`. |
| `ctx, cancel := context.WithCancel(parent)` | Share the parent and return a child plus a `context.CancelFunc`. Call `cancel()` with no arguments. Repeated calls are safe. |
| `ctx, cancel := context.WithTimeout(parent, d)` | The earlier of parent cancellation and the child's timeout applies. Nonpositive durations expire immediately. |
| `ctx.Done()` | Return a receive-only `<-chan struct{}`. Closing it signals cancellation to all receivers. |
| `ctx.Err()` | Return `nil` while active. The first observed cancellation cause remains `context.Canceled` or `context.DeadlineExceeded`. |
| `time.Now()`, `time.Since(start)` | Read the current `time.Time` or the elapsed `time.Duration`. Elapsed time uses the monotonic clock when the starting value includes a reading. |
| `time.Unix(sec, nsec)` | Construct a local `time.Time` from seconds and nanoseconds since 1970-01-01 UTC. Either argument may be negative. |
| `t.Unix()`, `t.UnixNano()`, `t.Nanosecond()` | Read Unix seconds, total Unix nanoseconds or the nonnegative fractional nanoseconds. The `UnixNano` result is undefined if it cannot fit in `int64`, including for the zero time. |
| `t.UTC()`, `t.Local()` | Return the same instant with the UTC or local location. |
| `t.Date()`, `t.Clock()` | Return year, month, day or hour, minute, second in the selected location. Read individual fields with `Year`, `Month`, `Day`, `Hour`, `Minute` and `Second`. |
| `t.Weekday()`, `t.Zone()` | Read the weekday or an owned zone abbreviation with its offset in seconds east of UTC. `time.Month` and `time.Weekday` are integer aliases. Months run from `time.January` (1) to `time.December` (12). Weekdays run from `time.Sunday` (0) to `time.Saturday` (6). |
| `t.IsZero()`, `t.Equal(u)`, `t.Before(u)`, `t.After(u)` | The zero value is 0001-01-01 00:00:00 UTC. These methods compare instants. The operators `==` and `!=` also compare locations and monotonic clock readings. |
| `t.Add(d)`, `t.Sub(u)` | Shift a timestamp by a duration or get the elapsed duration between two timestamps. `Sub` uses the monotonic clock when both values carry a reading. |
| `time.After(d)` | Return a receive-only `<-chan time.Time`. It delivers one timestamp when due and stays open. Both `len` and `cap` report zero. |

Use `t, err := time.Parse(layout, value)` to read a time. Both input strings are borrowed. An error returns a zero time. `t.Format(layout)` and `t.String()` return owned strings. A layout uses the reference date `Mon Jan 2 15:04:05 -0700 MST 2006`. When the layout ends at whole seconds, a fractional part such as `.7` is still accepted. To read fractions with fixed precision use zeros, for example `.000` for milliseconds. Use nines to suppress trailing zeros in output. Parse RFC 3339 input with `time.RFC3339` even if the input has fractional seconds.

```gown
package main

import "time"

func main() {
    t, err := time.Parse("2006-01-02 15:04:05", "2010-02-04 21:00:57.7")
    if err != nil { println(err); return }
    println(t.Nanosecond())
    println(t.Format(time.RFC822Z))
}
```

The `time` package exports 19 layout strings, including `Layout`, `DateTime`, `DateOnly` and `TimeOnly`. Use `time.RFC822` for `"02 Jan 06 15:04 MST"` and `time.RFC822Z` for `"02 Jan 06 15:04 -0700"`. Other layouts include `ANSIC`, `UnixDate`, `RubyDate`, `RFC850`, `RFC1123`, `RFC1123Z`, `RFC3339`, `RFC3339Nano`, `Kitchen`, `Stamp`, `StampMilli`, `StampMicro` and `StampNano`. Qualify each name with the imported package name. A shared string parameter can read a layout directly. The assignment `s := time.RFC822` gives `s` its own string. Assigning to the constant fails with `E202`.

`time.Duration` is currently an alias for signed `int` nanoseconds. Use `time.Duration(n)` or multiply by `time.Nanosecond`, `time.Microsecond`, `time.Millisecond`, `time.Second`, `time.Minute` or `time.Hour`. A signal has type `struct{}` and value `struct{}{}`. Use `ch := make(chan struct{}, 1)` and `ch <- struct{}{}` for an explicit notification.

Workers can share a context or cancellation handle. Cancellation leaves ownership with the worker. A subsequent use of a transferred buffer fails with `E204`. Sending to or closing a receive-only signal fails with `E102`. When cancellation and a send are both ready, either case may win. Wait for an explicit result when completion matters.

### Embedding time zone data

Use `import _ "time/tzdata"` in a std program to include the pinned IANA database. The import has no exported names. A dependency can make the same request. The compiler includes a single copy even when several packages import it.

```gown
package main

import (
    "time"
    _ "time/tzdata"
)

func main() {
    loc, err := time.LoadLocation("Asia/Jerusalem")
    if err != nil { println(err); return }
    stamp := time.Date(2024, time.July, 15, 12, 0, 0, 0, loc)
    println(stamp.Format("15:04 -07:00"))
}
```

This prints `12:00 +03:00`. Gown also includes the database automatically for LoadLocation and ZoneBounds. An explicit data import keeps the archive even without these calls. The Local setting continues to use the host clock rules. No network access or installed time zone files are needed for explicit named lookups.

### Running a function after a delay

`timer := time.AfterFunc(d, f)` schedules a separate task to call a named Gown function or literal with signature `func()`. Nonpositive delays schedule the task immediately. Its `timer.C` is always nil. Use a channel to observe completion.

```gown
package main

import "time"

func main() {
    done := make(chan int)
    timer := time.AfterFunc(time.Hour, func() { done <- 42 })
    timer.Reset(time.Millisecond)
    println(<-done)
}
```

This prints `42`. Stop returns true if it prevented a pending call. Reset returns true if it rescheduled a pending call. Otherwise it schedules a new call and returns false. A new invocation can overlap a previous one. Neither operation waits for an existing callback to finish. Discarding the timer handle leaves the scheduled call active while the program runs.

The literal captures values at registration. Share channels or other shared handles to coordinate invocations. A borrowed local or an owner such as a byte slice cannot be retained for repeated calls. Create the owner inside the callback or receive it through a channel.

### Loading caller supplied time zone data

`time.LoadLocationFromTZData(name, data)` borrows a string and a byte slice and returns a location and an error. It accepts TZif versions 1, 2 and 3. You can reuse the input after the call. The location keeps the supplied name even if it matches a built-in name.

```gown
package main

import "time"

func main() {
    data := []byte{84, 90, 105, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 8, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 14, 16, 1, 4, 83, 84, 68, 0, 68, 83, 84, 0}
    loc, err := time.LoadLocationFromTZData("Example", data)
    if err != nil { println(err); return }
    data = []byte{}
    epoch := time.Unix(0, 0)
    stamp := epoch.In(loc)
    println(stamp.Format("15:04 MST"))
}
```

The sample switches to daylight saving time at the Unix epoch and prints `01:00 DST`. Invalid headers, short sections and out-of-range indices return an error. Zone abbreviations must fit seven printable ASCII bytes. Equal names with identical data share one entry. Each distinct entry stays in memory until the last program task exits, so avoid loading unbounded sequences of distinct files.

### Reading time zone boundaries

`start, end := stamp.ZoneBounds()` returns the start of the current zone interval and the start of the next interval. Both bounds use the timestamp's location and have zero fractional seconds. A missing bound is a zero time. Check each result separately with `IsZero()`.

```gown
package main

import "time"

func main() {
    ny, err := time.LoadLocation("America/New_York")
    if err != nil { println(err); return }
    stamp := time.Date(2024, time.July, 1, 12, 0, 0, 0, ny)
    start, end := stamp.ZoneBounds()
    println(start.Format(time.DateOnly))
    println(end.Format(time.DateOnly))
}
```

This prints `2024-03-10` and `2024-11-03`. UTC and fixed locations have two open bounds. Named locations use the pinned transition table and recurring rules. Following Go, a recurring rule can return the start or end of the year for the edge farther from a transition.

For Local on Windows, the host supplies recurring rules. On Unix, a matching named TZ setting uses the pinned archive. Otherwise a daily search up to 370 days on either side resolves nearby changes to the second. That fallback can miss shorter or more distant intervals. Use an explicit named location for historical boundaries.

### Loading a named time zone

`time.LoadLocation(name)` borrows a string and returns a location and an error. Use an exact IANA name such as `America/New_York` or `Asia/Seoul`. `""` and `"UTC"` select UTC. `"Local"` selects host rules. Unknown names, absolute paths and names containing `..` return a zero location and a non-nil error.

```gown
package main

import "time"

func main() {
    ny, err := time.LoadLocation("America/New_York")
    if err != nil { println(err); return }
    before := time.Date(2024, time.March, 9, 12, 0, 0, 0, ny)
    after := before.AddDate(0, 0, 1)
    println(time.FormatDuration(after.Sub(before)))
}
```

This prints `23h0m0s`. Noon stays at noon when the clocks advance. The compiler embeds the zone archive from go1.27.5 when a program calls the loader. Named lookups use that archive on all hosts and never download data. They ignore ZONEINFO and host search directories. `loc.String()` returns the location name. `stamp.Zone()` returns the abbreviation and offset at the instant.

### Checking daylight saving time

`stamp.IsDST()` reports whether the location observes daylight saving time at that instant. UTC and fixed offsets always return false. A name such as PDT on a fixed zone does not supply transition rules.

```gown
package main

import "time"

func main() {
    stamp := time.Date(2024, time.July, 1, 12, 0, 0, 0, time.UTC)
    if !stamp.IsDST() { println("UTC") }
}
```

Call `stamp.Local()` before the query to use the host's local rules. The method borrows the time and leaves the instant and its clock reading unchanged.

### Inspecting timestamp parse errors

`time.Parse` and `time.ParseInLocation` keep their two results, a timestamp and a copyable error. Use `time.ParseDetailed(layout, value)` or `time.ParseInLocationDetailed(layout, value, loc)` when the failure must retain text. They return `(time.Time, time.ParseError, error)`. Check the last result first.

```gown
package main

import "time"

func main() {
    _, detail, err := time.ParseDetailed(time.DateOnly, "2024-13-11")
    if err != nil { println(detail.Error()) }
}
```

This prints `parsing time "2024-13-11": month out of range`. The error record owns `Layout`, `Value`, `LayoutElem`, `ValueElem` and `Message`. Here the layout element is `01` and the remaining value is `-11`. A field that fails to match keeps the input from before the attempt. When Message is empty, Error describes both mismatched elements. The method borrows the record and returns an owned string.

Success gives an empty detail record. Failure gives the zero timestamp. Moving a detail record transfers its strings. The inputs can be reassigned immediately. A bare error has no reference back to the record.

### Duration arithmetic and calendar names

A duration counts signed nanoseconds. Use `time.DurationRound(d, m)` to round to the nearest multiple of m, with ties away from zero. `time.DurationTruncate(d, m)` rounds toward zero. Both return d when m is nonpositive. Round saturates at either signed limit. `time.DurationAbs(d)` maps the smallest duration to the largest.

```gown
package main

import "time"

func main() {
    span := -2*time.Minute-30*time.Second
    rounded := time.DurationRound(span, time.Minute)
    println(time.FormatDuration(rounded))
}
```

This prints `-3m0s`. `DurationNanoseconds`, `DurationMicroseconds` and `DurationMilliseconds` return whole units as `int64`. `DurationSeconds`, `DurationMinutes` and `DurationHours` include fractions and return `float64`. These functions and `FormatDuration` live in the time package because Duration is an integer alias.

Use `time.FormatMonth(time.March)` and `time.FormatWeekday(time.Friday)` for full English names. For diagnostics, `stamp.GoString()` returns a string in Go's time.Date notation, including the location. Fixed zone names use quoted text with byte escapes. The string is intended for inspection.

### Stopping and resetting timers

`time.NewTimer(d)` returns a `time.Timer` that fires once. `time.NewTicker(d)` returns a `time.Ticker` that repeats at a positive interval. Read the channel in `timer.C` or `ticker.C` to receive a scheduled time. A controller moves on assignment. Its channel can be copied and keeps the same identity across resets.

```gown
package main

import "time"

func main() {
    timer := time.NewTimer(time.Hour)
    defer timer.Stop()
    ch := timer.C
    if timer.Stop() { println("stopped") }
    timer.Reset(0)
    <-ch
    println("received")
}
```

This prints `stopped` and then `received`. Stop and Reset require exclusive access. For a timer they return whether a pending delivery was canceled, including a due value that was never received. For a ticker neither returns a value. Stop leaves the channel open. Reset discards an old pending value and starts a new schedule. Ticker intervals must be positive. A known invalid interval produces `E104` and a dynamic invalid interval traps before changing the schedule.

A zero controller has a nil channel. Its first Reset initializes it. A channel copied while it was nil stays nil. Use the constructors when sharing a channel before reset.

### Sleeping and receiving ticks

`time.Sleep(d)` pauses the current task for at least the positive duration `d`. It returns immediately for zero or negative durations. `time.After(d)` delivers one time value. `time.Tick(d)` delivers successive scheduled times. Both return a receive-only `<-chan time.Time` whose visible length and capacity are zero.

```gown
package main

import "time"

func main() {
    ticks := time.Tick(time.Millisecond)
    first := <-ticks
    time.Sleep(2*time.Millisecond)
    next := <-ticks
    if next.After(first) { println("advanced") }
}
```

A slow reader can miss intervals. Scheduled timestamps stay aligned with the initial period. Copies of a channel share its stream. Each value reaches one receiver. A nonpositive Tick period returns a nil channel, disabling its case in a select. Receiving directly from a nil channel blocks. A time channel cannot be sent to or closed. The final channel release also releases the timer.

### Encoding timestamps

`Time.MarshalBinary`, `Time.MarshalText` and `Time.MarshalJSON` return an owned byte slice and an error. Binary output keeps nanoseconds and a signed zone offset, including any seconds. Text uses RFC 3339 with optional fractional seconds. JSON surrounds that text with quotes. Both text forms require a year from 0 to 9999 and a zone hour below 24. They keep offsets to the minute.

```gown
package main

import "time"

func main() {
    t := time.Date(2024, 2, 29, 12, 0, 0, 125000000, time.UTC)
    data, err := t.MarshalBinary()
    if err != nil { println(err); return }
    var restored time.Time
    if restored.UnmarshalBinary(data) != nil { return }
    println(restored.Format(time.RFC3339Nano))
}
```

This prints `2024-02-29T12:00:00.125Z`. `AppendBinary` and `AppendText` consume a destination and return the extended buffer and an error. `UnmarshalBinary`, `UnmarshalText` and `UnmarshalJSON` exclusively borrow the receiver and read the input during the call. Invalid binary data leaves the timestamp intact. Invalid timestamp text sets it to zero. A JSON `null` leaves it unchanged. `GobEncode` and `GobDecode` use the same binary representation. The encoded forms omit the monotonic reading and zone name.

### Parsing in a location

Call `time.ParseInLocation(layout, input, loc)` when a date without a zone belongs to a particular location. `time.Parse` assumes UTC for the same input. An explicit Z or UTC takes precedence. A matching numeric offset keeps the supplied location. A different offset creates a fixed location for that instant.

```gown
package main

import "time"

func main() {
    east, err := time.FixedZone("AST", 10800)
    if err != nil { println(err); return }
    t, bad := time.ParseInLocation("Jan 02 2006 MST", "Feb 01 2013 AST", east)
    if bad != nil { println(bad); return }
    u := t.UTC()
    println(u.Format(time.RFC3339))
}
```

The result is `2013-01-31T21:00:00Z`. A name such as AST can mean different offsets. Use an explicit location or numeric offset for an unambiguous interpretation. Unknown abbreviations normally have zero offset. A signed suffix on GMT supplies an offset in hours. The parser borrows both strings and returns a self-contained timestamp.

### Calendar dates and time zones

Use `time.Date(year, month, day, hour, minute, second, nanosecond, loc)` to normalize a set of calendar fields. Use `Time.AddDate(years, months, days)` to move the calendar in the timestamp's own location. For instance, adding one month to January 31 in 2023 produces March 3, since February has 28 days.

```gown
package main

import "time"

func main() {
    t := time.Date(2023, time.January, 31, 7, 30, 0, 0, time.UTC)
    next := t.AddDate(0, 1, 0)
    println(next.Format(time.DateOnly))
}
```

A zero `time.Location` means `time.UTC`. Use `time.Local` for the host's zone. A calendar day across a daylight saving transition can take 23 or 25 hours. Use `t.Add(24*time.Hour)` for an exact elapsed interval.

`loc, err := time.FixedZone("NPT", 20700)` makes a location at a fixed offset in seconds east of UTC. Check the error before use. Names can occupy up to seven bytes. The location keeps its own copy. `t.In(loc)` changes the location while preserving the instant, `t.Location()` retrieves it, and `loc.String()` returns its name. Locations support equality. Integer offsets cannot stand in for locations.

### Calendar layouts and appended text

`time.Parse` rejects impossible dates, including day zero. The ordinal forms `002` and `__2` count from January 1 with zero or space padding. When both a calendar date and ordinal appear, they must agree. Layouts with a period or comma may use zero digits for a required fraction or nines for an optional fraction. Extra input precision is truncated to nanoseconds.

```gown
package main

import "time"

func main() {
    t, err := time.Parse("2006-002", "2024-060")
    if err != nil { println(err); return }
    prefix := []byte{35, 32}
    result := t.AppendFormat(prefix, time.DateOnly)
    println(t.Format(time.DateOnly))
    println(len(result))
}
```

This prints `2024-02-29` and `12`. AppendFormat consumes the byte buffer and returns the prefix followed by the formatted time. The timestamp and layout stay available. The layouts `-07`, `-0700`, `-07:00`, `-070000` and `-07:00:00` include a signed offset. Replace the minus in the layout with Z to render a zero offset as Z.

### Reading and writing durations

`time.ParseDuration(text)` reads a shared string and returns a signed nanosecond count and an error. A leading plus or minus sign applies to the entire input. Combine numbers and the units ns, us, µs, μs, ms, s, m and h. A bare zero is valid. A day has no fixed duration in this syntax.

```gown
package main

import "time"

func main() {
    d, err := time.ParseDuration("1h30m250us")
    if err != nil { println(err); return }
    println(time.FormatDuration(d))
}
```

This prints `1h30m0.00025s`. Fractions are converted to whole nanoseconds per component. Invalid text, a missing or unknown unit, or a total outside the signed 64-bit range returns zero and an error. FormatDuration produces owned text and uses the micro sign µ for microseconds. It provides the behavior of Go's Duration.String for Gown's integer alias.

### Clock units and rounding

Use `time.UnixMilli(n)` or `time.UnixMicro(n)` for signed counts since 1970 UTC. The result uses the local location. Read a count back with `t.UnixMilli()` or `t.UnixMicro()`. A partial unit rounds toward the earlier instant, so one microsecond before the epoch gives −1 millisecond. The requested count must fit in int64.

```gown
package main

import "time"

func main() {
    t, err := time.Parse(time.DateTime, "2021-01-01 12:34:56")
    if err != nil { return }
    year, week := t.ISOWeek()
    hour := t.Round(time.Hour)
    println(year)
    println(week)
    println(hour.Format(time.TimeOnly))
}
```

January 1, 2021 belongs to ISO week 53 of 2020. The example prints `2020`, `53` and `13:00:00` on separate lines. YearDay counts from 1 in the calendar year.

- `t.Compare(u)` returns −1, 0 or 1 for earlier, equal or later. Comparisons and Sub use monotonic readings when both operands have one.
- `t.Truncate(d)` rounds down to a multiple of d since year 1 UTC. `t.Round(d)` chooses the nearest multiple, rounding ties toward the later instant. Both preserve the location and discard the monotonic reading. A nonpositive interval only discards that reading.
- `time.Until(t)` measures the time left until t. Sub, Since and Until clamp results outside the signed 64-bit nanosecond range. UTC and Local discard the monotonic reading.

### Collections of owners

An array or slice can hold strings, string slices, byte buffers, integer buffers or records that own those values. For example, `[][]string` owns each row and every field in that row. `[][][]byte` and `[][][]uint8` own rows of byte buffers. A fixed outer array such as `[2][][]byte` follows the same rule for initialized slots. A [nested record](../examples/nested.gown) may store an earlier owning record. Use a local borrow or a helper to access its fields. Keep files and custom cleanup outside these element and child types. Buffer and nested fields cannot use JSON tags or C layout. Collections of owners require the `alloc` or `std` profile.

```gown
package main

import "slices"

type Entry struct {
	Name string
	Data []byte
}

func main() {
	rows := make([]Entry, 0, 1)
	rows = append(rows, Entry{Name: "one", Data: []byte{42}})
	snapshot := slices.Clone(rows)
	first := slices.Take(&mut rows, 0)
	println(first.Name)
	for _, item := range snapshot {
		println(len(item.Data))
	}
	var pair [2]Entry
	pair[0] = first
	moved := pair[0]
	println(moved.Name)
}
```

This prints `one`, `1` and `one`. The [growth and replacement example](../examples/owners.gown) modifies one copy and returns early.

| Operation | Result |
|---|---|
| `var pair [2]Entry` | Reserve two vacant slots. Store into a slot before reading or borrowing it. A whole-array borrow, move or iteration needs every slot initialized on every incoming path. |
| `[2]Entry{a, b}`, `[]Entry{a, b}` | Move both owners into the collection. Supply every fixed slot in a literal. |
| `var rows []Entry`, `make([]Entry, 0, n)` | Start empty. An optional capacity reserves storage. Only zero is accepted as the initial length in `make`. |
| `rows = append(rows, x)` | Consume the named slice and `x`. The result owns the elements and any new allocation. Finish all live element borrows before growth. |
| `rows[i] = x` | Evaluate `x` before releasing the previous element. Replacing a vacant fixed slot initializes it. |
| `p := &rows[i]`, `p := &mut rows[i]` | Borrow one element. Distinct literal indices permit independent access. An unresolved index can overlap any element. |
| `x := pair[0]` | Move a whole fixed element at a constant index. Reinitialize that slot before using it again. |
| `x := slices.Take(&mut rows, i)` | Remove an element by index from an owned slice. Later elements shift left. The allocation keeps its capacity. |
| `for i, item := range rows` | Copy the index and borrow the element for reading. A write through `item` fails with `E202`. |
| `copy := slices.Clone(rows)` | Explicitly copy each owned field, including nested buffers. The result has the same type and its own storage. |

For a record field such as `Names []string`, `len(a.Names)` and `cap(a.Names)` borrow the field while reading its descriptor. They preserve the owner and its elements. `slices.Clone(a.Names)` copies the strings. `slices.Take(&mut a.Names, i)` removes one string from a field of an owned local. The parent retains the shortened slice.

A slice index in a value context would duplicate an owner. Take or borrow the element explicitly. Moving a single field out of an owning record also fails with `E205`. Reading a [vacant fixed slot](../tests/fail/owner-hole.gown) fails with `E209`. A [live borrow across growth](../tests/fail/owner-loan.gown) fails with `E201`. The compiler checks known bounds before emission and guards dynamic indices before changing any descriptor.

### Range loops

For maps, `range` yields keys and optionally values. For sequences, `range` visits a named array, slice or shared buffer view in ascending index order. For [owner elements](#collections-of-owners), each iteration receives a shared borrow. A call that returns a view, such as `buf.Bytes()`, runs once. Empty inputs take no iterations.

```gown
package main

func main() {
	data := []int{40, 8, 2}
	var total int
	for i, v := range data {
		if i == 1 { continue }
		total = total + v
	}
	println(total)
}
```

This prints **42**. For these integer inputs each iteration binds copies of the index and element. The index has type `int`. An integer array element keeps its declared width. Buffer elements produce `int`, including a byte read as a value from 0 to 255. Changing a copy leaves the source and the next index unchanged. Names are local to the loop and must be new.

| Form | Values available in the body |
|---|---|
| `for range data { ... }` | No binding |
| `for i := range data { ... }` | Index only |
| `for i, _ := range data { ... }` | Index only |
| `for _, v := range data { ... }` | Value only |
| `for i, v := range data { ... }` | Index and value |

When every element has the same known value, each iteration starts with that value. For example, dividing by the [iteration value of a fresh buffer](../tests/fail/range-zero.gown) fails with `E107`. A known empty input supplies no iteration value. Changing the loop variable only changes the local copy.

A [fixed array loop](../examples/range-arrays.gown) accepts an owner or a reference and uses the declared length. It needs no allocation and works in `core`. The loop borrows the input for reading. A path that may repeat cannot write, replace, move or grow the source. `continue` advances the internal cursor. `break` exits the nearest loop, switch or select. The borrow ends after its last reachable use. A declaration containing only `_` fails with `E101`. Use `for range data` to ignore both results.

### Owned buffers and views

Use `[]int` for signed integers and `[]byte` for bytes. A buffer owns its allocation. `var a []int` and `[]int{}` start empty. `make([]int, n)` gives you `n` zeroes. `make([]int, n, c)` reserves capacity `c`. Use `len(a)` for the initialized length and `cap(a)` for capacity. Both operations evaluate a function call once. For example, `len(b.String())` measures an owned string and `cap(make([]byte, 2, 8))` gives 8. Gown releases a temporary owner after the measurement. Measuring a view such as `len(b.Bytes())` leaves its source with the caller. `cap` rejects strings and maps. Length and capacity must satisfy `0 <= n <= c`. Allocation failure traps.

The compiler tracks known integers in local variables, fixed arrays and struct fields. For example, when `offsets := [2]uint32{0, 2}` and `data` has length 2, [`data[offsets[1]]`](../tests/fail/array-index.gown) fails with `E104`. Copying an array preserves an independent snapshot of its known elements. A write at an unknown index clears those facts for the affected array.

For `func head(data &[]int, n int) &[]int { return data[:n] }`, the result length is the value passed as `n`. The compiler rejects a known negative or excessive count at the call. [Reading index 2 after requesting two elements](../tests/fail/prefix-argument.gown) also fails, even when the input has spare capacity. The same checks apply to `data[lo:hi]` and `data[lo:]` when the endpoints are unchanged `int` or `uint32` arguments. They also apply to a wrapper that passes those arguments in a different order. In [`span(data, 3, 1)`](../tests/fail/interval-arguments.gown), the error points to `3` and a note points to `1`. Endpoints that depend on unknown values are checked at runtime.

A helper can take a start and a size, compute `end := start + size` and return `data[start:end]`. With unchanged signed arguments the result length is `size` and the capacity is `cap(data) - start`. [Requesting three elements at index 2](../tests/fail/window-size.gown) fails for a four-element input. The diagnostic identifies the size and points back to the start.

A returned suffix such as `data[len(data)-2:]` has two elements. Its capacity includes any unused space after the end of the input. Returning `data[1:len(data)-1]` removes two elements from the length but only one from the capacity. After two such calls, [indexing the result at `len(data)-4`](../tests/fail/returned-tail.gown) fails with `E104`.

A function returning `data[1:3]` lends exactly two elements. The [forwarding example](../tests/fail/returned-bounds.gown) fails at `part[2]` even though the owner has four elements. The compiler checks the input length at the call when a shared result requires more elements than the caller can supply. For example, [taking four bytes and returning an empty prefix](../tests/fail/returned-minimum.gown) still requires four initialized bytes. A capacity of nine cannot make a three-byte input valid. If branches return views of different lengths, the runtime still checks the actual result.

For `part := data[n:n+3]`, a successful slice has length 3 even when `n` is a parameter. The compiler rejects `part[3]` and accepts `part[2]`. In the [tail example](../tests/fail/slice-offset.gown), `len(data) - 1` is already one past the last element of `data[1:]`.

A partial integer `copy` replaces only the transferred elements. With `dst := []int{3, 4, 5}` and `src := []int{9, 0}`, `copy(&mut dst[1:], src[1:])` writes a single zero. The checker rejects `42 / dst[1]` and still knows that `dst[2]` is 5.

A complete copy from a known source gives the destination independent values. For example, `dst := make([]byte, 1)` followed by `copy(&mut dst, "λ")` stores 206. The compiler rejects `42 / (dst[0] - 206)` with `E107`. A zero-length transfer leaves all values unchanged.

For `n := copy(&mut dst, src)`, `n` is the first invalid index of the shorter input. When `dst` is a fresh clone of `src`, both lengths equal `n`. The [copy count example](../tests/fail/copy-end.gown) fails at `dst[n]` with `E104` even if the input length comes from the caller. A longer destination can still contain an untouched element at `n`.

An index must be strictly below the current length. The [saved length example](../tests/fail/saved-length.gown) fails with `E104` because `end := len(input)` followed by `input[end]` is invalid for every length. The same applies to a saved capacity. A successful `input = append(input, 42)` changes the length, so the old end can now refer to the appended byte. After adding four bytes, offsets zero through three from the saved length address the new bytes. [Offset four](../tests/fail/append-saved-end.gown) reaches the new end and fails with `E104`.

Adding a known nonnegative offset to an unchanged length or capacity also produces an invalid index. The [offset example](../tests/fail/offset-end.gown) fails at `data[i]` with a note at `len(data)`. If the signed addition wraps, the index is negative. With `larger := make([]byte, len(data) + 1)`, `larger[len(data)]` is valid and `larger[len(data) + 1]` fails.

`strings.Clone`, `bytes.Clone` and `slices.Clone` copy the current length. A cloned buffer starts with capacity equal to its length. Growing one buffer leaves the other's bounds unchanged. In the [invalid string access](../tests/fail/clone-bounds.gown), `"λ"` takes two UTF-8 bytes, so the compiler rejects index 2 on its clone. Sorting or reversing an integer buffer preserves both length and capacity.

Even with an unknown input length, `dup := bytes.Clone(input)` followed by [`dup[len(input)]`](../tests/fail/clone-end.gown) fails with `E104`. The index is one past the final byte for every nonempty input, and an empty input has no valid index. The same rule applies in the other direction. After `dup = append(dup, 77)`, `dup[len(input)]` reads the new byte.

Appending one or more integers preserves the previous elements, including when the buffer grows. For example, `x := []int{7, 9}` followed by `y := append(slices.Clone(x[:1]), 0)` produces `[]int{7, 0}`. The compiler rejects `42 / y[1]` with `E107`.

An exclusive argument such as `fill(&mut x[1])` can change element 1. The other known integer elements retain their values. For `p := &mut x[i]`, changing `i` later leaves `p` pointing at the original element.

After a branch, a known element keeps its value when all incoming paths agree at that position. With `x := []int{1, 0}`, a conditional change to `x[0]` still leaves `42 / x[1]` invalid. A conditional change to `x[1]` itself can make that division valid.

The checker tracks individual positions in `[]int` literals and assignments. For example, after `x := []int{7, 0}` and `x[0] = 2`, `x[x[0]]` fails with `E104` and `1 / x[1]` fails with `E107`. A store through a nested writable view also updates the corresponding position in the owner. A clone keeps its own values.

Every successful read of `data := make([]int, n)` yields zero until an element can change. For example, `r := &data[1]` followed by `42 / *r` fails at compile time with `E107`. A known invalid index fails first with `E104`. An updated element can hold a nonzero divisor.

The length passed to `make` determines the first invalid index. If `n` is a function parameter, `data := make([]int, n)` followed by [`data[n]`](../tests/fail/make-size.gown) fails with `E104`. The diagnostic points to the access and the allocation. An unchanged copy of `n` identifies the same invalid index. A positive offset also fails, as in [`data[n+1]`](../tests/fail/offset-size.gown). For `make([]int, n + 2)`, the index `n + 1` is valid when `n` is nonnegative and the allocation succeeds. After `data = append(data, 7)`, `data[n]` refers to the new element.

The checker also tracks sizes read from another buffer. With `end := len(src)` and `data := make([]byte, end)`, [`data[end]`](../tests/fail/make-end.gown) fails with `E104` even when the size is unknown. With `data := make([]byte, cap(src))`, the same index is valid if `src` has spare capacity. The new buffer owns its storage in either case.

Changing `src` does not change an integer already saved in `end`. In the [independent allocation example](../tests/fail/saved-allocation.gown), appending to `src` leaves `dst[end]` out of bounds. A new read of `len(src)` observes the changed length. Appending to `dst` itself makes its former end a valid index.

The maximum buffer length and capacity are both `1152921504606846975` elements. A known length that would cross this limit on append fails with `E105`, even if the capacity is unknown. For example, [adding four bytes](../tests/fail/append-length-limit.gown) requires at least four remaining positions within the limit.

A known capacity limits the largest possible length. For `buf := make([]byte, n, 4)` the compiler [rejects `buf[4]`](../tests/fail/capacity-index.gown) for every `n`. Reading `buf[3]` still requires a length of at least four at runtime. A buffer with zero capacity has no valid index.

With caller-supplied `n` and `c`, `data := make([]byte, n, c)` followed by [`data[c]`](../tests/fail/make-capacity.gown) also fails with `E104`. A successful allocation guarantees `n <= c`. A saved copy of `c` remains an invalid index even after assigning a new value to `c`. If the buffer was full, appending an element makes the old capacity a valid index.

The third argument can come from another buffer. With `limit := cap(src)` and `dst := make([]int, n, limit)`, [`dst[limit]`](../tests/fail/capacity-source.gown) always fails the check. `dst[len(src)]` is valid when `len(src) < n`. The two buffers can grow independently.

A bound can make an index invalid even when it comes from another buffer. For a [four-element array](../tests/fail/offset-array.gown), `len(src) + 4` is at least four or wraps below zero. A [buffer with capacity four](../tests/fail/bound-limit.gown) also rejects `cap(src) + 4`. The compiler points to the failed access and the source of the bound.

Integer conversions preserve a bound when they preserve its value. Given `n uint32`, [`data := make([]byte, int(n))` followed by `data[n]`](../tests/fail/wide-size.gown) fails with `E104`. The same holds for [`data[uint32(len(data))]`](../tests/fail/narrow-end.gown). A successful conversion still gives the first invalid index. Unsigned arithmetic can wrap, so a later calculation on the converted value can require a runtime check.

Subtraction changes the first invalid index. For `data := make([]int, n - 1)`, [`data[n - 1]`](../tests/fail/reduced-size.gown) fails with `E104`. The last element is at `n - 2` if the buffer is nonempty. Requesting [length `n` with capacity `n - 1`](../tests/fail/reduced-capacity.gown) fails at `make` with `E105`.

The [allocation order example](../tests/fail/make-order.gown) requests length `n + 1` with capacity `n`. This fails with `E105` for every input. If `n` is a valid capacity, the length exceeds it or wraps below zero. The same rule rejects `make([]byte, cap(src) + 1, len(src))`. `make([]byte, len(src) + 1, cap(src))` can succeed when `src` has spare capacity.

Lengths and capacities are nonnegative. A request for [`len(src) + 5` elements with capacity `4`](../tests/fail/make-offset.gown) always fails. The compiler reports `E105` at `make` and points to the source bound. The same check applies to offsets above the element limit of `1152921504606846975`. A signed argument `n` can be negative, so `make([]int, n + 5, 4)` still works for `n = -1`.

The compiler rejects provably invalid indices, byte values and buffer dimensions. For example, `make([]int, 3, 2)` fails because the requested length exceeds capacity. The compiler preserves a known value at a branch or loop join only when the incoming paths agree. Dynamic access and allocation checks remain in the generated program. A failed runtime check traps.

```gown
package main

func extend(a []int) []int {
	return append(a, 2)
}

func main() {
	a := []int{40}
	v := a[:]
	println(len(v))
	b := extend(a)
	println(b[0] + b[1])
}
```

This prints **1** and **42**. The full view `v := a[:]` borrows `a` for reading through the last use of `v`. The call `extend(a)` then moves `a` into the function. `append(a, 2)` consumes the buffer and returns its new owner. To keep using the same name, write `a = append(a, 2)`.

- Assignment, value arguments and returns transfer buffer ownership. Read or update a moved variable only after fully initializing it again on every incoming path. Moving from a borrowed buffer is invalid.
- Pass `a` to an `&[]int` parameter for reading or `&mut a` to an `&mut []int` parameter for element updates. Only the owner can replace the buffer. A live view or element borrow blocks movement, growth and replacement, even with spare capacity.
- Use `a[i]` to read or write. Byte reads produce an integer. Byte stores and appends require a value from 0 through 255. A known violation fails compilation with `E105`. A dynamic violation traps at runtime. A byte cannot be borrowed as an `&int`. A full or partial view can bind a local, supply a shared argument or serve as a borrowed result.
- Normal scope exits release remaining storage in reverse declaration order. Transfers clear the old owner. Reassignment releases the previous allocation, and discarding an owned function result releases it immediately. Traps end the program without unwinding.

### Shared subranges

`data[lo:hi]` borrows the elements from `lo` up to but excluding `hi`. The source must be a named `[]int` or `[]byte` buffer or a reference to one. You can slice a named view again. The bounds can be `int` or `uint32` expressions. Gown evaluates them once, left to right.

| Form | Length | Capacity |
|---|---|---|
| `data[:]` | `len(data)` | `cap(data)` |
| `data[:hi]` | `hi` | `cap(data)` |
| `data[lo:]` | `len(data) - lo` | `cap(data) - lo` |
| `data[lo:hi]` | `hi - lo` | `cap(data) - lo` |

Require `0 <= lo <= hi <= len(data)`. Equal bounds yield an empty view, even at the end of the buffer. A bound that reaches into spare capacity fails. The compiler reports `E104` for provably invalid bounds and checks the remaining cases at run time.

```gown
package main

func tail(data &[]int) &[]int {
	return data[1:]
}

func main() {
	data := []int{9, 40, 2, 8}
	pair := tail(data[:3])
	println(pair[0] + pair[1])
	data[1]++
}
```

This prints **42**. The first element of `pair` is `data[1]`. The view keeps the original allocation borrowed through its last use, including through another function. A shared view blocks writes to the entire owner. Use `bytes.Clone` or `slices.Clone` for independent storage.

### Writable subranges

Use `&mut data[lo:hi]` to update a region of a buffer. The same endpoint rules apply as for a shared slice. You can borrow the owner or reborrow an existing exclusive reference. A shared view cannot grant exclusive access.

```gown
package main

import "slices"

func main() {
	data := []int{8, 3, 1, 9}
	slices.Sort(&mut data[1:3])
	part := &mut data[1:3]
	part[0] = 42
	println(data[1])
}
```

This prints **42**. Only the two middle elements participate in the sort. The named view `part` uses zero-based indices relative to its own start. Pass `part` directly to an exclusive parameter, or write `&mut part[1:]` to lend a smaller region.

A live exclusive slice blocks other access to its owner, including a second slice of a different interval. The owner becomes available after the last use on each path. Views can update elements. Only the owner can replace the buffer, transfer storage or grow it with `append`. Borrowed results remain read-only.

### Copying buffer elements

`copy(&mut dst, src)` returns the smaller of the two lengths as an `int`. For two buffers the element types must match, either `int` or `byte`. The call overwrites that many elements at the start of `dst`. It preserves the remaining elements, both lengths and both capacities. An empty input gives zero. The operation needs no allocation.

Use a separate owner for each input. Pass a shared view such as `src[:]` or `buf.Bytes()` directly. A destination that is already an exclusive reference needs no extra `&mut`. The compiler rejects a source that borrows the destination, even for an empty input. A declaration named `copy` takes precedence over the predeclared function.

```gown
package main

func main() {
	dst := []int{0, 0, 9}
	src := []int{5, 7}
	n := copy(&mut dst, src[:])
	println(n)
	println(dst[2])
}
```

This prints **2** and **9**. The third element keeps its old value.

A `[]byte` destination also accepts a `string` source. For example, `copy(&mut data, "λ猫")` copies up to five UTF-8 bytes. A four-byte destination receives `206, 187, 231, 140`. A copy can stop in the middle of a character. The trailing zero used for string storage stays outside the count. The source remains readable. You can also pass a string field, a shared string reference or a function that returns a string.

### Returning views and keeping a copy

A function may return `&[]byte` or `&[]int` from exactly one borrowed input. A borrowed record can lend a field directly, as in `func counts(p &Packet) &[]int { return p.Counts }`. Helpers and interface calls keep the result tied to the original argument. A borrowed interface result must come from its receiver alone. For example, `func view(a &[]int) &[]int { return a[:] }` lends a read-only view. The caller cannot change, replace or move the original until the last use of that view, including uses through another call. Returning a view of a local or a by-value parameter fails with `E205`.

Import `"bytes"` to use `bytes.Buffer`. Its zero value is empty. `b.Len()` counts bytes. `n, err := b.Write(data)` borrows a byte slice and `b.WriteString(s)` borrows a string or literal. Both append the input and return the byte count and a nil error on success. `b.WriteByte(v)` appends an integer from 0 through 255 and returns an error value. `b.Bytes()` borrows the contents. `b.Truncate(n)` retains the first `n` bytes and `b.Reset()` empties the buffer. Both keep the allocated space. Mutation requires exclusive access. Known invalid truncations and byte values fail compilation with `E104` and `E105` respectively. Unknown values are checked at runtime. Use `bytes.Clone` for an independent `[]byte`.

`b := bytes.NewBuffer(data)` takes ownership of a byte slice. `bytes.NewBufferString(text)` copies the borrowed text. `b.Read(&mut dst)` returns the count copied into the caller's buffer and an error. A nonempty read from a drained buffer returns `io.EOF`. A zero-length read returns zero and nil. Use `b.ReadByte()` for one integer byte and an error. Use `&mut b` where an `io.Reader` or `io.Writer` is expected.

`prefix := b.Next(n)` advances by up to `n` bytes and lends a read-only view of that prefix. Finish using it before the next mutation. A negative count fails with `E104` when known at compile time. `b.UnreadByte()` restores the last byte of a successful read once. A write, reset, truncation or empty read cancels this option.

`b.WriteRune(r)` returns the encoded width and an error. `r, width, err := b.ReadRune()` consumes one UTF-8 sequence. Empty input gives two zeroes and `io.EOF`. An invalid lead byte gives `utf8.RuneError` and width one. `b.UnreadRune()` can replay a successful rune read once. `b.UnreadByte()` after a rune read replays just its last byte.

`b.ReadBytes(delim)` returns an owned slice through the first matching byte. A missing delimiter returns the remaining data and `io.EOF`. `b.ReadString(delim)` consumes the same bytes and returns an owned string. Invalid UTF-8 or NUL produces an empty string and a text error. Use a delimiter from 0 through 255. `b.String()` copies unread text without consuming it. It requires NUL-free UTF-8. Known violations fail with `E105` and invalid dynamic input traps. For binary data use `b.Bytes()` or `b.ReadBytes(delim)`.

`n, err := b.ReadFrom(&mut src)` appends bytes until EOF, counts a final partial read and treats EOF as success. Each call to the reader receives at least `bytes.MinRead` (512) writable bytes. `b.WriteTo(&mut dst)` sends the unread data in a single call and keeps the unsent portion on failure. Both return a 64-bit `int` count and an error. Neither closes the other endpoint. The buffer and the endpoint require distinct exclusive access.

Use `errors.Is` with `io.ErrShortWrite`, `io.ErrShortBuffer`, `io.ErrUnexpectedEOF`, `io.ErrNoProgress`, `io.ErrClosedPipe` or `bytes.ErrTooLarge`. Each identifies one package error. A writer accepting a prefix without reporting an error causes `io.ErrShortWrite`. Invalid read and write counts produce errors. After 100 consecutive empty reads without an error, `ReadFrom` reports a stalled reader. Allocation failure still traps.

### Read-only byte and string readers

`r := bytes.NewReader(data)` and `s := strings.NewReader(text)` borrow the input through the last use of the reader. The input may be a named value, a shared view or a string literal. Readers have independent positions. You can read the same data through several readers. Moving or changing the input while a reader still needs it fails with `E201`. Bind each reader locally and pass `&mut r` to an `io.Reader` parameter. A reader cannot escape by value.

| Operation | Result |
|---|---|
| `r.Len()` | Unread byte count, zero past the end |
| `r.Read(&mut dst)` | Count and error. Advances by the count. A zero-length request always succeeds. |
| `r.ReadAt(&mut dst, offset)` | Count and error. Keeps the position. A negative offset returns an error. A short read or a start at or beyond the end returns `io.EOF`. |
| `r.Seek(offset, whence)` | New byte position and error. Use 0 for start, 1 for current position and 2 for end. The valid range is 0 through 2147483647, including positions past the input. Failure leaves the position unchanged. |
| `r.ReadByte()` and `r.UnreadByte()` | One integer byte and an error. The second operation backs up one byte when the position is positive. |
| `r.ReadRune()` and `r.UnreadRune()` | Code point, width and error. Replay the saved rune once. Reading in the middle of a multibyte encoding yields `utf8.RuneError` and width one. |

Use `&bytes.Reader` or `&strings.Reader` for `Len` and `ReadAt`. The other methods require an exclusive reference to the reader. Passing the reader through another interface or a scanner keeps the input borrowed.

### Byte operations

The [byte operations](../examples/bytes.gown) accept owners and views as shared inputs. The inputs can refer to the same storage. Comparisons and searches read them without allocating. Operations that produce an independent buffer allocate storage for the result.

- `bytes.Split(data, sep)` returns `[][]byte`. Each part owns its bytes. `SplitAfter` keeps the separator on the previous part. `SplitN(data, sep, n)` and `SplitAfterN` return at most `n` parts, keeping the unsplit tail in the last part. Zero returns no parts and a negative limit allows all matches. An empty separator splits at the tagged decoder's boundaries.
- `bytes.Fields(data)` splits on Unicode white space. `bytes.FieldsFunc(data, test)` calls a `func(int) bool` for each decoded code point. Both omit empty fields and return `[][]byte`.
- `bytes.Join(parts, sep)` reads a shared `[][]byte` and a shared `[]byte` separator. It returns an independent `[]byte`, including for a single part. Both byte and text joins check the combined length before allocating.

- `bytes.Repeat(data, count)` copies a borrowed buffer. `bytes.Replace(data, old, replacement, n)` applies the same limit as `strings.Replace`. An empty pattern follows `utf8.DecodeRune` boundaries. Both return independent buffers.
- Repeating a nonempty input requires a nonnegative count. An empty input produces an empty result for any repeat count. For both packages a known invalid result length fails with `E105`, including a product that would wrap. Known result lengths also feed `E104` index checks. Dynamic lengths are checked before allocation.
- `bytes.Map(f, data)` takes a `func(int) int` and a shared buffer. It calls `f` once for each decoded code point and drops negative results. It preserves zero and replaces surrogates and values above `utf8.MaxRune` with `utf8.RuneError`. Each call returns a new byte buffer.
- `bytes.ToUpper`, `bytes.ToLower`, `bytes.ToTitle` and `bytes.Title` borrow a byte sequence. They return independent buffers using the same case and word rules as their `strings` counterparts.
- `bytes.Equal(a, b)` returns whether the lengths and contents match.
- `bytes.EqualFold(a, b)` compares two shared byte sequences by simple Unicode folding. It decodes each side with `utf8.DecodeRune`, consuming each malformed byte individually. An invalid byte can match a literal replacement character.
- `bytes.Compare(a, b)` returns `-1`, `0` or `1` in unsigned lexicographic order. A shorter sequence sorts first when it matches the start of a longer one.
- `bytes.HasPrefix(data, part)` and `bytes.HasSuffix(data, part)` test the beginning and end. An empty `part` matches both.
- [`bytes.TrimSpace(data &[]byte) &[]byte`](../examples/trim-bytes.gown) removes leading and trailing Unicode white space from the returned view. Malformed UTF-8 and NUL are ordinary non-space bytes. The source stays unchanged. If `n` leading bytes were skipped, the view has capacity `cap(data)-n`. Finish using it before changing the source, or save an independent `bytes.Clone`. For a known byte literal the compiler checks the trimmed length and capacity. For example, trimming `[]byte{32, 255, 32}` leaves one byte, so reading index 1 fails with `E104`.
- `bytes.Index(data, part)` returns the first byte offset or `-1` on a miss. An empty `part` returns `0`. `bytes.Contains(data, part)` returns whether that offset is nonnegative.
- `bytes.LastIndex(data, part)` returns the last matching byte offset or `-1` on a miss. An empty pattern returns `len(data)`. In `[]byte{1, 1, 1}` the final match for `[]byte{1, 1}` starts at offset 1.
- `bytes.IndexRune(data, r)` finds a decoded code point. `bytes.IndexAny(data, chars)` and `LastIndexAny` take a borrowed string of candidates. `bytes.IndexFunc(data, test)` and `LastIndexFunc` take a `func(int) bool`. Each returns a byte offset or `-1`. Decoding errors match `utf8.RuneError`.
- `bytes.Runes(data)` returns an independently owned `[]int` of decoded code points.
- `bytes.TrimFunc(data, test)`, `TrimLeftFunc` and `TrimRightFunc` return read-only views. Keep the input alive and unchanged through the final use of the view. `bytes.Trim(data, cutset)`, `TrimLeft` and `TrimRight` accept a borrowed string of code points and return independent byte buffers.
- `bytes.Count(data, part)` counts non-overlapping byte matches. For an empty pattern the result is `utf8.RuneCount(data) + 1`. Each malformed byte contributes one boundary, including each byte of an encoded surrogate. For example, `[]byte{194, 128, 255}` contains one valid two-byte sequence and one invalid byte, so the empty pattern matches three times.

Call `buf.Reset()` after the last use of `data := buf.Bytes()`. Resetting before a later search through `data` fails with `E201`.

```gown
package main

import "bytes"

func peek(b &bytes.Buffer) &[]byte {
	return b.Bytes()
}

func main() {
	var b bytes.Buffer
	b.WriteString("ok")
	v := peek(b)
	saved := bytes.Clone(v)
	b.Reset()
	b.WriteString("x")
	println(len(saved))
	println(saved[0])
	println(len(b.Bytes()))
}
```

This prints `2`, `111` and `1`. The clone keeps the original two bytes. Moving `b.Reset()` before the clone fails with `E201` because `v` is still needed.

### Owned maps and comma-ok lookups

Declare an empty map with `var m map[K]V` or `m := make(map[K]V)`. The first insertion allocates storage. Keys can be strings, booleans, integers or floats. Both signed zeros denote the same key. A NaN never matches any key. Values can also be byte or integer buffers, owning records or growable [slices of owners](#collections-of-owners). Keep files, custom cleanup, fixed arrays, channels and nested maps outside the value type.

`m[key] = value` inserts or replaces an entry. `m[key] += delta`, `m[key]++` and `m[key]--` update a number, starting at zero when absent. A write consumes an owned string key even on replacement. Use `strings.Clone(key)` to keep the original. A literal key needs no transfer. Lookup, `delete(m, key)` and `maps.Take` borrow a string key. Use a literal or a named string for these reads. `len(m)` counts entries. Maps have no `cap` operation.

`v, ok := m[key]` distinguishes a stored zero from a missing key. A miss gives the value type's zero and `false`. Either result may be `_`. A scalar lookup copies the value. For an owner, `v := m[key]` borrows the stored value for reading. You cannot take its address or change the map while that borrow is live. Use `v, ok := maps.Take(&mut m, key)` to remove a value and receive ownership. A missing key leaves the map unchanged. `delete` releases a removed value.

Passing or assigning the whole map by value moves it. Borrow with `&map[K]V` or `&mut map[K]V`. A `range` loop visits keys in unspecified order. A single binding receives the key. A second binding receives its value. Scalars are copies and owners are shared borrows. The loop borrows the map until its last use. The [name counter](../examples/names.gown) reads keys from a file and groups owned byte buffers by name.

```gown
package main

import (
    "maps"
    "strings"
)

func main() {
    key := "job"
    var jobs map[string][]byte
    jobs[strings.Clone(key)] = []byte{42}
    data, ok := jobs[key]
    if ok { println(data[0]) }
    owned, found := maps.Take(&mut jobs, key)
    if found {
        owned[0] = 7
        jobs[key] = owned
    }
    for name, bytes := range jobs {
        println(name)
        println(bytes[0])
    }
}
```

Known keys, counts and entry lengths can prove bounds and arithmetic errors at compile time. A lookup whose key depends on input still has a runtime presence flag. `maps.Clone`, `maps.Copy`, `maps.Equal` and `maps.EqualFunc` accept `map[string]int` and `map[int]int`.

Import `"maps"` and use `saved := maps.Clone(m)` to copy a `map[string]int`. The call borrows `m` for reading. Both maps remain writable and changes to either leave the other unchanged. Cloning an empty map requires no allocation. The package requires `alloc` or `std`.

`maps.Equal(a, b)` borrows both maps for reading and returns a `bool`. Two maps are equal when they contain the same keys with the same values, regardless of insertion order. A missing key differs from a key with value zero. Passing the same map twice is valid.

`maps.EqualFunc(a, b, eq)` uses `eq func(int, int) bool` for matching keys. Different lengths fail immediately. For each key in `a`, a missing key in `b` returns `false` without invoking `eq` for that key. Otherwise the predicate receives the left value first and the right value second. The first false result ends the comparison. Both maps are borrowed for reading. The predicate runs synchronously and key order is unspecified.

`maps.Copy(&mut dst, src)` adds or replaces every entry from `src` in `dst`. Keys found only in `dst` keep their values. The function returns no result. It needs exclusive access to `dst` and shared access to `src`, so the two maps must be distinct.

For `map[int]int` and `map[string]int`, `maps.Collect(maps.All(src))` creates a separate map. `maps.Insert(&mut dst, maps.All(src))` overwrites matching keys while preserving other entries. These two operations currently require a direct `maps.All` source of the same map type. They preserve the same access rules as Clone and Copy.

`maps.DeleteFunc(&mut m, remove)` visits each entry once and deletes matches. Use a predicate of type `func(int, int) bool` with integer keys. For strings, pass a function declared as `func remove(key &string, value int) bool` or an equivalent noncapturing literal. The predicate borrows the key only for its call. A normal write during a `range` loop over the map still fails with `E201`.

```gown
package main

func add(counts &mut map[string]int) {
	counts["count"]++
}

func main() {
	m := make(map[string]int)
	m["count"] = 2
	add(&mut m)
	n, ok := m["count"]
	if ok {
		println(n)
	}
	m["count"] = 9
	println(len(m))
	m["other"] = 42
	delete(m, "count")
	missing, present := m["count"]
	if !present {
		println(missing)
	}
	println(m["other"])
}
```

This prints `3`, `1`, `0` and `42`. Replacing an existing value leaves the key count unchanged.

### Expressions and precedence

From highest to lowest binding strength, the compiler recognizes these forms.

1. **Primary forms** include decimal literals, names, `(expr)`, calls such as `f(x, y)`, and the restricted text literal. Fields, indexed elements, method calls, Boolean literals and composite literals are primary forms too. Prefix `*p` reads the value behind a reference. Use `&` or `&mut` on an addressable path.
2. **Unary operators** include negation `-`, bitwise complement `^`, Boolean inversion `!` and channel receive `<-`.
3. **Multiplication, division and remainder** share a level with shifts, AND and bit clear. The operators are `*`, `/`, `%`, `<<`, `>>`, `&` and `&^`.
4. **Addition and subtraction** share a level with OR and XOR. The operators are `+`, `-`, `|` and `^`.
5. **Comparisons** produce a Boolean. Integers support `==`, `!=`, `<`, `<=`, `>` and `>=`. Booleans support `==` and `!=`.
6. **Logical AND** uses `&&` between Booleans.
7. **Logical OR** uses `||` between Booleans.

Binary operators at the same level associate to the left. Operands are evaluated from left to right. `2 + 3 * 4` gives 14, `(2 + 3) * 4` gives 20, and `8 - 3 - 1` gives 4. Parentheses can group expressions. The parser limits recursive expression depth to 60, each operator chain to 128 and nested block depth to 40.

Unary `*` must be followed by a reference name. `*(p)`, `**p`, `&*p` and `&(x + 1)` are invalid. Unary plus remains unsupported.

In the [bit operations example](../examples/bits.gown), `1<<8 - 1` is 255. Prefix `^x` inverts each bit. Infix `&`, `|` and `^` compute AND, OR and XOR. `x &^ y` clears each bit of `x` selected by `y`. The expression `*p & mask` reads through a reference before masking the value. Prefix `&x` still borrows `x`.

A shift keeps the type of its left operand. The count may have a different integer type. `>>` propagates the sign bit for signed values and shifts in zeros for unsigned values. `<<` shifts in zeros. A nonconstant result keeps the low bits of its type. At or beyond the width, only a right shift of a negative signed value produces `-1`. Other such shifts produce zero. An unrepresentable constant left shift fails with `E106`. A [known negative count](../tests/fail/negative-shift.gown) fails with `E108` before code generation. A negative count detected only at runtime traps.

`&&` stops at the first false operand. `||` stops at the first true operand. Each evaluated operand runs once, from left to right. Comparisons bind more tightly than `&&`, and `&&` binds more tightly than `||`. Thus `a || b && c` means `a || (b && c)`.

```gown
package main

func startsWith(a &[]int, n int) bool {
    return len(a) > 0 && a[0] == n
}

func main() {
    var empty []int
    if !startsWith(empty, 42) || startsWith(empty, 1) {
        println(42)
    }
}
```

The first call skips the index because the buffer is empty. Negating its result gives `true`, so the second call is skipped too. The [full example](../examples/short-circuit.gown) also guards a remainder operation and a loop index. Both operands must be Boolean, and the compiler checks names, types, constant errors and ownership even on a potentially skipped path. If an operand can move an owner, reinitialize it before using it after the expression.

### Arguments and reborrowing

**For Go readers.** In Gown, `r := &a` creates a read-only reference. You can read `*r`, but `*r = 20` would trigger `E202`. To change `a`, borrow it with `p := &mut a` and write through `*p`.

```gown
package main

func read(x &int) int {
	return *x
}

func main() {
	a := 10
	r := &a
	println(*r)

	p := &mut a
	*p = 20
	println(read(p))
	println(read(a))
}
```

This example prints `10`, `20` and `20`. It uses an `&int` parameter to demonstrate borrowing. The call `read(p)` borrows through an existing mutable reference for reading. After the last use of `p`, `read(a)` automatically borrows the original. You can also spell that call `read(&a)`. For a calculation that only needs a number, prefer a value parameter as in `next(n int)`.

Suppose `n` is an integer, `r` a shared reference, and `p` a mutable reference. The examples below are independent. The parameter type determines what the call does.

- **Value, `x int`.** Pass `n`, `*r`, `*p`, `2 + n` or an integer-returning call. The function receives a copy. A bare reference cannot stand in for an integer.
- **Shared, `x &int`.** Pass `n` to borrow automatically, `&n` to borrow explicitly, or `r` or `p` to reborrow for reading. Neither a temporary like `n + 1` nor an explicitly mutable address like `&mut n` matches this parameter.
- **Mutable, `x &mut int`.** Pass `&mut n` or reborrow through `p`. Passing `n` or `r` gives `E203`. Explicit `&n` has the wrong borrow kind and gives `E102`.

A call computes its value arguments before its call-only borrows begin. This matters even when the borrowed argument comes first.

```gown
package main

func add(dst &mut int, delta int) {
	*dst = *dst + delta
}

func main() {
	n := 21
	add(&mut n, n)
	println(n)
}
```

The second argument captures 21 by value. Then `add` changes `n` to 42. If `delta` had type `&int` and the body read `*delta`, the same call would borrow `n` twice with conflicting permissions.

### Borrow lifetimes

In the [nested field example](../tests/pass/field-view.gown), `part := suffix(frame.Left)` and `tail := part[1:]` both borrow `frame.Left`. You can change `frame.Right` and `frame.Count` before reading `tail`. [Changing the lending field](../tests/fail/field-view-conflict.gown) or replacing the whole frame requires waiting until the last use of `tail`. Two ranges of the same buffer still share one owner.

Several shared borrows may coexist. While any of them is live, the original can be read but cannot be written or borrowed for mutation. A mutable borrow gives exclusive access through that reference. Until its last use, other paths cannot read or write the same location.

A local borrow lasts through the last reachable use on each path. A use on the next loop iteration keeps it live. A return ends that path. Compare these fragments after `n := 40`.

```text
Rejected · E201          Accepted · prints 40
v := &n                  v := &n
n++                      println(*v)
println(*v)              n++
```

The first fragment changes `n` while `v` will still be read. The second completes that read before changing `n`. Even a new borrow that will never be used must be legal at the moment it is created.

A call borrows its reference arguments together. Passing overlapping locations is valid for two shared reads. If either parameter is mutable, overlapping arguments conflict. The whole struct overlaps all its fields. Distinct fields or different literal indices are disjoint. A computed index may overlap any element. Passing the same mutable reference as both arguments does not bypass that rule. Passing it to two successive calls is allowed. Only a shared buffer view from a single borrowed input may cross a return. Nested references and rebinding remain unsupported.

### Multi-file packages and initialization

Pass a file to compile only that source as the entry package, or a directory to compile its immediate `.gown` files in filename order. The compiler skips names starting with a dot or underscore, names containing `@` and files ending in `_test.gown`. It rejects discovered symbolic links. Every source has its own package clause and import section. Constants, types, functions, methods and import names share one package scope. Identical imports in separate files share a binding. Within one file a repeated import is an error. A path must have one local name throughout a package.

Export a constant, function, type, field or method by capitalizing its name. Record fields that contain another record still require the child type to be declared first. Compile-time constants may refer to later constants. There are no mutable package variables.

Declare `func init() { ... }` to run setup before `main`. The compiler visits imports in first appearance order, completes dependencies first and initializes each reachable package once. Within one package, initialization functions run in filename order, then in declaration order. They cannot take parameters, return results, have a type parameter or be called by name. A directory and a file with the same stem are ambiguous as an import.

### Formatting and testing

Run `gown fmt FILE` or `gown fmt DIR` to format the selected files in place. A directory includes its `_test.gown` sources. The formatter validates the entire package first. A syntax error leaves every file untouched. Formatting uses tabs for indentation, LF line endings and at most one intervening blank line. It preserves literal spellings, comments, explicit semicolons and the positions of significant line breaks. Imports retain their order. `gown fmt DIR --check` lists files that would change, exits with status 1 when changes are needed and writes nothing.

Run `gown test DIR` to discover tests in `_test.gown` files. Passing a single file selects that file alone. Use `gown test -v -run TestWorker -timeout 5s examples/checks` to see one test by exact name with a per-test deadline. The longer forms `--run` and `--timeout` also work. The default is 30 seconds. Accept integral milliseconds or seconds from `1ms` to `3600s`. The limit applies to the native test process after compilation. Local module lookup, explicit mappings and `--tasks` work as for `run`.

```text
package checks

import "testing"

func TestAnswer(t &mut testing.T) {
    t.Check(6 * 7 == 42)
}
```

A test is a free function named `Test` or starting with `Test` followed by a character other than a lowercase letter. It has one exclusive `testing.T` parameter, no type parameters and no results. The [testing package](../src/testing/testing.gown) is available to ordinary programs and to the test command. It records the first failing call. Passing `t` to a detached task fails the ordinary lifetime checks.

| Call | Effect |
|---|---|
| `t.Check(ok)` | Record a failure when `ok` is false. |
| `t.Error(message)` | Print a string and record a failure. |
| `t.Fail()` | Record a failure without printing a message. |
| `t.Failed()` | Report whether an earlier call failed. |
| `line, column := t.Result()` | Read the first failure position in the package line table. Both values are zero on success. |

Each case runs in a fresh process with package initializers. A package's original `main` is checked and skipped. A failed check lets the body finish. The CLI reports the test name and original source location. A timed-out or trapped process fails that case and the next selected test can still run. An explicit package prints an `ok` or `FAIL` summary with a duration. The [verbose mode](cli.md#test-output) shows each case. Running `gown test` without a package also prints captured output and the overall result. An empty selection succeeds only after the entire package passes compilation. Test failures and compiler errors exit with status 1. Try `./target/debug/gown test examples/checks` for [channel and collection tests](../examples/checks/check_test.gown).

### Using a test context

`t.Context()` returns a context that stays active while the test and its deferred calls run. The test cancels it just before the first registered cleanup. Each call on the same state shares the cancellation signal. Each new test gets an independent signal.

```gown
package main

import "testing"

func main() {
	var t testing.T
	ctx := t.Context()
	t.Cleanup(func() {
		<-ctx.Done()
		if ctx.Err() != nil { println("ok") }
	})
}
```

The example prints `ok`. The first call creates the context, so use a mutable test state or an exclusive borrow of T or TB. A retained context remains usable after the test state is gone. Its Done channel is receive-only.

### Registering test cleanup

Call `t.Cleanup(fn)` on a mutable `testing.T` or `testing.TB` to register a function with no arguments and no results. Registrations belong to the test, so returning from a helper leaves them in place. They run in reverse order after the test's deferred calls, including when the test fails or skips.

```gown
package main

import "testing"

func register(t &mut testing.TB) {
	message := "ok"
	t.Cleanup(func() { println(message) })
}

func main() {
	var state testing.T
	register(&mut state)
	state.SkipNow()
}
```

The example prints `ok` as the state leaves scope. Named functions and function literals are supported. A callback can take ownership of a buffer and retain shared handles. It cannot retain a borrow of a local variable or of the test itself. Register the callback directly in the calling test or a helper.

### Formatting test messages

`t.Logf`, `t.Errorf`, `t.Fatalf` and `t.Skipf` format a string with the integer verbs of `fmt.Sprintf`. Logf records a message. Errorf also fails the test and continues. Fatalf fails and stops the test. Skipf records the reason and skips the rest of the test.

```gown
package main

import "testing"

func checkCount(t &mut testing.TB, n int) {
	t.Helper()
	t.Logf("count=%04d", n)
	if n < 0 { t.Fatalf("negative count %d", n) }
}

func main() {
	var state testing.T
	defer println("ok")
	checkCount(&mut state, 3)
	state.Skipf("input %d is optional", 3)
	println("unexpected")
}
```

This program prints `ok`. Run tests with `gown test -v` to see successful and skipped test logs. Separate integer arguments are packed in order. A single `values...` argument transfers its `[]int` buffer. Mixing an expanded slice with individual arguments is an error. Other argument types are outside this first port.

### Stopping a test

Use `t.FailNow()` to fail and return through the current test's helpers. `t.Fatal("message")` also records a message. Use `t.SkipNow()` or `t.Skip("reason")` when the test cannot run. An earlier failure still wins. `t.Skipped()` reports whether the state was marked skipped. The driver prints SKIP in verbose mode and continues to the next test.

```gown
package main

import "testing"

func requireInput(t &mut testing.TB, ready bool) {
	if !ready { t.Skip("no input") }
}

func main() {
	var state testing.T
	defer println("ok")
	requireInput(&mut state, false)
	println("unexpected")
}
```

Only `ok` is printed. Leaving a test runs deferred calls in reverse order and releases its owned values. Pass the same state through direct calls with `&mut testing.T` or `&mut testing.TB`. A helper that may stop a test must have no results. Fatal and Skip each take one string.

### Marking a test helper

Call `t.Helper()` inside a function that takes `&mut testing.T` or `&mut testing.TB` to report failures at its caller. If several marked functions call one another, the reported location is the nearest unmarked caller. Repeated calls are safe. A function stays marked for that test after it returns.

```gown
package main

import "testing"

func checkAnswer(t &mut testing.TB, answer int) {
	t.Helper()
	if answer != 42 { t.Fail() }
}

func main() {
	var state testing.T
	checkAnswer(&mut state, 0)
	line, _ := state.Result()
	println(line)
}
```

The program prints `12`, the line that called checkAnswer. A top-level test still reports its own failure if it calls Helper. Gown tracks direct calls that pass the state through an exclusive borrow. A test state cannot be shared with a detached worker.

### Adding test attributes

Use `t.Attr(key, value)` on a test or a borrowed `testing.TB` to attach a string pair to the current test. A verbose run writes `=== ATTR  TestTarget os macOS` for `t.Attr("os", "macOS")` in TestTarget. Consumers should treat attributes as unordered. A quiet run validates the strings without printing a valid attribute.

```gown
package main

import "testing"

func describe(t &mut testing.TB) {
	t.Attr("os", "macOS")
}

func main() {
	var t testing.T
	describe(&mut t)
	if !t.Failed() { println("ok") }
}
```

This program prints `ok`. A key containing Unicode whitespace or a value containing a carriage return or newline marks the test as failed. The error quotes the invalid text. A value can include spaces and tabs.

### Sharing test helpers

Use a shared `&testing.TB` parameter to inspect a test and `&mut testing.TB` to log a message or mark it as failed. Pass an existing test borrow directly. A helper can use `Name()`, `Log(message)`, `Error(message)`, `Fail()` and `Failed()`. Each message is one string.

```gown
package main

import "testing"

func inspect(t &mut testing.TB) {
	t.Log("checking")
	if t.Name() == "" { t.Fail() }
}

func main() {
	var state testing.T
	inspect(&mut state)
}
```

The program prints `checking` when Fail flushes the earlier log. The name is empty outside a test. Under `gown test`, Name returns the selected test name. Log prints immediately under `-v`. Otherwise it buffers output until failure and discards it on success. Error marks the test as failed and prints its message. Test helpers preserve the first failure position. Only the bundled test state implements this interface and a borrowed helper cannot escape into a worker.

### Detecting a test run

`testing.Testing()` reports whether `gown test` built the running program. Helpers in imported packages see the same result. `testing.Short()` follows `-short` and `testing.Verbose()` follows `-v`. Use `gown test -short -v examples/checks` to set both. Short mode lets each test choose how much work to do.

```gown
package main

import "testing"

func main() {
	testing.Init()
	if !testing.Testing() && !testing.Short() && !testing.Verbose() {
		println("ordinary")
	}
}
```

This program prints `ordinary` under `gown run`. The driver supplies the flags before execution. Repeating `testing.Init()` preserves them. Ordinary programs start with all three flags false. Gown does not yet collect coverage. `testing.CoverMode()` returns an empty string and `testing.Coverage()` returns zero. In `testing.CoverBlock`, the one-based lines `Line0` and `Line1` are uint32 values. The byte columns `Col0`, `Col1` and the statement count `Stmts` are uint16 values.

### Local modules

A [gown.mod](../examples/shop/gown.mod) in the entry directory or beside the entry file enables offline module lookup. An explicit `--package-root DIR` selects `DIR` and its own manifest instead. The loader does not search parent directories.

```text
module demo/shop
require vendor/price v2.3.4
```

A manifest has one `module PATH` and one `require PATH vX.Y.Z` per external package. Use one directive per line. Blank lines and `//` comments separated from arguments by whitespace are allowed. Module paths follow the import path rules below. No dependency download or version negotiation occurs.

- In the [sample project](../examples/shop/main.gown), `demo/shop/order` resolves to `order/` under the root. The two files share the [record](../examples/shop/order/cart.gown) and [method](../examples/shop/order/methods.gown). `vendor/price` selects the [pinned directory](../examples/shop/vendor/price@v2.3.4/gown.mod). Its own requirements, if any, must agree with the root pins.
- Use `--package` to override an unpinned dependency with a source file inside the module. A pin conflicts with an explicit mapping. `--package-version` may add an external pin or repeat the exact manifest version. A local path cannot be versioned. An external path needs an exact pin or explicit mapping.
- Run `./target/debug/gown run examples/shop`. Expect `10`, `20`, `21`, `30`, `31` and `42` on separate lines. Both import paths share one pricing package and run its initializer once.

### Local source packages

The [entry file](../examples/local/main.gown) imports `"demo/counter"` and gives `"demo/math"` the alias `m`. The [counter package](../examples/local/counter.gown) uses the same [math package](../examples/local/math.gown). Run this from the repository root after `make build`. It prints `42`.

```text
./target/debug/gown run examples/local/main.gown --package demo/counter=examples/local/counter.gown --package demo/math=examples/local/math.gown
```

For automatic lookup, run `./target/debug/gown run examples/local/discovery.gown --package-root examples/local`. The [example](../examples/local/discovery.gown) imports `"values"`, loads [values.gown](../examples/local/values.gown) and prints `42`. Its dependency `cmp` comes from the compiler.

- Use `--package-root DIR` once with `check`, `emit-llvm`, `emit-header`, `build` or `run`. Without a manifest, `"demo/math"` looks for `DIR/demo/math.gown` or the directory `DIR/demo/math`. Only reachable packages are discovered. Without this option or a manifest the CLI uses bundled packages and explicit mappings only. All resolution is offline.
- An unpinned repository import such as `"example.org/counter"` can use an offline checkout at `DIR/example.org/counter@go1.gown` or `DIR/example.org/counter@go1`. The exact `go1` label takes precedence over the plain checkout when the root has no manifest. Without that label the ordinary path wins. Similar labels, including `go1.0.1` and `GO1`, do not match. A repository path requires a slash and a dot in the first component. Plain local packages can still use short names. The loader leaves the sources and Git references unchanged.
- Repeat `--package PATH=FILE` to provide individual UTF-8 files relative to the working directory. These mappings take precedence over directory lookup. Neither mechanism can replace a bundled package.
- Import paths use slash-separated components containing ASCII letters, digits, `.`, `_` and `-`. Empty components, `.` and `..` are invalid. Discovered files must be regular files. The CLI rejects symbolic links below the selected directory.
- Each local file declares a package matching the last path component. Import names must be unique. Use distinct aliases when two dependencies share a short name.
- Uppercase function names are public. Each package has a private scope. Calls use the declared argument permissions, including borrows and borrowed results. The compiler checks every reachable package once and rejects import cycles with `E101`.
- Struct types, fields and methods whose names start with an uppercase letter are public. Declare methods and JSON decoders in the package that defines the type. Keep foreign function declarations in the entry file.
- A type belongs to its declaration. Importing it under another name preserves its identity. A second declaration with identical fields creates a different type. A public `@repr(C)` type retains its layout when borrowed by a foreign function.

Use `--package-version PATH=vX.Y.Z` with `--package-root DIR` to select an exact local version for the entire import graph. For example, `./target/debug/gown run examples/local/versioned.gown --package-root examples/local --package-version demo/pricing=v1.0.0` runs the [same entry file](../examples/local/versioned.gown) with [v1.0.0](../examples/local/demo/pricing@v1.0.0.gown) and prints `30`. Selecting [v1.1.0](../examples/local/demo/pricing@v1.1.0.gown) prints `36`. Both sources declare `package pricing`.

- Each component after `v` is a decimal integer without leading zeros, except `0` itself. Repeat the flag for different paths. Each path can have one version or one explicit source mapping.
- All imports of `PATH` use `DIR/PATH@vX.Y.Z.gown` or the directory `DIR/PATH@vX.Y.Z`. A missing version fails at the import even when an unversioned file exists. The compiler reads only reachable versions. It performs no downloads or version negotiation.
- The version selects local sources. Preserve their contents with the project for reproducible builds.

Pass an exported function defined in a mapped or bundled package directly as a callback. For example, `strings.Map(unicode.ToUpper, name)` uses a compiled function of type `func(int) int`. Private helpers, constants and compiler-only operations cannot supply function pointers. A mismatched callback reports the call and identifies the import. In the [callback example](../examples/local/callbacks.gown), `dispatch.Apply(20, 22, m.Add)` expects `func(int, int) int`. The [dispatch package](../examples/local/dispatch.gown) imports the same function as `numbers.Add`. Both uses refer to one function and print `42`. Private functions are unavailable outside their package. A callback must match every argument mode, integer width and result.

```text
./target/debug/gown run examples/local/callbacks.gown --package demo/dispatch=examples/local/dispatch.gown --package demo/math=examples/local/math.gown
```

In the [struct example](../examples/local/records.gown), `import t "demo/tickets"` makes the [library type](../examples/local/tickets.gown) available as `t.Ticket`. Construct a value with `first := t.Ticket{ID: 7, Label: "first"}`. Call `first.Use()` to update the private counter and `first.Count()` to read it. Passing `first` to `consume(ticket t.Ticket)` transfers ownership. A subsequent `first.Use()` fails with `E204`. The final owner runs the designated cleanup once.

```text
./target/debug/gown run examples/local/records.gown --package demo/tickets=examples/local/tickets.gown
```

The [generic caller](../examples/local/generic.gown) imports [values](../examples/local/values.gown) as `v`. In `v.Raise(&mut n, v.Max[int64](42, 7))`, the type of `n` selects the instance of `Raise`. The explicit `int64` argument selects the signed instance of `Max`. In `lo, _ := v.Bounds(word, 7)` both results have type `uint32`. Only the smaller one is bound. A call to `v.Max[bool](true, false)` fails with `E102` because its constraint only admits `int` and `uint32`.

```text
./target/debug/gown run examples/local/generic.gown --package demo/values=examples/local/values.gown
```

### Generic records and methods

A concrete record method can declare one scalar type parameter of its own. The receiver type and permission are fixed before the compiler checks the method argument. `func (b &Box) Pick[T int | uint32](x T) T { return x }` accepts both `b.Pick[int](42)` and `b.Pick(42)`. They select the same instance. The [complete example](../tests/pass/generic-method.gown) also forwards `T` from another method, borrows a field exclusively and passes a typed callback.

Use the same finite constraints as for generic functions. At least one ordinary argument or callback signature must mention the method parameter. A method on `Pair[A]` can introduce a distinct `B`. Interface methods have fixed signatures. The receiver is the only argument that receives an automatic exclusive borrow. Write `&mut` for other exclusive arguments unless passing an existing exclusive reference.

Declare one type parameter after the record name. Use the parameter in fields and methods. Each method binds the receiver's parameter in brackets. Supply a concrete argument when declaring a variable or writing a keyed literal. Each permitted body must type-check even if a caller only uses one argument.

```gown
package main

type Box[T int | []byte] struct {
    Value T
}

func (b &mut Box[T]) Set(v T) {
    b.Value = v
}

func main() {
    n := Box[int]{Value: 1}
    n.Set(42)
    var bytes Box[[]byte]
    data := []byte{7}
    bytes.Set(data)
    view := &bytes.Value
    println(n.Value)
    println(view[0])
}
```

Choose an explicit union or use the following finite sets for a record parameter. `copyable` covers the integer types. `comparable` also includes `string`. `owned` includes `string`, `[]byte` and `[]int`. `any` is the union of `copyable` and `owned`. `int64` names `int` and `uint8` names `byte`. Overlapping terms are an error. Existing scalar function constraints have their own domain. Generic records cannot carry `@drop` or `@repr(C)`.

For `Box[int]`, `Set` copies the argument. For `Box[[]byte]`, it takes ownership of the buffer and releases the previous field. A read-only receiver cannot write a field. A field borrow keeps the receiver alive until its last use. The [record example](../examples/generic-records.gown) also compares a `Pair[string]` and clones nested buffers.

The [queue package](../examples/local/demo/queue.gown) uses `Queue[T int | []byte]` with `Elems []T`. During growth, `old := slices.Exchange(&mut items, i, replacement)` moves the previous value out of an owner slice and stores a replacement. This operation also works on `[]int`. Pass an existing exclusive slice reference directly. Using an invalid index fails at compile time when provable, with a runtime bounds check otherwise. Run the [queue example](../examples/queue.gown) from the project root.

```text
./target/debug/gown run examples/queue.gown --package-root examples/local
```

### Packages and generic functions

Use `import "slices"` or a parenthesized group after the package clause. Run `gown list std` for the complete list of ordinary imports. The [standard library](standard-library.md) includes `encoding/base32`, `sort`, `math`, `math/bits`, `unicode/utf16`, `hash`, `hash/adler32`, `hash/crc32`, `hash/crc64`, `hash/fnv` and `io/ioutil`. Existing packages include `unicode`, `unicode/utf8`, `flag`, `mime`, `mime/multipart`, `encoding/asn1`, `encoding/pem`, `reflect`, `html/template` and `text/template`. `path/filepath` uses the host separators. `encoding/ascii85`, `encoding/base64` and `encoding/hex` operate on borrowed buffers. `html` escapes text and `net/url` converts query components. The test command also supplies `testing`. `sync` provides wait groups. `time` supplies durations and one-shot timers. `context` and `database/sql` support an offline driver. `net` provides TCP streams. `net/http` supports bounded HTTP/1.1 exchanges. `net/http/httptest` provides an in-process recorder. `io` supplies stream interfaces and copy functions. `bufio` scans lines. `fmt` wraps errors. `path` processes slash-separated names. `os` reads and writes files, `encoding/json` encodes and decodes structured data, and `errors` constructs, compares and inspects status values. `bytes` provides `Buffer` and `Clone`. `slices.Sort(&mut a)` sorts an owned `[]int`, `[]byte` or `[]string` in place. `slices.Clone(a)` and `maps.Clone(m)` borrow their sources and return independent copies. `cmp` provides the `cmp.Ordered` constraint and two integer comparison functions. The last component of the import path supplies its default name, except that `encoding/json/v2` declares `json`. Use `import list "slices"` to replace it with `list`. Names and paths must be unique within the file. The same alias applies to functions, types, constants and constraints. Local imports use explicit file mappings or one package directory. Exact local versions are supported. Remote resolution and version ranges remain proposed.

Import `"encoding/binary"` to access an unsigned integer at any byte offset. Select `binary.LittleEndian` for the least significant byte first or `binary.BigEndian` for the most significant byte first. With `import wire "encoding/binary"`, use `wire.BigEndian.Uint32(data)`. These selectors cannot be stored as values.

| Required initialized bytes | Shared read | Exclusive write | Consuming append |
|---|---|---|---|
| 2 | `Uint16` | `PutUint16` | `AppendUint16` |
| 4 | `Uint32` | `PutUint32` | `AppendUint32` |
| 8 | `Uint64` | `PutUint64` | `AppendUint64` |

The [packet example](../examples/packets.gown) reads and writes 16-, 32- and 64-bit fields at offsets 1, 3 and 7. All three widths accept unaligned views. A [reader](../examples/byte-order.gown) borrows the input and returns the specified unsigned type. With bytes `1, 2, 3, 4`, `Uint32` gives `67305985` in little-endian order and `16909060` in big-endian order. When the bytes are known, an invalid operation on the decoded result can fail [before execution](../tests/fail/binary-value.gown).

A [writer](../examples/write-word.gown) such as `binary.BigEndian.PutUint32(&mut data[1:5], 16909060)` changes just those four bytes to `1, 2, 3, 4`. An existing writable reference goes directly into the call. A reader or writer needs enough initialized bytes. Spare capacity does not count. A [known short view](../tests/fail/packet-short.gown) fails with `E104`. A dynamic short view traps before any store. Test `len(data) >= 8` before reading an untrusted 64-bit word.

An [append](../examples/append-word.gown) such as `data = binary.LittleEndian.AppendUint64(data, word)` consumes the owner and returns the grown buffer. The value must fit the requested unsigned width. An outstanding loan prevents the transfer. The call preserves earlier bytes and may reallocate. Excessive known lengths fail with `E105`.

For variable-length integers, `binary.PutUvarint(&mut buf, u)` and `binary.PutVarint(&mut buf, x)` write at the start of the initialized range and return the byte count. A 64-bit integer needs 1 to 10 bytes. `binary.MaxVarintLen16`, `binary.MaxVarintLen32` and `binary.MaxVarintLen64` are 3, 5 and 10. `AppendUvarint` and `AppendVarint` consume an owned prefix. `Uvarint` and `Varint` return the value and byte count. Zero count means incomplete input. A negative count reports overflow and its magnitude is the number of bytes inspected. `ReadUvarint` and `ReadVarint` take an exclusive `io.ByteReader` and return a value and an error. EOF before the first byte differs from an unexpected end after a continuation byte.

```gown
package main

import "encoding/binary"

func main() {
    data := binary.AppendUvarint([]byte{}, 300)
    value, n := binary.Uvarint(data)
    println(value)
    println(n)
}
```

This prints `300` and `2`. A [short destination](../tests/fail/varint-short.gown) reports `E104` when the initialized length is provably insufficient. A [moved prefix](../tests/fail/varint-moved.gown) cannot be read again. The [native tests](../tests/pass/go-varint.gown) include signed limits, overflow and truncated input.

Use `cmp.Compare(x, y)` to obtain `-1`, `0` or `1` when `x` is less than, equal to or greater than `y`. Use `cmp.Less(x, y)` for the Boolean test `x < y`. Both inputs must have the same integer type. The [comparison example](../examples/compare.gown) uses `order.Compare[uint32](4294967295, 4294967295)` and passes `order.Less` as a predicate. You can also pass `cmp.Compare` directly to `slices.SortFunc`.

Use `import "strings"` to search borrowed strings. The [string search example](../examples/string-search.gown) finds `"abc"` at byte offsets 2 and 7 in `"λabcλabc"`. Both arguments accept literals, owners or shared references. The functions compare UTF-8 bytes exactly. They perform no case folding or normalization.

[`strings.TrimSpace(text &string) &string`](../examples/trim-space.gown) returns a shared view without leading or trailing Unicode white space. It preserves the bytes between the first and last non-space characters. An empty or all-space input gives an empty view. For example, `v := strings.TrimSpace("  λ 猫  ")` gives `len(v) == 6`. Finish reading the view before replacing or moving its owner. Use `strings.Clone(v)` to keep an independent copy.

[Single-byte searches](../examples/index-byte.gown) accept the `int` returned by indexing. `strings.IndexByte(text &string, needle int) int` returns the first matching byte offset and `strings.LastIndexByte` returns the last. `bytes.IndexByte(data &[]byte, needle int) int` and `bytes.LastIndexByte` do the same for binary data. The offset is relative to the selected view. A miss gives `-1`, including on empty input. In `"λxλ"` the byte 187 occurs at offsets 1 and 4.

For `data := make([]byte, n)` and `unit := []byte{0}`, `bytes.Count(data, unit)` returns `n`, `bytes.Count(data, unit[:0])` returns `n + 1` and `bytes.LastIndexByte(data, 0)` returns `n - 1`. These identities include `n == 0`. The compiler rejects `data[bytes.Count(data, unit)]` even when a caller supplies `n`.

A fresh `make([]byte, n)` cannot contain a nonzero byte. For example, `bytes.IndexByte(data, 1)` on such a buffer always returns `-1`, even when `n` is unknown. With five zero bytes the last occurrence of two zero bytes starts at 3 and the non-overlapping count is 2.

For known bytes and a known needle, the compiler uses the exact result in index, slice and arithmetic checks. For example, `strings.IndexByte("abc", 120)` returns `-1`. Using this result as an index fails with `E104`. A saved offset stays unchanged after a write. For a byte literal, a new search can use the [updated value](../tests/fail/byte-edit-search.gown) at a known position. A write with an unknown value or index can require runtime checks.

Use a needle from 0 through 255. Known violations give `E105` at the argument. Other values are checked once at runtime before searching. A match can be inside a UTF-8 code point. Only string slicing requires a code point boundary.

`strings.Compare(a, b)` returns `-1`, `0` or `1` in unsigned UTF-8 byte order. If one input is a prefix of the other, the shorter string sorts first. For example, `strings.Compare("λabc", "λabcλabc")` returns `-1`. Passing the same owner twice returns `0`. The comparison takes two shared inputs and allocates nothing.

| Call | Result | Empty pattern |
|---|---|---|
| `strings.Index(s, part)` | First matching byte offset or `-1` | `0` |
| `strings.LastIndex(s, part)` | Last matching byte offset or `-1` | `len(s)` |
| `strings.Contains(s, part)` | Whether `part` occurs in `s` | `true` |
| `strings.Count(s, part)` | Number of non-overlapping matches | One plus the number of Unicode code points in `s` |
| `strings.HasPrefix(s, part)` | Whether `s` begins with `part` | `true` |
| `strings.HasSuffix(s, part)` | Whether `s` ends with `part` | `true` |

For `Index` and `LastIndex` in both packages, the compiler checks uses of the result when it knows both byte sequences. An empty pattern matches at the end in `strings.LastIndex("λ", "")`. Its result of 2 is a valid upper bound for a slice. Reading byte 2 fails with `E104`.

Even with unknown bytes, a pattern longer than the input cannot match. The compiler can also use `strings.LastIndex(s, "")` as `len(s)`. Using this offset to index `s` fails at compile time. The same rule applies to `bytes.LastIndex` with an empty byte view.

When both arguments are the same sequence, `Index` and `LastIndex` return zero, `Count` returns one and `Compare` returns zero. This holds for empty inputs too. The compiler uses these results even when the bytes are unknown. A full slice such as `s[:]` or `s[0:len(s)]` covers the same sequence as `s`. The compiler also checks matching subranges of a shared source. With `outer := s[1:5]`, the views `outer[1:3]` and `s[2:4]` both select bytes 2 and 3. Comparing them gives zero.

Known inputs also determine `Count` and `Compare` in both packages. For example, `strings.Compare("λ", "λ")` returns zero. Dividing by that result gives `E107` at compile time. A later change to either input leaves the saved result intact.

`strings.Count("aaaaa", "aa")` returns `2`. Each match consumes the entire pattern. The empty pattern also matches at both ends, so `strings.Count("λ猫", "")` returns `3` even though `len("λ猫")` is `5`. An empty string has one such boundary.

In `std`, [`strconv.ParseFloat(text, bitSize)`](../examples/decimal.gown) borrows a string or a substring and returns `(float64, error)`. Choose 32 or 64 for `bitSize`. A 32-bit parse rounds before widening. Decimal input accepts an optional sign, decimal point and exponent. The entire input must match. Special values include `NaN`, `Inf`, `Infinity` and signed infinities, ignoring ASCII case. Invalid syntax returns zero and an error. Decimal overflow returns a signed infinity and an error.

`strconv.FormatFloat(f, format, prec, bitSize)` accepts a `float64` and returns an owned string. Use byte values 101, 102 and 103 for `e`, `f` and `g` respectively. Use `-1` to select the shortest round-tripping digits, or 0 through 340 for an explicit precision. Invalid format, precision or width returns the empty string. In general mode with `prec = -1`, use scientific notation for decimal exponents below −4 or at least 6. For example, `strconv.FormatFloat(1.25, 103, -1, 64)` returns `"1.25"`. The [Go decimal vectors](../tests/pass/go-decimals.gown) exercise both success and failure.

Use `strconv.ParseInt(text, base, bits)` for `int64` and `strconv.ParseUint(text, base, bits)` for `uint64`. Both borrow text and return an error alongside the number. Base zero recognizes `0b`, `0o`, `0x`, a leading zero for octal and otherwise decimal. Prefix letters may be uppercase. Only base zero allows an underscore between digits or immediately after a base prefix. Explicit bases run from 2 through 36. Only the signed form accepts a sign. Width zero means 64 bits. Widths 1 through 64 select the range. Overflow returns the nearest endpoint at that width and `strconv.ErrRange`. Invalid text, bases and widths return zero and `strconv.ErrSyntax`, `strconv.ErrBase` or `strconv.ErrBitSize`. Match each cause with `errors.Is`, including through `fmt.Errorf` with `%w`.

`strconv.FormatInt(value, base)` and `strconv.FormatUint(value, base)` return an owned string in base 2 through 36 with lowercase digits. For an unsupported base they return the empty string, following Gown's invalid-format convention. `strconv.Itoa(value)` formats a decimal `int`. For example, `strconv.FormatInt(-42, 16)` yields `"-2a"` and `strconv.ParseUint("0b_101", 0, 8)` yields `5` and `nil`.

`strconv.ParseBool(text)` accepts `1`, `t`, `T`, `true`, `True` and `TRUE`, or `0`, `f`, `F`, `false`, `False` and `FALSE`. All other spellings return false and an error. `strconv.FormatBool(b)` returns lowercase text. `dst = strconv.AppendBool(dst, b)` consumes and returns the byte buffer. These operations are available in `alloc` and `std`.

Use `import "strconv"` and `n, err := strconv.Atoi(text)` to parse a decimal `int`. The [example](../examples/atoi.gown) reads `"+0042"` as `42` and prints the original string afterward. The parameter is `text &string`. A literal or borrowed string requires no copy. The operation is available in `alloc` and `std`.

The input must contain one or more ASCII digits after an optional `+` or `-`. Leading zeros are allowed. Invalid syntax, including surrounding whitespace, returns zero and `invalid decimal syntax`. A well-formed number outside the signed 64-bit range returns the nearest endpoint and `decimal integer out of range`. A successful call returns `nil` as the error. Check the error before using the number.

The [import example](../examples/imports.gown) uses aliases for `slices` and `cmp`. These operations on integer buffers also accept compatible views for shared parameters.

| Call | Result | Permission |
|---|---|---|
| `list.Index(a, x)` | First index of `x` or `-1` | Shared |
| `list.Min(a)` and `list.Max(a)` | Smallest and largest elements of a nonempty buffer | Shared |
| `list.MinFunc(a, cmp)` and `list.MaxFunc(a, cmp)` | First minimum or maximum under the comparator | Shared |
| `list.IndexFunc(a, test)` | First index for which `test` returns true, or `-1` | Shared |
| `list.ContainsFunc(a, test)` | Whether `test` returns true for any element | Shared |
| `list.BinarySearch(a, x)` | Insertion index and presence flag for sorted integers | Shared |
| `list.BinarySearchFunc(a, x, cmp)` | First insertion index and equivalence flag under `cmp` | Shared |
| `list.IsSortedFunc(a, cmp)` | Whether elements follow `cmp` | Shared |
| `list.SortFunc(&mut a, cmp)` | Sort in place under `cmp` | Exclusive |
| `list.SortStableFunc(&mut a, cmp)` | Sort in place and preserve the input order of equivalent elements | Exclusive |
| `list.Contains(a, x)` | Whether `x` occurs in `a` | Shared |
| `list.Compare(a, b)` | Lexicographic comparison yielding `-1`, `0` or `1` | Both shared |
| `list.Equal(a, b)` | Equal lengths and elements | Both shared |
| `list.CompareFunc(a, b, cmp)` | First nonzero comparator result, then length order on a tie | Both shared |
| `list.EqualFunc(a, b, eq)` | Equal lengths and all pairs satisfy `eq` | Both shared |
| `list.IsSorted(a)` | Whether elements are in nondecreasing order | Shared |
| `list.Reverse(&mut a)` | Reverse in place, with no result | Exclusive |

For [`31, 11, 33, 12, 21`](../examples/extrema.gown), `slices.Min` returns `11` and `slices.Max` returns `33`. A comparator that groups by tens makes `31` and `33` equivalent. Then `slices.MaxFunc` returns `31`, the first maximum. All four operations require a nonempty input. A known empty input fails with `E104`. When the length is unknown, check `len(a) > 0` before the call to avoid a runtime trap.

When the elements are known, the checker follows `slices.Index`, `slices.Min` and `slices.Max` through later expressions. For `x := []int{7, 1, 2}`, `slices.Index(x[1:], 7)` returns `-1`. Using this result as an index fails with `E104`, even if a later assignment puts `7` in the view. An empty input to `slices.IndexFunc` always gives `-1`.

`slices.Compare` orders the first unequal pair as signed integers. When the common prefix is equal, it compares lengths. With `b := a[1:5]`, the call `slices.Compare(b[1:3], a[2:4])` always returns zero. Dividing by that result fails at compile time, even if the elements of `a` come from a caller.

The [pairwise example](../examples/compare-func.gown) compares `7, 8, 9` with `7, 3, 4`. The first differing pair produces `29`, which `CompareFunc` returns unchanged. If the common prefix compares equal, the shorter input comes first and the result is `-1`, `0` or `1`. `EqualFunc` takes a `func(int, int) bool`. It rejects different lengths without calling the predicate and stops at the first false result. Either operation accepts the same buffer twice.

Supply a `func(int) bool` to search by condition. Both operations visit elements in order and stop at the first match. In the [predicate search example](../examples/predicate-search.gown), searching `8, 5, 5, 7` for a five visits only `8` and `5`. An empty buffer returns `-1` or `false` without calling the predicate.

Pass `cmp` as a synchronous `func(int, int) int`. A negative result places the first value before the second, zero treats them as equivalent and a positive result places the second first. Use a consistent ordering for sorting and searching. The [descending example](../examples/comparator.gown) sorts `3, -2, 7, 3` into `7, 3, 3, -2`. Searching for `3` returns `1, true`. Searching for `2` returns `3, false`. Finish reading views before sorting the owner again.

`list.Sort` and `list.SortFunc` take O(n log n) time in the worst case for constant-time comparisons. Both use constant extra space and can reorder ties. Use `list.SortStableFunc(&mut a, cmp)` when ties must retain their original order. In the [stable sort example](../examples/stable-sort.gown), the comparator uses the tens digit as the group key. The input `21, 11, 23, 13, 22, 12` becomes `11, 13, 12, 21, 23, 22`. Within each group the units digits stay in the order `1, 3, 2`.

The insertion position may be past the last element. With `data := []int{-1, 0, 0, 7}`, searching for `0` returns `1, true`. Searching for `8` returns `4, false`. An access at `data[4]` fails with `E104`, including when the index comes from the second search. Appending `8` first makes that position valid.

Use `i, found := list.BinarySearch(a, x)` on a buffer or view sorted in nondecreasing order. It returns the first index whose element is at least `x`, or `len(a)` when all elements are smaller. The flag is true for an exact match. Use `i, _ := list.BinarySearch(a, x)` for the insertion index alone. For an empty input the result is `0, false`. The [search example](../examples/binary-search.gown) finds the first of three equal elements and inserts no data.

```gown
package main

import list "slices"

func main() {
	values := []int{3, 2, 1}
	list.Reverse(&mut values)
	println(list.Index(values, 3))
}
```

```gown
package main

import (
	"cmp"
	"slices"
)

func Min[T cmp.Ordered](a, b T) T {
	if a < b { return a }
	return b
}

func Identity[T any](v T) T {
	return v
}

func main() {
	a := []int{7, 2, 5}
	b := slices.Clone(a)
	slices.Sort(&mut b)
	if Identity(true) {
		println(Min[int](a[0], b[0]))
		println(Min(a[0], b[1]))
		println(Identity(a[0]))
	}
}
```

The result is **2**, **5** and **7**. A generic function takes one type parameter. At least one input must use `T` directly, through a borrow or in a callback signature. Fixed inputs of type `int`, `int64`, `uint32` or `bool` can appear anywhere, by value or by borrow. Each result may use `T`, `int`, `int64`, `uint32` or `bool`. A function may also omit its results. The current scalar domain for both `any` and `comparable` includes `int`, `uint32` and `bool`. `cmp.Ordered` covers `int` and `uint32`. Supply the type explicitly with `Min[int]` or infer it from the first direct `T`, `&T` or `&mut T` input. The compiler checks one body per permitted scalar type. Imported generic functions retain the same constraints and argument modes. A method may use the type parameter of its generic receiver. It cannot declare additional type parameters.

When no direct input uses `T`, the compiler matches the callbacks against each allowed type. Exactly one type must fit all of them. In the [inference example](../examples/callback-inference.gown), `Load(Ready)` selects `bool` from the result of `Ready`. In `Map(Keep, Word)`, the generic function `Keep` accepts several types and `Word` selects `uint32`. If several types still match, write `Apply[int](Keep)` or `Apply(Keep[int])`. A conflict or an ambiguous choice fails with `E102`.

Use the enclosing type parameter in callback signatures such as `func(T) T` or `func(T, T) bool`. A callback input or result may become `bool`. In the [Boolean example](../examples/boolean-callbacks.gown), `apply(flip, true)` selects `func(bool) bool`. A [forwarded function accepting an integer](../tests/fail/generic-callback-input.gown) fails with `E102` at the callback argument. In `WithDefault[T any](read func() T, fallback T, ok bool) T` the value of `fallback` determines `T`. See the [transformation example](../examples/generic-transform.gown).

A generic function can accept a fixed callback before or after a scalar parameter. In `Choose[T any](test func(int) bool, n int, a, b T) T` the argument for `a` determines `T`. The [predicate example](../examples/generic-predicate.gown) evaluates three calls from left to right, forwards a predicate for an unsigned choice and passes a function literal for a Boolean choice. Each callback must match its declared signature.

A named type argument must be the enclosing function’s type parameter. In the [forwarding example](../examples/generic-forward.gown), `Take[T]` calls `Replace[T](dst, zero)`. Each instance passes its concrete type to `Replace`, which may use a different parameter name. The [imported example](../examples/local/generic.gown) calls `v.At[Item](index, a, b)`. Every member of the caller’s constraint must satisfy the callee’s constraint. A noncapturing function literal has its own scope and cannot refer to the enclosing type parameter.

For `Choose[T any](right bool, a, b T) T`, the call `Choose(false, -7, 42)` selects `Choose[int]` from `-7`. The [input example](../examples/generic-inputs.gown) also infers `uint32` from a borrowed array element after a Boolean input. Arguments and indices run once in source order.

Inside a generic function, `var empty T` gives each instance its zero value, either `0` or `false`. Use `var saved T = value` to check an initializer against that instance, or `saved := value` to infer the local type. These rules also apply inside branches and loops. The [Take example](../examples/generic-locals.gown) saves a scalar, clears the caller’s slot and returns the saved value.

```library
package main

func Take[Item any](slot &mut Item) Item {
    var saved Item = *slot
    var empty Item
    *slot = empty
    return saved
}
```

The [multiple result example](../examples/generic-results.gown) declares `Bounds[T int | uint32](a, b T) (low, high T)` and `Replace[T comparable](slot &mut T, value T) (T, bool)`. Use `old, changed := Replace(&mut word, 7)` to save the previous value and check whether it changed. The type of `word` determines the type of `old`. The second result is always Boolean.

Use an explicit type set to restrict a parameter to one or more scalar types. For example, `T int | uint32` permits the two integer widths, and `T bool` permits only Booleans. `int64` names the same type as `int`. Listing both in one set gives `E102` with both locations. Use a named constraint such as `cmp.Ordered` on its own. The `|` token separates constraint terms only.

The compiler checks every member even if the program never calls that instance. For example, `T int | bool` permits equality but an ordering comparison fails when checking the Boolean instance. The [type set example](../examples/type-sets.gown) prints `42`, `4294967295` and `1`.

```gown
package main

func Raise[T int | uint32](dst &mut T, value T) {
	if *dst < value { *dst = value }
}

func Same[T bool | uint32](x, y &T) bool {
	return *x == *y
}

func main() {
	n := -1
	Raise[int64](&mut n, 42)
	println(n)
	var word uint32 = 2147483648
	Raise(&mut word, 4294967295)
	if Same(word, word) { println(word) }
	ok := true
	if Same(ok, ok) { println(1) }
}
```

An input of type `&T` or `&mut T` can determine the type without reading or copying the owner. Index expressions run once. The [full example](../examples/generic-borrows.gown) uses shared borrows for equality and exclusive borrows for swapping. The ordinary alias rules reject `Swap(&mut a, &mut a)`.

```gown
package main

func Swap[T any](a, b &mut T) {
	*a, *b = *b, *a
}

func main() {
	a := 19
	b := 42
	Swap(&mut a, &mut b)
	println(a)
}
```

Write `a, b = b, a` to swap integers or Booleans. Multiple assignment evaluates the destination paths first, then all right-hand values, then stores in order. Both sides must have the same length. A short declaration can bind the results of a call or the value and presence flag of a map lookup. `append(a, 7, 2, 5)` accepts one or more integer elements. For a named owner the element expressions run before ownership transfers.

### Diagnostics and API documentation

Use `gown check DIR --diagnostics json` for one machine-readable compiler diagnostic on standard error. The command exits with status 1 on failure. The same option works with `doc`, `emit-header`, `emit-llvm`, `build`, `run` and test compilation. Default output is text. The compiler highlights one location and may include related locations and a suggested repair.

```text
gown doc examples/native
gown doc examples/convert/config
gown emit-llvm examples/counter.gown --debug
gown build examples/counter.gown --debug -o counter-debug
```

`gown doc FILE|DIR` checks the package before printing its public API. It infers whether the source is a library. It lists exported constants by name, visible fields, interfaces, methods, signatures, adjacent line comments and C exports. It omits private declarations and function bodies. Each parameter shows its permission. A returned view names the input it borrows. A value parameter follows the normal copy or move rules.

Use `--debug` with `emit-llvm`, `build` or `run` for source line tables in the entry package. Debug builds use O0. Regular builds use O2. The line tables cover user functions, including calls across files in the package. Dependency source lines, runtime internals and local variable displays are outside this first implementation.

### Scoped raw access

Inside `unsafe { ... }`, immediately dereference `unsafe.Pointer(&word)` to read an owned integer variable. Use `&mut` for a write. The reserved word `unsafe` needs no import. The pointee keeps the variable's exact integer type.

```go
var word uint32 = 41
unsafe {
    // The word is live and no other access overlaps the update.
    *unsafe.Pointer(&mut word)++
    println(*unsafe.Pointer(&word))
}
```

This prints `42`. Each raw access must refer to live, aligned storage of the declared type. The compiler derives the address from that owner and checks read and write permissions, conflicting uses and moves. A pointer can also serve as a direct argument to a matching synchronous C import. It cannot be saved, deferred or returned. A nested function needs its own block. Ordinary references such as `p := &word` remain available outside the block. See [the complete example](../tests/pass/raw-word.gown) and [the rejected access](../tests/fail/raw-outside.gown).

### Raw byte offsets

Use `unsafe.Add(unsafe.Pointer(&mut words), 4)` to select the second `uint32` of a fixed integer array. A zero offset selects the first element. A scalar has only offset zero. An array can be local or borrowed. A shared array only permits reads. Use an ordinary index when the offset depends on a runtime value.

```go
words := [3]uint32{40, 1, 2}
unsafe {
    *unsafe.Add(unsafe.Pointer(&mut words), 4) = 42
    println(*unsafe.Add(unsafe.Pointer(&words), 4))
}
```

The offset is a nonnegative byte literal. The selected element must be aligned and entirely inside the original storage. For [a synchronous native call](../tests/platform/raw_words.gown), match the declared integer type and mode. The C implementation must return before the borrow ends and may neither retain nor release the address. Gown rejects null pointers, misaligned offsets, access beyond the last element and conflicting arguments before emission.

### Native layout queries

The compiler resolves `unsafe.Sizeof(x)`, `unsafe.Alignof(x)` and `unsafe.Offsetof(x.Field)` to a byte count of type `int`. These queries inspect a declared type without reading its value. They require no import or `unsafe` block. Size includes trailing padding and alignment is the required address multiple. An offset starts at the containing record. Use an integer, a fixed integer array, a native record or one direct native field. An offset requires a field. Expressions with side effects are outside this syntax.

```go
@repr(C)
type Header struct { Tag uint8; Code uint32 }

@repr(C)
type Frame struct { Ready uint8; Head Header; Tail uint16 }
```

For `var frame Frame`, `unsafe.Sizeof(frame)` is 16 and `unsafe.Alignof(frame)` is 4 on the desktop targets. The nested `Head` starts at byte 4 and occupies 8 bytes. The final `Tail` starts at byte 12. See the [working example](../tests/pass/native-layout.gown). Private records, recursive values, empty native records and explicit padding or alignment directives have no supported layout.

### Libraries and C calls

Pass `--lib` to `check`, `emit-llvm` or `emit-header` for a named package without a `main` entry point. In an `extern "C"` block, declare functions without bodies. Use `export "C"` on a function definition to expose its name to a C linker. C parameters accept integer and Boolean values, integer borrows, borrowed fixed integer arrays, borrows of explicitly laid out structs and synchronous callbacks. The result can be one integer, one `bool` or absent. Match `int` with `int64_t`, `uint32` with `uint32_t`, `bool` with `_Bool` and an absent result with `void`. The caller is responsible for matching the linked implementation and signature. Runtime symbols are reserved.

Run `gown emit-header FILE --lib` to write checked declarations to standard output. Use the same source, package mappings and profile as `emit-llvm`. The compiler validates the entire program first, including move, borrow and callback lifetimes. A rejected program prints diagnostics to standard error and writes no header.

The [native example](../examples/native/native.gown) and its [C caller](../examples/native/caller.c) use the following commands from the project root with `gown` on the path. Create the output directory first. Use a fresh directory because shell redirection truncates existing files before compilation begins.

```text
mkdir -p target/native
gown emit-header examples/native --lib --allocator external > target/native/native.h
gown emit-llvm examples/native --lib --allocator external > target/native/native.ll
clang -I target/native examples/native/caller.c target/native/native.ll -o target/native/demo
target/native/demo
```

| Gown declaration | Generated C declaration |
|---|---|
| `int`, `int64`, `uint32` | `int64_t`, `int64_t`, `uint32_t`. Other integer widths use the corresponding fixed-width type. Use pointers below 32 bits. |
| `&T`, `&mut T` | `const T *` for reads and `T *` for exclusive access through the call. |
| `&[3]uint32` | `const uint32_t (*p)[3]`, a pointer to the whole array. |
| `func(int64) int64` | `int64_t (*p)(int64_t)`, valid only during the call. |
| `@repr(C)` record | A named, unpacked struct. Each member has a `field_` prefix. Use the generated tag from the matching build. |

Append `--allocator external` to both commands to include the three allocator declarations and use one allocator family. A failed resize must preserve the old allocation for the caller. Buffer `append` consumes that owner and releases it once before trapping on failed growth. A failure to acquire initial storage releases nothing. This path does not unwind other owners. Never retain a borrowed pointer or callback after return. Supply initialized, non-null, aligned storage. Prevent aliasing during an exclusive call. The compiler checks Gown callers. The C implementation must meet these obligations. By-value records stay unsupported.

Pass Boolean values directly. For example, `export "C" func ready(enabled bool, count uint32) bool { return enabled && count != 0 }` matches `_Bool ready(_Bool enabled, uint32_t count)`. A [Boolean pointer parameter](../tests/fail/abi-bool-borrow.gown) fails with `E301`. Use a borrowed `uint32` for a writable status word.

For an integer type `T`, a shared `&T` corresponds to `const T *` in C and an exclusive `&mut T` to `T *`, using the matching C integer type. Pass a local as `host_copy(n, &mut copy)` or forward a compatible reference directly. The two arguments must refer to disjoint storage. C must provide initialized, aligned, non-null storage, respect the borrow mode and keep no pointer after the call. Gown checks Gown code. The C implementation must honor these obligations.

Pass a [fixed array](../tests/platform/arrays.gown) by reference with a positive length. Match `src &[3]uint32` with `const uint32_t (*src)[3]` and `dst &mut [2]int64` with `int64_t (*dst)[2]`. Each pointer covers the entire initialized array. A live loan of one element prevents an exclusive call on the array. C declarations cannot pass arrays by value or return them.

Place `@repr(C)` before `type` on the same line or the preceding line to share a struct layout with C. Use at least one field. Each field is an integer or an earlier `@repr(C)` record. Fields stay in declaration order. The target C ABI determines alignment and padding. Match `uint32` to `uint32_t` and both signed spellings to `int64_t`. Borrow the entire struct with `&Pair` or `&mut Pair`. A whole-struct write conflicts with a live borrow of any field. C cannot take a Gown struct by value or return one.

```library
package pairs

@repr(C)
type Pair struct {
	first, second int64
}

export "C" func pair_sum(p &Pair) int {
	return p.first + p.second
}
```

The [mixed-width example](../examples/mixed-fields.gown) prints `-7`, `0`, `1` and `0`. On the tested arm64 host, `Flags`, `Delta` and `Count` start at byte offsets 0, 8 and 16. The struct occupies 24 bytes including tail padding. A struct of three `uint32` fields occupies 12 bytes and needs four-byte alignment.

```gown
package main

@repr(C)
type Packet struct {
	Flags uint32
	Delta int64
	Count uint32
}

func (p &mut Packet) Tick() {
	p.Flags++
	p.Count++
}

func main() {
	p := Packet{Flags: 4294967295, Delta: -7}
	snapshot := p
	r := &p.Delta
	p.Flags++
	println(*r)
	println(p.Flags)
	snapshot.Tick()
	println(snapshot.Count)
	println(p.Count)
}
```

A scalar callback accepts zero through eight arguments. Each argument can independently use `int`, `int64`, `uint32` or `bool`. A scalar callback can return one integer, one `bool` or no value. Gown also supports [text mapping](#expanding-text-with-a-callback), [byte mapping](#replacing-regular-expression-matches) and the named [directory visitor](#walking-a-directory-tree) for synchronous calls with borrowed inputs.

In the [predicate example](../examples/predicates.gown), `pick(n int, test func(int) bool)` calls `test(n)` in a condition. `forward(-7, negative)` returns `-7` and `forward(3, negative)` returns `0`. A named function, a matching generic instance or a noncapturing literal can supply the predicate. An integer result cannot stand in for `bool`.

Callbacks in `extern "C"` and `export "C"` signatures return one integer, one `bool` or no value. For `f func(bool, uint32, bool, int64) int64` use `int64_t (*f)(_Bool, uint32_t, _Bool, int64_t)`. For `test func(uint32, int64) bool` use `_Bool (*test)(uint32_t, int64_t)`. A [forwarded integer result](../tests/fail/abi-predicate-result.gown) fails with `E102`. The C declaration for `f func(int) int` is `int64_t (*f)(int64_t)`. For `f func(int, uint32) int`, use `int64_t (*f)(int64_t, uint32_t)`. Pass a named function, a noncapturing literal or a callback parameter of exactly the same signature. Call it synchronously or forward it to a matching parameter. A callback parameter cannot be stored, borrowed or sent to a detached task. Foreign code must supply a valid non-null function pointer and must not retain it or unwind through a Gown frame.

```gown
package main

func twice(n int, f func(int) int) int {
	return f(f(n))
}

func increment(x int) int {
	return x + 1
}

func main() {
	println(twice(40, increment))
	println(twice(3, func(x int) int { return x * x }))
}
```

This prints `42` and `81`. The second call squares its input twice.

To choose an instance explicitly, pass `add[uint32]` or `order.Less[int64]` without a trailing argument list. The [explicit callback example](../examples/explicit-callbacks.gown) prints `42` and `1`. A [wrong width](../tests/fail/explicit-callback.gown) fails even if another instance would fit. The selected function must match all inputs, borrowing modes and results. You can also forward a type parameter with `f[T]` inside a generic body. A specialized function requires a call or a matching callback parameter.

Pass a scalar generic function by name when one of its instances matches the entire callback signature. In the [generic callback example](../examples/generic-callbacks.gown), `run(Add, Show)` chooses `int` and `words(Add, Show)` chooses `uint32`. The same rule applies to an imported function such as `v.Max`. A borrowed parameter cannot satisfy a value parameter. If the constraint excludes the required type, `E102` identifies the callback argument and points to the constraint or import.

The [event callback example](../examples/callback-events.gown) reads a value from `func() uint32`, sends it to `func(uint32)` and calls `func()` to signal completion. It prints `4294967295` and `done`. Use a call with no result as a statement. Assigning its result fails with `E102`. The program entry point `main` cannot serve as a callback.

In the [callback example](../examples/multi-callbacks.gown), `sequence` takes `f func(int, int, int, int) int`. Four successive increments supply the digits of `1234`. The counter finishes at `4`. The same program passes a named function to `total(f func(uint32, int, uint32) int)` and prints `42`. The eight-argument call `sequence8(digits)` prints `12345678` and a final count of `8`. A [ninth parameter](../tests/fail/callback-ninth.gown) fails at its declaration with `E002`.

When a forwarded signature has a different width, `E102` reports the first mismatched input by position. In the [eighth-input example](../tests/fail/callback-eighth.gown) the receiver expects `uint32` but the supplied callback takes `int`. The note points back to its declaration.

The [binary callback example](../examples/binary-callbacks.gown) prints `42` twice. Gown evaluates each argument once from left to right. A forwarded callback must match the expected parameter count, argument order, widths and result type.

```gown
package main

func apply(f func(int, int) int, a, b int) int {
	return f(a, b)
}

func subtract(x, y int) int {
	return x - y
}

func forward(f func(int, int) int) int {
	return apply(f, 50, 8)
}

func main() {
	println(forward(subtract))
	println(apply(func(x, y int) int { return x * y }, 6, 7))
}
```

```library
package bridge

extern "C" {
	func host_double(value int) int
	func host_copy(src &int, dst &mut int)
}

export "C" func copy_value(src &int, dst &mut int) {
	host_copy(src, dst)
}

export "C" func twice(n int) int {
	return host_double(n)
}
```

`check`, `emit-llvm` and `emit-header` also accept build options after the filename. The release hosts are Windows, Linux and macOS. The host defaults to `std`. The optional `--target thumbv7em-none-eabi` selects the Cortex-M4 layout and defaults to `core`. This target requires `core`. All targets keep Gown `int` at 64 bits.

- `--profile core` excludes owned strings, maps, buffers, arbitrary C imports and console output. `--profile alloc` enables owned strings, maps, buffer operations and the bundled `bytes`, `encoding/binary`, `encoding/json`, `io`, `bufio`, `slices`, `strconv` and `strings` packages. `--profile std` adds console output, host file reads and C imports.
- `--tasks pool` shares worker threads and preserves a task's stack across blocked operations. `build` and `run` use it by default. `GOWN_WORKERS` selects 1 to 64 ordinary workers (default 2). Tasks that may call foreign functions or perform file or console I/O use up to two separate workers. `--tasks native` creates a thread per launch. Standalone `emit-llvm` uses native mode by default. To link explicit pooled IR containing `gown_task_submit`, include the [scheduler source](../compiler/gownc/src/llvm/scheduler/runtime.c) and pass `-pthread` on Unix.
- `--allocator system` uses the host C allocator. `--allocator external` selects the `gown_alloc_zeroed`, `gown_resize` and `gown_release` hooks for buffer storage. Link these functions yourself. The `core` profile rejects external allocation.
- `build` and `run` produce host executables. The default output is `build/<stem>.exe` on Windows and `build/<stem>` on Linux and macOS. A path given with `-o` is used exactly as supplied. Use `emit-llvm` and Clang for libraries, custom link inputs and cross-compilation.

### Complete grammar

This EBNF describes the token stream after semicolon insertion. Quotation marks denote literal tokens. Brackets mean optional, braces mean repetition, and a vertical bar separates alternatives. `Name`, `Decimal` and `Text` follow the lexical rules above. The grammar keeps parsing separate from the checks below it.

```ebnf
File       = "package" Name ";" { Import ";" }
             { ( Constant | Record | Interface | Function | External ) ";" } .
Constant   = "const" ( Name "=" Expr | "(" [ ConstSpec { ";" ConstSpec } [ ";" ] ] ")" ) .
ConstSpec  = ( Name | "_" ) [ "=" Expr ] .
Import     = "import" ( Package | "(" [ Package { ";" Package } [ ";" ] ] ")" ) .
Package    = [ Name ] Text .
External   = "extern" Text "{" [ Prototype { ";" Prototype } [ ";" ] ] "}" .
Prototype  = "func" Name Signature .
Interface  = "type" Name "interface" "{" Method { ";" Method } [ ";" ] "}" .
Method     = [ "mut" ] Name Signature .
Signature  = "(" [ Group { "," Group } ] ")" [ Type | "&" ( Buffer | "string" ) | Results ] .
Results    = "(" Type "," Type { "," Type } ")"
           | "(" ResultDecl { "," ResultDecl } ")" .
ResultDecl = Names Type .
Record     = [ Annotation [ ";" ] ] "type" Name [ "[" Name Domain "]" ] "struct" "{" [ Fields { ";" Fields } [ ";" ] ] "}" .
Annotation = "@" ( "repr" "(" "C" ")" | "drop" "(" Name ")" ) .
Fields     = Names ( ( Integer | "string" ) [ Tag ] | Buffer | Name | Name "." "File" ) | Name [ Tag ] .
Domain     = Term { "|" Term } .
Term       = Concrete | "copyable" | "comparable" | "owned" | "any" .
Concrete   = Integer | "string" | "[" "]" ( "byte" | "uint8" | Signed ) .
RecordName = Name [ "." Name ] [ "[" ( Concrete | Name ) "]" ] .
Tag        = "`" "json" ":" Text "`" .
Names      = Name { "," Name } .
Function   = [ "export" Text ] "func" [ "(" Name Mode Type ")" ] Name
             [ "[" Name Constraint "]" ] Signature Block .
Constraint = Name [ "." Name ] | Scalar { "|" Scalar } .
Scalar     = Signed | "uint32" | "bool" .
Group      = Names ( Mode Type | Callback ) | Name "..." ( "string" | [ "[" "]" ] ( Signed | "byte" | "uint8" ) ) .
Callback   = "func" "(" [ Inputs ] ")" [ InputType ] | "func" "(" "&" "string" ")" "string"
           | "func" "(" "&" ByteSlice ")" ByteSlice .
ByteSlice  = "[" "]" ( "byte" | "uint8" ) .
InputType  = Scalar | Name .
Inputs     = OneToFour | InputType "," InputType "," InputType "," InputType "," OneToFour .
OneToFour  = InputType [ "," InputType [ "," InputType [ "," InputType ] ] ] .
Mode       = [ "&" [ "mut" ] ] .
Type       = Integer | Float | "bool" | "error" | "string" | RecordName | Array | Buffer | Map | Channel | Signal .
Channel    = ( "chan" [ "<-" ] | "<-" "chan" ) Message .
Message    = Integer | "bool" | "string" | Buffer | Signal | Name [ "." Name ] .
Signal     = "struct" "{" "}" .
Map        = "map" "[" MapKey "]" MapValue .
MapKey     = Integer | Float | "bool" | "string" .
MapValue   = MapKey | Buffer | RecordName .
OwnerItem  = "string" | "[" "]" ( Signed | "string" | ByteSlice ) | ByteSlice | RecordName .
Signed     = "int" | "int64" .
Float      = "float32" | "float64" .
Decimal    = Digit { [ "_" ] Digit } .
Real       = ( Decimal "." [ Decimal ] | "." Decimal ) [ Exponent ] | Decimal Exponent .
Exponent   = ( "e" | "E" ) [ "+" | "-" ] Decimal .
Integer    = Signed | "int8" | "int16" | "int32" | "byte" | "uint8" | "uint16" | "uint32" | "uint64" .
Buffer     = "[" "]" ( Signed | "byte" | "uint8" ) | "[" "]" OwnerItem .
Array      = "[" Expr "]" ( Integer | OwnerItem ) .
Block      = "{" [ Stmt { ";" Stmt } [ ";" ] ] "}" .
Stmt       = Simple | "var" Name Type [ "=" Expr ] | "return" [ Expr { "," Expr } ]
           | UnsafeBlock | If | Switch | Select | For | "break" | "continue" | "defer" Call
           | "go" ( Call [ "." Name Arguments ] | "func" Signature Block Arguments ) .
UnsafeBlock = "unsafe" Block .
RawAddress = Pointer | "unsafe" "." "Add" "(" Pointer "," Decimal ")" .
Pointer    = "unsafe" "." "Pointer" "(" "&" [ "mut" ] Name ")" .
If         = "if" [ HeaderInit ";" ] Expr Block [ "else" ( If | Block ) ] .
HeaderInit     = ( Name | Binding "," Binding { "," Binding } ) ":=" Expr .
Select     = "select" "{" { CommClause } "}" .
CommClause = ( "case" ( Expr "<-" Expr | Receive ) | "default" ) ":"
             [ Stmt { ";" Stmt } [ ";" ] ] .
Receive    = [ ( Name | Binding "," Binding ) ":=" | Expr [ "," Expr ] "=" ] "<-" Expr .
Switch     = "switch" [ HeaderInit ";" ] [ Expr ] "{" { Clause } "}" .
Clause     = ( "case" Expr { "," Expr } | "default" ) ":" [ Stmt { ";" Stmt } [ ";" ] ] .
For        = "for" [ Range | Expr | [ Simple ] ";" [ Expr ] ";" [ Simple ] ] Block .
Range      = [ Binding [ "," Binding ] ":=" ] "range" Expr .
Simple     = Expr [ ":=" Expr | AssignOp Expr | "++" | "--" | "<-" Expr ]
           | Expr "," Expr { "," Expr } "=" Expr { "," Expr }
           | Binding "," Binding { "," Binding } ":=" Expr .
AssignOp   = "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "&^=" | "<<=" | ">>=" .
Binding    = Name | "_" .
Expr       = AndExpr { "||" AndExpr } .
AndExpr    = Comparison { "&&" Comparison } .
Comparison = Sum { ( "==" | "!=" | "<" | "<=" | ">" | ">=" ) Sum } .
Sum        = Product { ( "+" | "-" | "|" | "^" ) Product } .
Product    = Prefix { ( "*" | "/" | "%" | "&" | "&^" | "<<" | ">>" ) Prefix } .
Prefix     = ( "-" | "!" | "^" | "<-" ) Prefix | "&" [ "mut" ] Path | "*" ( Name | RawAddress )
           | Decimal | Real | Text | "true" | "false" | "nil" | "(" Expr ")" | Path
           | LayoutQuery
           | "func" Signature Block
           | Call [ "." Name Arguments ]
           | Name [ "." Name ] "[" TypeArg "]"
           | ( Integer | Float ) "(" Expr ")"
           | RecordName "{" [ Item { "," Item } [ "," ] ] "}"
           | ( Array | Buffer ) "{" [ Expr { "," Expr } [ "," ] ] "}"
           | "make" "(" Buffer "," Expr [ "," Expr ] ")"
           | "make" "(" Map ")"
           | "make" "(" Channel [ "," Expr ] ")"
           | Signal "{" "}"
           | [ "&" "mut" ] Name "[" [ Expr ] ":" [ Expr ] "]" .
Call       = Name [ "." Name ] [ "[" TypeArg "]" ] Arguments
           | Name "." Name "." Name Arguments .
TypeArg    = Scalar | Name .
Arguments  = "(" [ Argument { "," Argument } [ "..." ] ] ")" .
Argument   = Expr | RawAddress .
LayoutQuery = "unsafe" "." ( ( "Sizeof" | "Alignof" ) "(" Name [ "." Name ] ")"
            | "Offsetof" "(" Name "." Name ")" ) .
Path       = Name [ "." Name | "[" Expr "]" ] .
Item       = Name ":" Expr .
```

A short declaration requires one fresh name per result. An assignment with `=` requires a writable location of the matching type. `++` and `--` require writable integers. A statement containing just an expression must be a call. An executable must have an entry point. Library mode forbids `func main()`. Text, references and results are restricted to the contexts described above. These checks narrow the forms admitted by the syntax grammar.

### Diagnostics and CLI

The compiler reports the first error from the first failing stage as `file:line:column: code: message`. Lines and UTF-8 byte columns start at one. A tab counts as one byte. Each error shows the source line and a caret. Related locations identify the earlier move or borrow when applicable. Each compiler command that accepts this input reports the source error before emitting output. No IR or executable is produced.

- `E001` — Invalid UTF-8 source, unknown token, invalid string or out-of-range decimal literal.
- `E002` — Invalid syntax, reserved identifier or excessive expression nesting.
- `E101` — Missing or invalid entry point, unknown name or duplicate declaration.
- `E102` — Invalid expression, target type, argument count, borrow form or direct call to `main`.
- `E103` — Missing or mismatched return, unreachable statement or misplaced `break` or `continue`.
- `E104` — Provably invalid index or excess array initializers.
- `E105` — Invalid buffer length, capacity, growth, byte value, HTTP status, map hash seed, JSON float width, tab writer options or narrowing conversion.
- `E106` — An integer constant overflows its type or a floating-point constant becomes nonfinite.
- `E107` — The divisor of `/` or `%` is known to be zero.
- `E108` — A shift count is known to be negative.
- `E201` — Conflicting accesses to one root, including arguments in a single call.
- `E202` — Write through a shared reference. For a local borrow, the diagnostic points to the original binding and suggests a mutable borrow such as `r := &mut a`.
- `E203` — A mutable parameter received a plain value or a shared reference. Pass `&mut n` when you have exclusive access to `n`.
- `E204` — An owned string, struct, file, row, router, buffer or map was moved on a path reaching this use.
- `E205` — A borrowed value would escape or become an owner, or a scanner or string field would move separately.
- `E206` — A cleanup reservation conflicts with another use, a cleanup declaration is invalid or a call attempts to run a result-free cleanup explicitly or consume a borrow.
- `E207` — A detached call could outlive a borrowed argument.
- `E208` — A send or close targets a known closed channel, or a close targets nil.
- `E209` — A fixed slot may be empty or an owner literal is incomplete.
- `E210` — A lock or condition operation conflicts with its known state or a Once initializer captures its own receiver.
- `E301` — Unsupported C calling convention, signature or symbol.
- `E302` — A runtime feature or profile is unavailable on this target.
- `E303` — The worker signature, callee or profile does not support `go`.
- `E304` — A raw access needs an `unsafe` block in this function and a supported storage origin.

```text
gown help [command]
gown build [-o output] [build flags] [package]
gown check [check flags] [package]
gown doc [check flags] [package]
gown emit-header [check flags] [package]
gown emit-llvm [check flags] [-debug] [package]
gown fmt [-check] [package]
gown list std
gown run [build flags] package
gown test [-v] [-run name] [-timeout 30s] [package]
gown version
gown help buildflags
gown help packages
gown help testflag
```

Build with `cargo build --workspace --locked --offline`. Use `.\target\debug\gown.exe` in Windows PowerShell or `./target/debug/gown` on Linux and macOS. `check` is silent on success. `emit-llvm` writes checked IR to standard output. `build` writes a new host executable at the default path or a fresh path supplied with `-o`. It will not overwrite an existing file. `run` compiles and executes a temporary binary. Both native commands use Clang at `-O2` by default. With `--debug` they use `-O0` and include source line information. Set `GOWN_CLANG` to select the executable. Follow the [CLI conventions](cli.md). Use `gown help` or `gown help build` for detailed help. A bare command, `-h` or `--help` prints usage on standard error with exit status 2. Run `gown version` for one line such as `gown version go1.27.5 darwin/arm64`. As in Go, the global flags `-v`, `-V` and `--version` are invalid. They print the flag error and usage on standard error with status 2. From revision 2, Homebrew installs LLVM with Gown and the launcher selects Clang and the macOS SDK for native commands. The release ID keeps every component of the corresponding Go tag.

## Proposed syntax

The fragments in this section are design sketches. They can mix supported constructs, incomplete declarations and proposals. They are excluded from the set of compilable examples. See the [feature freeze](./compatibility.md) for the status of each area.

### Packages and declarations

Use a short lowercase package name. Import one path or a parenthesized group. The final path component supplies the default package name. A local alias can replace it. An initial uppercase letter exports a package declaration, field or method.

```go
package account

import "fmt"
import (
    "encoding/json"
    fs "io/fs"
)

// Deferred package variables
var count int
var label = "user"
```

`var` with a type and no initializer requests its zero value where the type permits one. `:=` infers local types. Sharing names between an earlier declaration and a later short declaration is deferred. Each nonblank name must currently be fresh.

```go
a, b := 1, 2
a, b = b, a
value, ok := table[key]
_, err := LoadUser(path)
```

The blank identifier `_` discards a result. Qualified names such as `json.Unmarshal` refer to exported package members. Use `UserID` and `ServeHTTP` to preserve common initialisms. The proposed libraries adapt existing Go implementations to Gown's ownership and runtime requirements.

### Types and methods

The draft extends floating-point values to record fields. The current scalar rules are in [Floating-point numbers](#floating-point-numbers).

```go
type User struct {
    ID   int64  `json:"id"`
    Name string `json:"name"`
}

type Count struct {
    N int
}

func (c &Count) Value() int { return c.N }
func (c &mut Count) Inc() { c.N++ }

var c Count
c.Inc()
n := c.Value()
u := User{ID: 7, Name: "Jo"}
```

These are declarations followed by function-body fragments. A receiver appears before the method name. `&Count` reads, `&mut Count` changes, and `Count` passes by value. The call syntax stays `c.Inc()` because the receiver borrows according to its declaration. A composite literal initializes named fields. Backtick tags on exported fields describe serialization.

The checker permits simultaneous writes to separate fields such as `Swap(&mut p.X, &mut p.Y)`. Borrowing the entire record for mutation while one of its fields is live would conflict.

### Proposed operators

The [implemented operators](#expressions-and-precedence) cover integer arithmetic, shifts, bit operations, Boolean logic and scalar comparisons. Compound assignment such as `+=` remains a proposal. The compiler reserves `goto` and rejects `fallthrough`.

### Error inspection and callbacks

`errors.Is(err, target)` compares causes and any input positions. Use `errors.As(err, &mut dst)` for `json.DecodeError`, `ascii85.CorruptInputError` or `base64.CorruptInputError`.

[Offline handlers](#offline-http-handlers) support noncapturing callbacks. Capture modes and lifetimes for general closures remain open.

### Arrays, slices and maps

`[N]T` is a fixed-size array. `[]T` owns a buffer. `&[]T` and `&mut []T` borrow it for reading or writing. `make` constructs storage, `len` reports length and `cap` reports capacity where defined.

```go
var slots [2]uint32
slots[0] = 41
slots[1] = 1
ids := make([]int, 0, 3)
ids = append(ids, 7, 2, 5)
slices.Sort(&mut ids)
part := ids[:2]
saved := slices.Clone(part)
ids = append(ids, 9)
```

`xs[i]` selects an element. `xs[i:j]` borrows the half-open range from `i` to `j`. Omitted bounds select the start or end. `&mut xs[i:j]` requests a writable view. While a view is live, operations that could reallocate or move the owner are rejected. `copy(&mut dst, src)` copies eligible elements. A clone owns separate storage.

```go
m := make(map[string]int)
m["count"] = 3
n, ok := m["count"]
if !ok { return 0 }
delete(m, "count")
return n
```

A lookup or iteration copies copyable elements and borrows other values for reading. Use `maps.Take(&mut m, key)` to remove and own a noncopyable value. Do not change the map's structure while a borrowed entry is live. `maps.Clone` and `slices.Clone` require an available copy or clone operation.

### Moves, views and cleanup

The draft extends buffer ownership rules to additional resources. The declared parameter type decides whether passing a value consumes it. The compiler does not insert a clone to make a later read valid.

```go
a := []int{3, 1, 2}
b := a
slices.Sort(&mut b)
c := slices.Clone(b)
println(len(c))
// len(a) would use a moved value.
```

A move on just one incoming branch makes the original unavailable after the branches join unless it is reinitialized on every relevant path. A borrowed result such as `func (b &Buffer) Bytes() &[]byte` keeps the receiver borrowed until the view's last use. A result may also borrow from a unique input source. Ambiguous or local sources are rejected. Explicit lifetime notation is undecided.

The compiler supports [deferred file closes](#files-readers-and-deferred-cleanup) and [automatic or deferred struct cleanup](#automatic-struct-cleanup). Supported deferred calls evaluate arguments at registration and run calls in reverse order on return. Arbitrary captured expressions remain deferred.

### Interfaces and generics

A type satisfies a small interface through its method set, including receiver permissions, parameter modes and lifetime constraints. Named results can describe the values a method returns.

```go
type Reader interface {
    mut Read(p &mut []byte) (n int, err error)
}

type Writer interface {
    mut Write(p &[]byte) (n int, err error)
}

func CopyBuffer(dst &mut Writer, src &mut Reader, buf &mut []byte) (int, error)
```

A reader may return data and an error together. Process the first `n` bytes before handling the error. A writer may read the input but cannot keep a borrowed buffer after returning unless the signature explicitly permits it.

```go
func Min[T cmp.Ordered](a, b T) T {
    if a < b { return a }
    return b
}

func Marshal[T any](v &T) ([]byte, error)
func Unmarshal[T any](data &[]byte, dst &mut T) error
```

A bracketed parameter list binds a type name to a constraint. Calls may use `Min[int](a, b)` or infer `T` from `Min(a, b)`. Declarations without bodies in these excerpts describe package interfaces. Their syntax as standalone source declarations is still open.

### Tasks and channels

The [release plan](./release-plan.md#concurrency) builds on the [working scalar example](../examples/worker.gown). The following fragment uses an application-specific `Job` type. See the [worker pool](../examples/wait-group.gown) for an executable example.

```go
jobs := make(chan Job, 8)
go work(jobs)
jobs <- item
value, ok := <-results

select {
case next := <-results:
    consume(next)
case <-ctx.Done():
    return
default:
    poll()
}
```

The [channel implementation](./concurrency.md) shares channel handles, copies scalar messages and transfers owned buffers on send. A detached task cannot retain a local borrow. Use `select` to choose a ready operation. Call `cancel()` to request cancellation, observe it through `ctx.Done()` and wait for grouped workers with `group.Wait()`. These operations require no `async` or `await` keywords.

### Low-level code and C

[Scoped raw access](#scoped-raw-access) supports immediate integer dereferences. The following proposals for stored pointers, field layouts and device addresses remain outside that feature.

```go
extern "C" {
    func malloc(size usize) *void
    func free(ptr *void)
}

@repr(C)
type Point struct {
    X float64
    Y float64
}
```

```go
func writeRegister(addr uintptr, value uint32) {
    unsafe {
        ptr := addr as *uint32
        volatileStore(ptr, value)
    }
}
```

The example assumes a valid, aligned device address. Volatile access does not provide atomic synchronization. Another proposed surface uses `import "C"` and `C.size_t(n)`. The compiler supports [native layout queries](#native-layout-queries) on named storage. The compiler supports `@repr(C)` for the documented integer layouts, including unsigned fields. Floating-point fields, raw casts, renamed exports and general callback types remain open.

The `core` profile excludes heap and OS services. `alloc` adds owned dynamic storage. `std` adds platform services. Candidate library calls include `arena.New()`, `defer a.Free()`, `arena.MakeSlice[byte](&mut a, n, n)` and `atomic.LoadUint32(p)`. Allocation strategy is a library and build decision. Gown has no syntax yet for inline assembly, unions, pinning, explicit SIMD, GPU kernels or per-expression allocator selection.

## References

The [Go specification](https://go.dev/ref/spec#Short_variable_declarations) and [Effective Go](https://go.dev/doc/effective_go#semicolons) inform the declaration syntax and line breaks. The Rust book covers [ownership](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html) and [references and borrowing](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html). The [Rust Reference](https://doc.rust-lang.org/reference/expressions/operator-expr.html#borrow-operators) describes borrow operators. Gown defines its own automatic borrowing, call evaluation, diagnostics and proposed cleanup rules.
