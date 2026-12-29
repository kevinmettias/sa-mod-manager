use super::*;
use crate::dialect::NoIncludes;

struct Shelf(&'static [(&'static str, &'static str)]);

impl Includes for Shelf
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        return self.0.iter().find(|(name, _)| return *name == path).map(|(_, text)| return (*text).to_string());
    }
}

/// Texts of the 010 Editor that real templates have in them.
#[test]
fn templates_are_written_in_many_ways()
{
    for text in [
        "typedef struct A(int n) { uchar x[n]; }; A a(3);",
        "typedef unsigned char uint8; typedef unsigned long ULONG; typedef signed short int S16; enum <uint8> E { X }; ULONG u;",
        "typedef local struct { int x; } T; T t;",
        "local string Read(uchar &x) { return \"\"; } char[] Name(char s[]) { return s; } uchar[] Raw() { local uchar r[2]; return r; }",
        "string Show(const LATER &later); boolean Is (const LATER &later); DWORD Sum(OTHER first, int count); typedef struct { uchar x; } LATER;",
        "UBYTE check; <format=hex, hidden=true>; uchar next;",
        "char history[296][4]; if ((1) && \\\n (2)) uchar x;",
        "struct Later; struct Later { uchar x; }; typedef struct Other; Other o; typedef struct { uchar x; } Other;",
        "local int i, j; for (i = 0, j = 1; i < 2; i++, j--) {} while (i = 0, i > 0) {} if (i = 1, i) uchar x; return i, j;",
    ]
    {
        parse(text, Dialect::Template, &NoIncludes).unwrap_or_else(|fault| panic!("{fault}\n{text}"));
    }
}

#[test]
fn a_long_chain_of_cases_is_not_nested()
{
    let mut text = "local int x = 4999; if (x < 0) uchar no;".to_string();
    text.extend((0..5000).map(|number| return format!(" else if (x == {number}) {{ uchar yes_{number}; }}")));
    let template = crate::Template::parse(&text, Dialect::Template, &NoIncludes).unwrap_or_else(|fault| panic!("{fault}"));
    let outcome = template.run(&[1].as_slice(), &crate::RunOptions::default());
    assert_eq!(outcome.fields[0].name, "yes_4999");
}

/// What is said about a text that cannot be read.
fn refused(text: &str, dialect: Dialect) -> String
{
    return parse(text, dialect, &NoIncludes).expect_err(text).to_string();
}

#[test]
fn a_fault_says_where_it_is_and_what_was_expected()
{
    assert_eq!(refused("struct A {\n  u32 x\n};", Dialect::Pattern), "line 3: expected `;` here, but found `}`");
    assert_eq!(refused("u32 x = ;", Dialect::Pattern), "line 1: expected a value here, but found `;`");
    assert_eq!(refused("struct A { u32 x;", Dialect::Pattern), "line 1: expected `}` here, but the template ends");
    assert_eq!(refused("enum E { A };", Dialect::Pattern), "line 1: expected `:` here, but found `{`");
    assert_eq!(refused("}", Dialect::Pattern), "line 1: this `}` closes nothing");
    assert_eq!(refused("local int x = \"open;\n", Dialect::Template), "line 1: this text has no quote at its end");
    assert_eq!(refused("if (1 { }", Dialect::Template), "line 1: expected `)` here, but found `{`");
    assert_eq!(refused("switch (1) { int x; }", Dialect::Template), "line 1: expected `case` or `default` here, but found `int`");
    let fault = parse("\n   @", Dialect::Pattern, &NoIncludes).expect_err("a lone mark");
    assert_eq!((fault.line, fault.column, fault.file), (2, 4, None));
}

#[test]
fn other_files_bring_their_types_and_functions()
{
    let shelf = Shelf(&[
        ("my/shapes.pat", "#pragma once\nnamespace auto my::shapes { struct Box { u8 w; u8 h; }; fn area(auto b) { return b.w * b.h; }; }"),
        ("broken.pat", "struct {"),
        ("std/mem.pat", "namespace std::mem { struct Own { what is this"),
    ]);
    parse("import my.shapes as s;\nimport my.shapes;\ns::Box a @ 0; my::shapes::Box b @ 0; std::print(\"{}\", s::area(a));", Dialect::Pattern, &shelf).expect("known");
    // What the usual library offers is built in, also when somebody has a newer one than this can read.
    parse("import std.mem;\nu64 size = std::mem::size();", Dialect::Pattern, &shelf).expect("built in");
    let fault = parse("\nimport broken;", Dialect::Pattern, &shelf).expect_err("broken");
    assert_eq!(fault.to_string(), "broken.pat, line 1: expected a name for the type here, but found `{`");
    assert!(refused("import not.there;", Dialect::Pattern).contains("`not/there.pat`"));
}

