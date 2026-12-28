use ember::compiler::compile;
use ember::parser::parse;
use ember::run;
use ember::vm::Vm;

fn out(src: &str) -> Vec<String> {
    run(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn err(src: &str) -> String {
    match run(src) {
        Ok(output) => panic!("{src} should have failed, printed {output:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn a_map_prints_in_key_order() {
    let src = r#"let m = {"b": 2, "a": [1, "x"], "c": {"d": nil}}
print(m)"#;
    assert_eq!(out(src), [r#"{"a": [1, "x"], "b": 2, "c": {"d": nil}}"#]);
    assert_eq!(out("print({})"), ["{}"]);
}

#[test]
fn keys_read_and_write() {
    let src = r#"let person = {"name": "ada"}
person["born"] = 1815
person["name"] = "Ada"
print(person["name"], person["born"], len(person))"#;
    assert_eq!(out(src), ["Ada 1815 2"]);
}

#[test]
fn a_field_is_a_string_key() {
    let src = r#"let p = {"name": "ada"}
p.born = 1815
p.name = p.name + " lovelace"
print(p.name, p["born"])
print(p)"#;
    assert_eq!(
        out(src),
        [
            "ada lovelace 1815",
            r#"{"born": 1815, "name": "ada lovelace"}"#
        ]
    );
    // Chained, and as an assignment expression with a value.
    assert_eq!(
        out(r#"let a = {"b": {"c": 1}}
print(a.b.c = 5)
print(a)"#),
        ["5", r#"{"b": {"c": 5}}"#]
    );
}

#[test]
fn a_map_is_shared_not_copied() {
    let src = r#"fn tag(m) { m.seen = true }
let item = {}
tag(item)
print(item)"#;
    assert_eq!(out(src), [r#"{"seen": true}"#]);
    assert_eq!(out("print({} == {})"), ["false"]);
}

#[test]
fn keys_and_has() {
    let src = r#"let m = {"z": 1, "a": 2}
print(keys(m))
print(has(m, "a"), has(m, "q"))
let total = 0
for k in keys(m) { total = total + m[k] }
print(total)"#;
    assert_eq!(out(src), [r#"["a", "z"]"#, "true false", "3"]);
}

#[test]
fn values_come_in_the_order_of_their_sorted_keys() {
    // Python's [d[k] for k in sorted(d)] gives [1, 2, 3] for this map.
    let src = r#"let m = {"c": 3, "a": 1, "b": 2}
let vs = values(m)
push(vs, 99)
let inner = [0]
let n = {"x": inner}
push(values(n)[0], 5)
print(vs, len(m), values({}), inner)"#;
    assert_eq!(out(src), ["[1, 2, 3, 99] 3 [] [0, 5]"]);
    assert!(err("values([1])").contains("values needs a map, not a list"));
}

#[test]
fn remove_takes_a_key_out_of_a_map_and_returns_its_value() {
    // The map is shared, so the key is gone from every name for it.
    let src = r#"let m = {"a": 1, "b": [2]}
let same = m
print(remove(m, "b"), keys(same), has(m, "b"), len(m))"#;
    assert_eq!(out(src), [r#"[2] ["a"] false 1"#]);
    assert!(err(r#"remove({}, "x")"#).contains(r#"the map has no key "x""#));
    assert!(err("remove({}, 1)").contains("map keys must be strings, not a number"));
    assert!(err(r#"remove([1], "x")"#).contains("remove needs a map, not a list"));
}

#[test]
fn a_map_inside_itself_prints_without_recursing_forever() {
    assert_eq!(out("let m = {}\nm.me = m\nprint(m)"), [r#"{"me": {...}}"#]);
    assert_eq!(
        out("let m = {}\nm.list = [m]\nprint(m)"),
        [r#"{"list": [{...}]}"#]
    );
}

#[test]
fn a_closure_can_keep_state_in_a_map() {
    let src = r#"fn make_account(balance) {
  let account = {"balance": balance}
  account.deposit = fn(n) { account.balance = account.balance + n }
  return account
}
let acct = make_account(10)
acct.deposit(5)
acct.deposit(20)
print(acct.balance)"#;
    assert_eq!(out(src), ["35"]);
}

#[test]
fn a_misspelt_key_suggests_the_key_that_is_there() {
    let e = err("let person = {\"name\": \"ada\", \"born\": 1815}\nprint(person.nme)");
    assert!(
        e.contains(r#"the map has no key "nme"; did you mean "name"?"#),
        "{e}"
    );
    // Brackets go through the same lookup as the dot.
    assert!(
        err("let m = {\"colour\": 1}\nprint(m[\"color\"])").contains(r#"did you mean "colour"?"#)
    );
    // Nothing close, nothing offered.
    assert!(!err("let m = {\"name\": 1}\nprint(m.age)").contains("did you mean"));
}

#[test]
fn map_mistakes_say_what_went_wrong() {
    let e = err("let m = {\"a\": 1}\nprint(m.b)");
    assert!(e.contains(r#"the map has no key "b" at line 2"#), "{e}");
    assert!(err("let m = {1: 2}").contains("map keys must be strings, not a number"));
    assert!(err("let m = {}\nm[1] = 2").contains("map keys must be strings, not a number"));
    assert!(err("for k in 5 { }").contains("for needs a list, a string or a map, not a number"));
    assert!(err("let n = 5\nprint(n.x)").contains("a number cannot be indexed"));
    assert!(
        err("let n = 5\nn.x = 1")
            .contains("only a list's or a map's items can be assigned, not a number's")
    );
    assert!(err("has([], \"a\")").contains("has needs a map, not a list"));
    assert!(err("keys(1)").contains("keys needs a map, not a number"));
}

#[test]
fn maps_leave_the_stack_clean() {
    let src = r#"let counts = {}
for word in ["a", "b", "a", "c", "a"] {
  if has(counts, word) { counts[word] = counts[word] + 1 } else { counts[word] = 1 }
}"#;
    let script = compile(&parse(src).unwrap()).unwrap();
    let mut vm = Vm::new();
    vm.run(script).unwrap();
    assert_eq!(vm.stack_depth(), 0);
}

#[test]
fn for_walks_a_maps_keys_in_order() {
    let src = r#"let ages = {"cy": 3, "al": 1, "bo": 2}
for name in ages { print(name, ages[name]) }
for k in {} { print("never") }"#;
    assert_eq!(out(src), ["al 1", "bo 2", "cy 3"]);
    // The keys are taken once, when the loop starts, so adding to the map inside the loop
    // neither runs forever nor changes what the loop walks.
    let src = r#"let m = {"a": 1}
let seen = 0
for k in m {
  m[k + "!"] = 0
  seen = seen + 1
}
print(seen, len(m))"#;
    assert_eq!(out(src), ["1 2"]);
}
