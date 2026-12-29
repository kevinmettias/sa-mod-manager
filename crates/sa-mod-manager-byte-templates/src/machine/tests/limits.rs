//! What ends a template that would not end by itself.

use crate::trials::{run, stopped};
use crate::{Dialect, NoIncludes, Outcome, RunOptions, Template};

fn run_within(text: &str, dialect: Dialect, options: &RunOptions) -> Outcome
{
    let bytes = vec![1_u8; 4096];
    return Template::parse(text, dialect, &NoIncludes).unwrap_or_else(|fault| panic!("{fault}\n{text}")).run(&bytes.as_slice(), options);
}

#[test]
fn work_without_an_end_is_ended()
{
    let options = RunOptions { most_steps: 200_000, ..RunOptions::default() };
    for (dialect, text) in [
        (Dialect::Pattern, "u32 x; while (true) { x += 1; }"),
        (Dialect::Pattern, "for (u32 i = 0, true, i += 1) { }"),
        (Dialect::Pattern, "struct Nothing { }; Nothing all[while(true)] @ 0;"),
        (Dialect::Pattern, "fn f() { return 0; }; while (f() == 0) { f(); }"),
        (Dialect::Template, "while (1);"),
        (Dialect::Template, "do { } while (1);"),
        (Dialect::Template, "for (;;) { FSeek(0); }"),
        (Dialect::Template, "local string s = \"a\"; while (1) s += s;"),
        (Dialect::Template, "local int x; while (1) x = FindFirst(\"none\", 1, 0, 0, 0.0, 1, 0, 0, 24);"),
    ]
    {
        let fault = run_within(text, dialect, &options).fault.unwrap_or_else(|| panic!("it ended\n{text}"));
        assert!(fault.message.contains("steps") || fault.message.contains("long"), "{text}\n{fault}");
    }
}

#[test]
fn too_many_fields_are_a_fault_that_keeps_them()
{
    let options = RunOptions { most_fields: 100, ..RunOptions::default() };
    let outcome = run_within("struct A { u8 x; if (x == 9) return; }; A all[4000] @ 0;", Dialect::Pattern, &options);
    let fault = outcome.fault.as_ref().expect("too many");
    assert!(fault.message.contains("100 fields"), "{fault}");
    assert_eq!(outcome.walk().count(), 100);
    let outcome = run_within("while (1) uchar x;", Dialect::Template, &options);
    assert!(outcome.fault.expect("too many").message.contains("100 fields"));
}

#[test]
fn what_is_in_itself_is_too_deep()
{
    for (dialect, text) in [
        (Dialect::Pattern, "struct A { A a; }; A a @ 0;"),
        (Dialect::Pattern, "struct A { u8 x; A *next : u8; }; A a @ 0;"),
        (Dialect::Pattern, "fn f(u8 x) { return f(x); }; f(1);"),
        (Dialect::Pattern, "struct A<auto N> { A<N + 1> a; }; A<1> a @ 0;"),
        (Dialect::Pattern, "using A = B; using B = A; A a @ 0;"),
        (Dialect::Pattern, "struct A { u8 x[sizeof(A)]; }; A a @ 0;"),
        (Dialect::Pattern, "struct A : A { u8 x; }; A a @ 0;"),
        (Dialect::Template, "int f(int x) { return f(x); } f(1);"),
        (Dialect::Template, "struct A; struct A { struct A a; }; A a;"),
        (Dialect::Template, "struct A { uchar x; } ; struct B { local int y = sizeof(B); }; B b;"),
        (Dialect::Template, "string r(uchar &x) { return Str(\"%s\", r(x)); } uchar x <read=r>; f(x); void f(uchar &x) { f(x); }"),
    ]
    {
        // A type that asks for itself may be told while it is read as well as while it runs.
        let Ok(template) = Template::parse(text, dialect, &NoIncludes) else
        {
            continue;
        };
        let outcome = template.run(&vec![1_u8; 64].as_slice(), &RunOptions::default());
        assert!(outcome.fault.is_some(), "{text}\n{outcome:?}");
    }
    let options = RunOptions { most_depth: 10_000_000, ..RunOptions::default() };
    let outcome = run_within("fn f(u32 x) { return f(x + 1) + 1; }; f(1);", Dialect::Pattern, &options);
    assert!(outcome.fault.expect("the stack ends").message.contains("deep"));
}

#[test]
fn a_length_is_checked_before_anything_is_made_of_it()
{
    for (dialect, text) in [
        (Dialect::Pattern, "u8 x[0xFFFFFFFFFFFFFFFF] @ 0;"),
        (Dialect::Pattern, "u32 x[0x4000000000000000] @ 0;"),
        (Dialect::Pattern, "u8 x[-1] @ 0;"),
        (Dialect::Pattern, "u8 x[1 << 100] @ 0;"),
        (Dialect::Pattern, "struct A { u8 a; }; A x[0xFFFFFFFFFFFF] @ 0;"),
        (Dialect::Pattern, "u8 x @ 0xFFFFFFFFFFFFFFFF;"),
        (Dialect::Pattern, "u8 x @ -1;"),
        (Dialect::Pattern, "fn f() { u8 x[0xFFFFFFFFFF]; }; f();"),
        (Dialect::Pattern, "str s = \"abc\" * 0xFFFFFFFFFF;"),
        (Dialect::Pattern, "bitfield B { a : 0xFFFFFFFFFF; }; B b @ 0;"),
        (Dialect::Pattern, "$ = 0xFFFFFFFFFFFFFFFF; u8 a; u8 b @ $;"),
        (Dialect::Template, "local int x[2000000000];"),
        (Dialect::Template, "uint x[2000000000];"),
        (Dialect::Template, "char x[-5];"),
        (Dialect::Template, "uint x : 77;"),
    ]
    {
        stopped(text, dialect, &[1; 64]);
    }
    // These are odd and still no reason to stop.
    run("std::print(\"{:1000000000} {:.1000000000}\", 1, 1.5);", Dialect::Pattern, &[]);
    for text in ["Printf(\"%2000000000d\", 1);", "Printf(\"%.2000000000f\", 1.5);", "FSeek(-1);", "FSeek(0x7FFFFFFFFFFFFFFF); uchar x;", "local string s = SubStr(\"abc\", -5, 2000000000);", "ReadUInt(-4);"]
    {
        run(text, Dialect::Template, &[1; 64]);
    }
}

#[test]
fn an_array_that_is_too_long_to_list_is_no_reason_to_stop()
{
    let options = RunOptions { most_fields: 1000, ..RunOptions::default() };
    let outcome = run_within("struct Point { u8 a; u8 b; }; Point points[1500] @ 0; u8 after @ 3000;", Dialect::Pattern, &options);
    assert_eq!(outcome.fault, None);
    let points = &outcome.fields[0];
    let rest = points.children.last().expect("the rest");
    assert_eq!((points.length, rest.at + rest.length), (3000, 3000));
    assert!(rest.name.ends_with("... 1499]"), "{}", rest.name);
    assert_eq!(outcome.fields[1].at, 3000);
    // What depends on the file cannot be skipped over, so this one is still refused.
    let outcome = run_within("struct Point { u8 a; if (a == 1) u8 b; }; Point points[1500] @ 0;", Dialect::Pattern, &options);
    assert!(outcome.fault.is_some());
}
