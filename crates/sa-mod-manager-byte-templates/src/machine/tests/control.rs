//! Conditions, loops, functions and names.

use crate::trials::{at, found_pattern, found_template, notes, run, stopped, warnings};
use crate::{Dialect, NoIncludes, RunOptions, Template};

#[test]
fn a_match_takes_the_first_that_fits()
{
    let text = "
        fn name(u8 a, u8 b) {
            match (a, b) {
                (0, _): return \"none\";
                (1 | 2, 5): return \"few\";
                (3 ... 9, _): { return \"some\"; }
                (_, _): return \"other\";
            }
        };
        std::print(\"{} {} {} {} {}\", name(0, 1), name(2, 5), name(2, 6), name(9, 0), name(10, 0));
        struct Block { u8 kind; match (kind) { (1): u8 one; (2): u16 two; (_): u32 many; } };
        Block a @ 0; Block b @ 1; Block c @ 2;";
    let outcome = found_pattern(text, &[1, 2, 3, 0, 0, 0, 0, 0]);
    assert_eq!(notes(&outcome), ["none few other some other"]);
    assert_eq!([at(&outcome, "a/one").length, at(&outcome, "b/two").length, at(&outcome, "c/many").length], [1, 2, 4]);
}

#[test]
fn a_switch_falls_through_until_a_break()
{
    let text = "
        void Tell(int x) {
            switch (x) {
                case 1: Printf(\"one \");
                case 2: Printf(\"two \"); break;
                default: Printf(\"other \");
                case 3: Printf(\"three \");
            }
        }
        Tell(1); Tell(2); Tell(3); Tell(9);
        local int n = 0; do { n++; if (n == 2) continue; if (n > 3) break; Printf(\"%d \", n); } while (true);
        while (n > 0) n--; Printf(\"%d\", n);";
    assert_eq!(notes(&found_template(text, &[])).concat(), "one two two three other three 1 3 0");
}

#[test]
fn loops_are_left_and_gone_on_with()
{
    let text = "
        fn odd(u32 most) { str all; for (u32 i = 0, true, i += 1) { if (i % 2 == 0) continue; if (i > most) break; all += std::format(\"{} \", i); } return all; };
        std::print(odd(7));
        u32 left = 3; while (left > 0) { left -= 1; } std::print(\"{}\", left);
        struct Item { u8 x; if (x == 0xFF) break; if (x == 2) continue; u8 y; };
        Item items[while(!std::mem::eof())] @ 0;";
    let outcome = found_pattern(text, &[1, 9, 2, 3, 9, 0xFF, 7, 7]);
    assert_eq!(notes(&outcome), ["1 3 5 7 ", "0"]);
    let items = &at(&outcome, "items").children;
    let places: Vec<(u64, u64)> = items.iter().map(|item| return (item.at, item.length)).collect();
    // `break` ends the array with that entry, and `continue` leaves the entry out of it.
    assert_eq!(places, [(0, 2), (3, 2), (5, 1)], "{items:?}");
}

#[test]
fn a_return_ends_a_structure_or_the_template()
{
    // In a pattern only a function gives back what it is asked for. Anywhere else all is done.
    let outcome = found_pattern("struct A { u8 kind; if (kind == 3) return; u8 more; }; A a[3] @ 0; u8 never @ 0;", &[1, 2, 3, 1]);
    assert_eq!(outcome.fields.len(), 1);
    assert_eq!(at(&outcome, "a").children.iter().map(|entry| return entry.length).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(found_pattern("fn one() { return 1; }; u8 a[one()] @ 0; return; u8 never @ 0;", &[1]).fields.len(), 1);
    let outcome = found_template("typedef struct { byte kind; if (kind == 1) return; byte more; } A; A a[3] <optimize=false>;", &[1, 2, 3, 1]);
    assert_eq!(at(&outcome, "a").children.iter().map(|entry| return entry.length).collect::<Vec<_>>(), [1, 2, 1]);
    let outcome = found_template("byte a; Exit(3); byte b;", &[1, 2]);
    assert_eq!(outcome.fields.len(), 1);
}

#[test]
fn a_fault_that_is_tried_does_not_end_the_run()
{
    let text = "
        struct Tried { u8 a; try { u8 b; std::error(\"not this\"); } catch { u8 instead; } u8 after; };
        Tried tried @ 0;
        try { std::error(\"no\"); } catch { std::print(\"caught\"); }
        try { std::print(\"fine\"); }";
    let outcome = found_pattern(text, &[1, 2, 3, 4]);
    assert_eq!(notes(&outcome), ["caught", "fine"]);
    let names: Vec<(&str, u64)> = at(&outcome, "tried").children.iter().map(|field| return (field.name.as_str(), field.at)).collect();
    assert_eq!(names, [("a", 0), ("instead", 1), ("after", 2)]);
}

#[test]
fn names_are_looked_for_from_the_inside_out()
{
    let text = "
        const u32 X = 1;
        namespace a { const u32 X = 2; fn x() { return X; }; namespace b { fn x() { return X * 10; }; fn far() { return a::x(); }; } }
        namespace a { fn both() { return x() + b::x(); }; }
        std::print(\"{} {} {} {} {}\", X, a::X, a::b::x(), a::both(), a::b::far());";
    assert_eq!(notes(&found_pattern(text, &[])), ["1 2 20 22 2"]);
}

#[test]
fn functions_have_arguments_to_spare_and_call_themselves()
{
    let text = "
        fn power(u64 base, u32 exponent = 2) { if (exponent == 0) return 1; return base * power(base, exponent - 1); };
        fn nothing() { }; nothing();
        std::print(\"{} {}\", power(5), power(2, 10));";
    assert_eq!(notes(&found_pattern(text, &[])), ["25 1024"]);
    let text = "int Fib(int n); int Fib(int n) { return n < 2 ? n : Fib(n - 1) + Fib(n - 2); } Printf(\"%d\", Fib(15));";
    assert_eq!(notes(&found_template(text, &[])).concat(), "610");
}

#[test]
fn what_is_given_comes_in_and_what_is_made_goes_out()
{
    let text = "u32 count in; in str name; out u32 doubled; out str greeting; doubled = count * 2; greeting = \"hi \" + name;";
    let template = Template::parse(text, Dialect::Pattern, &NoIncludes).expect("known");
    let inputs = vec![("count".to_string(), "0x10".to_string()), ("name".to_string(), "Carl".to_string())];
    let outcome = template.run(&[].as_slice(), &RunOptions { inputs, ..RunOptions::default() });
    assert_eq!(outcome.fault, None);
    assert_eq!(outcome.outputs, [("doubled".to_string(), "32".to_string()), ("greeting".to_string(), "hi Carl".to_string())]);
}

#[test]
fn what_is_wrong_is_said_and_stops_only_when_it_has_to()
{
    let fault = stopped("std::assert(1 == 2, \"no format\");", Dialect::Pattern, &[]);
    assert!(fault.message.contains("no format"), "{fault}");
    let outcome = found_pattern("std::assert_warn(false, \"odd\"); std::warning(\"old\");", &[]);
    assert_eq!(warnings(&outcome), ["odd", "old"]);
    let outcome = run("u8 a @ 0; u16 b @ 0;", Dialect::Pattern, &[1]);
    assert_eq!(outcome.fields.len(), 1);
    assert_eq!(outcome.fault.expect("too long").to_string(), "line 1: 2 bytes are wanted at 0x0, but nothing can be read there; the file has 1 byte");
}
