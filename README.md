# ember

A programming language with its own bytecode virtual machine and garbage
collector, written in Rust with no dependencies. This is a long build, done in
phases; phase 1, the front end, is here.

```
let greeting = "hello";

fn fib(n) {
  if n < 2 { return n; }
  return fib(n - 1) + fib(n - 2);
}

let squares = [];
for n in [1, 2, 3, 4] {
  squares = squares + [n * n];
}

let person = {"name": "ada", "born": 1815};
person.name = "Ada";
```

## Where it is

- [x] **Phase 1, the front end.** Lexer with line and column on every token,
      parser by precedence climbing, an AST, and a printer that turns the tree
      back into source.
- [x] **Phase 2, the compiler and VM.** Bytecode with a line for every
      instruction, a stack machine, globals, locals as stack slots, `if`,
      `while`, short-circuit `and`/`or`, functions with a frame per call,
      recursion, natives written in Rust, and errors that show the call stack.
- [x] **Phase 3, closures and objects.** Closures that capture variables and
      share them, lists, maps with fields, and `for` loops over lists and
      strings.
- [x] **Phase 4, the garbage collector.** Objects live in a heap the VM owns
      and are freed by mark and sweep, including the cycles that reference
      counting leaked. A stress mode collects before every instruction.
- [x] **Phase 5, the finish.** A REPL, a small standard library, and a
      benchmark against a tree-walking interpreter written for the purpose.

## Running it

    cargo run                                   # the REPL
    cargo run -- examples/tour.em               # runs a file
    cargo run -- examples/counter.em --dis      # shows the bytecode
    cargo run -- examples/tour.em --parse       # shows how the parser read it
    cargo test
    EMBER_STRESS_GC=1 cargo test                # the same, collecting constantly
    cargo run --release --bin bench             # races the VM against a tree-walker

The disassembly is a listing with the source line beside each instruction.
Here `make_counter` returns a closure over its local `n`: `[local 1]` is the
closure capturing slot 1, and the inner function reads and writes it through
its upvalue 0.

    == make_counter ==
    0000    2 CONSTANT        0 (0)
    0001    3 CLOSURE         1 (<fn anonymous>) [local 1]
    0002    | RETURN

    == anonymous ==
    0000    4 GETUPVALUE      0
    0001    | CONSTANT        0 (1)
    0002    | ADD
    0003    | SETUPVALUE      0

## The language

Dynamically typed. Values are numbers (one float type), strings, booleans,
`nil`, lists, maps and functions. Functions are values and close over the
variables around them, so `fn add(a, b) {}` is sugar for `let add = fn(a, b) {}`.
A parameter can have a default, `fn greet(name, greeting = "hello")`, used when
a call leaves it out; it is worked out at each call and can use the parameters
before it, so `fn span(xs, end = len(xs))` works.
Lists and maps are shared, not copied, as in Python. Map keys are strings, and
`m.name` is sugar for `m["name"]`. A missing key or an undefined name is an
error rather than a quiet `nil`, and a misspelt name suggests the one it was
probably meant to be. Semicolons are optional between statements, and
`and`, `or` and `not` are words, returning whichever operand decided, so
`name or "default"` works. `x += 1`, and `-=`, `*=`, `/=`, `%=` and `**=`, update a
name, a list item or a map field in place, so `counts[w] += 1` works out
`counts` and `w` once. Loops are `while`, `for x in list` and `for i, x in list` for the position too, with `break`
and `continue`. `*` repeats a string or a list, so `[0] * 64` makes a list of
zeros. `**` raises to a power and groups to the right, so `2 ** 3 ** 2` is
512 and `-2 ** 2` is -4, as in Python, and `**=` updates in place. A negative index counts from the end, so `xs[-1]` is the last
item, and `xs[1:3]` is a new list of the items from 1 up to 3, with either
end left out (`xs[:2]`, `xs[2:]`, `xs[:]` for a copy) or negative, and the
same on strings by character. Strings compare with `<` and `>` by Unicode code point. `for` walks
a list, a string, or a map's keys in sorted order. `x in xs` asks whether
`x` is in a list, among a map's keys, or inside a string.

`try { ... } catch e { ... }` runs the catch when anything in the try goes
wrong, however deep in calls, with the error's message in `e`. `throw` raises
any value, so a map can carry a code, and the catch receives it as it was.

```
fn parse_age(text) {
  let n = num(text)
  if n < 0 { throw {"code": "negative", "text": text} }
  return n
}
try { parse_age("-3") } catch e { print("rejected:", e.code) }
```

Built in: `print`, `str`, `format`, `num`, `len`, `push`, `pop`, `sort`, `reverse`, `min`, `max`, `abs`, `round`, `sum`, `slice`, `find`, `startswith`, `endswith`, `upper`, `lower`, `trim`, `replace`, `keys`, `values`, `has`, `remove`, `range`,
`join`, `split`, `floor`, `ceil`, `sqrt`, `clock` and `input`, written in Rust; and `map`, `filter`, `sort_by` and
`reduce`, written in ember itself, in [src/prelude.em](src/prelude.em).

## How fast

The same three programs on the VM, on a tree-walking interpreter over the same
syntax tree, and on CPython 3.10 for scale. Median of three, release build.

| program | ember VM | tree-walker | VM speed-up | CPython |
| --- | --- | --- | --- | --- |
| fib(27), recursion | 0.05s | 0.35s | 6.7x | 0.06s |
| 3M-step loop over locals | 0.28s | 0.86s | 3.0x | 0.24s |
| closure called 1M times | 0.12s | 0.36s | 3.0x | 0.13s |

The bytecode design is three to seven times faster than walking the tree. It is
level with CPython on recursion and the closure program, and about 17% behind
on a tight loop of arithmetic. The closure program was 1.0x the tree-walker
until the benchmark exposed how globals were looked up; DOCS.md has that story
and the others.

## Checking it

177 tests, one file per part of the language: parsing, the chunk, running
expressions, calls, closures, lists, slices, maps, loops, errors, the collector, the
REPL and the standard library. Five more run every program on both the VM and the
tree-walker, which share only the parser, and require the same output. They all pass a
second time in stress mode, where the heap collects before every instruction
that follows an allocation, which is how collector bugs get found. Programs are run and their printed
output compared, and after every long program the stack must be empty, because
a value left behind on the stack changes nothing a program prints.

Every milestone was checked by breaking it on purpose, one thing at a time, and
watching for the test written to catch it. That process found tests too weak to
matter (one closure test could not tell shared variables from copies) and two
real bugs that had been there since the first phase: errors reported on the
wrong line, and every non-ASCII string silently corrupted. DOCS.md has both.

## Notes

[DOCS.md](DOCS.md) is the design reasoning and what each phase taught me.