#[test]
fn nesting_without_an_end_is_refused_and_not_followed()
{
    for (dialect, text) in [
        (Dialect::Pattern, format!("u32 x = {}1;", "(".repeat(100_000))),
        (Dialect::Pattern, format!("u32 x = {}1;", "-".repeat(100_000))),
        (Dialect::Pattern, format!("fn f() {{ {}", "{".repeat(100_000))),
        (Dialect::Pattern, format!("{} x;", "A<".repeat(100_000))),
        (Dialect::Pattern, format!("u32 x = {}1;", "1 ? 1 : ".repeat(100_000))),
        (Dialect::Template, format!("{} x;", "struct { ".repeat(100_000))),
        (Dialect::Template, format!("local int x = {}1;", "(int)".repeat(100_000))),
        (Dialect::Template, "if (1) ".repeat(100_000)),
    ]
    {
        assert!(refused(&text, dialect).contains("nested too deeply"), "{}", &text[..20]);
    }
}

#[test]
fn both_languages_read_what_people_write_in_them()
{
    for text in [
        "u8 a @ 0x00, b @ 0x01;",
        "be u32 x[4] @ $ [[color(\"FF0000\")]];",
        "using A = be u16; using B; struct B { A a; }; B b @ 0;",
        "struct A<T, auto N> { T x[N]; }; struct C { A<A<u8, 2>, 3> a; }; C c @ 0;",
        "fn f(u32 a, auto b = 3, auto ... rest) { return a > b ? 1 : 2; }; u32 y = f(1);",
        "fn f() { for (u8 i = 0, i < 3, i += 1) { if (i == 1) continue; else break; } while (false) {} };",
        "bitfield F { a : 4; padding : 2; bool b : 1; signed c : 1; if (a > 1) { d : 3; } else e : 3; };",
        "struct S { u8 a; if (a == 1) return; u8 *p : u16 [[pointer_base(\"std::ptr::relative_to_pointer\")]]; padding[4]; };",
        "enum E : u16 { A, B = 0x10, C = 0x20 ... 0x2F, D = E::B + 1 }; E e @ 0;",
        "namespace a::b { const u32 X = 5; namespace c { fn g() { return X; }; } } u32 y = a::b::c::g();",
        "fn f(u8 x) { match (x, 1) { (1 | 2, _): return 1; (3 ... 5, 1): { return 2; } (_, _): return 3; } };",
        "fn f() { try { std::error(\"x\"); } catch { std::print(\"y\"); } };",
        "union U { u32 a; float b; } [[single_color, hex::visualize(\"x\", this)]]; U u @ 0;",
        "struct A : B, C { u8 x; }; struct B { u8 b; }; struct C { u8 c; };",
        "in u32 given; out u32 made; u32 other in; made = given + 1;",
    ]
    {
        parse(text, Dialect::Pattern, &NoIncludes).unwrap_or_else(|fault| panic!("{text}\n{fault} at {}", fault.column));
    }
    for text in [
        "typedef unsigned int UI; typedef unsigned long long ULL; UI a; ULL b; unsigned char c[4];",
        "struct A { int x; } a, b[3]; struct A c <hidden=true>;",
        "struct { int x; struct { int y; } inner; } outer <read=\"x\", comment=\"a, b\">;",
        "struct P (int n, string &s) { char x[n]; }; local string s; P p(4, s) <optimize=false>;",
        "typedef struct (int n) { char x[n]; } Q; Q q(4); Q r[2](5);",
        "enum <uchar> Kind { ONE = 1, TWO, } kind; enum Kind other; enum Third <ushort> { X }; local Kind mine = ONE;",
        "int f(int a, int &b, uchar c[]); int f(int a, int &b, uchar c[]) { return a; } void g(void) { }",
        "local int i, j = 5; for (i = 0, j = 1; i < 5; i++, j--) ; do { i--; } while (i > 0);",
        "int a : 4; int : 4; uint b : 24 <format=hex>; BitfieldRightToLeft();",
        "local uchar buffer[16]; ReadBytes(buffer, 0, 16); local int list[3] = { 1, 2, 3 };",
        "typedef float VECTOR[3] <read=ReadVector>; VECTOR v; string ReadVector(VECTOR v) { return Str(\"%f\", v[0]); }",
        "if (ReadUInt() == 0x20 && !(ReadByte(FTell()) & 0xF)) uint x <fgcolor=cRed, bgcolor=(1 > 0 ? cBlue : cNone)>; else { }",
        "local int64 at = (int64)startof(this) + sizeof(int) * sizeof(unsigned short);",
        "union { uint a; float b; } both; both.a; struct Later; struct Later { byte x; } l;",
        "#ifdef _010EDITOR\nint x;\n#else\nbroken\n#endif",
    ]
    {
        parse(text, Dialect::Template, &NoIncludes).unwrap_or_else(|fault| panic!("{text}\n{fault} at {}", fault.column));
    }
}
