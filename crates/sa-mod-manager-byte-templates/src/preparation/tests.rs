use super::*;

struct Shelf(&'static [(&'static str, &'static str)]);

impl Includes for Shelf
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        return self.0.iter().find(|(name, _)| return *name == path).map(|(_, text)| return (*text).to_string());
    }
}

fn prepared(text: &str, dialect: Dialect, shelf: &Shelf) -> Result<Vec<String>, String>
{
    let mut preparation = Preparation::new(dialect, shelf);
    let words = preparation.text(text, 0).map_err(|refusal| return refusal.into_fault(&preparation.files).to_string())?;
    let shown = |token: &Token| {
        return match &token.word
        {
            Word::Name(name) => preparation.names.text(*name).to_string(),
            Word::Whole(number) => number.to_string(),
            Word::Mark(mark) => (*mark).to_string(),
            other => format!("{other:?}"),
        };
    };
    return Ok(words.iter().filter(|token| return token.word != Word::End).map(shown).collect());
}

fn alone(text: &str) -> Vec<String>
{
    return prepared(text, Dialect::Template, &Shelf(&[])).expect(text);
}

#[test]
fn a_defined_name_stands_for_its_words()
{
    assert_eq!(alone("#define SIZE (COUNT * 2)\n#define COUNT 8\nSIZE"), ["(", "8", "*", "2", ")"]);
    assert_eq!(alone("#define A 1\n#undef A\nA"), ["A"]);
    assert_eq!(alone("#define A A\nA"), ["A"]);
}

#[test]
fn what_an_ifdef_leaves_out_is_gone()
{
    let text = "#define A\n#ifdef A\n1\n#ifndef A\n2\n#else\n3\n#endif\n#else\n'broken \" 4\n#endif\n#ifdef B\n5\n#else\n6\n#endif";
    assert_eq!(alone(text), ["1", "3", "6"]);
    assert_eq!(alone("#if 0\n1\n#elif defined(_010EDITOR)\n2\n#else\n3\n#endif"), ["2"]);
}

#[test]
fn other_files_are_put_where_they_are_asked_for()
{
    let shelf = Shelf(&[("a.bt", "#pragma once\n1"), ("loop.bt", "#include \"loop.bt\"")]);
    assert_eq!(prepared("#include \"a.bt\"\n#include <a.bt>\n2", Dialect::Template, &shelf), Ok(vec!["1".to_string(), "2".to_string()]));
    assert!(prepared("\n#include \"b.bt\"", Dialect::Template, &shelf).expect_err("not there").starts_with("line 2: the file `b.bt`"));
    assert!(prepared("#include \"loop.bt\"", Dialect::Template, &shelf).expect_err("no end").contains("without an end"));
    assert_eq!(prepared("#include <std/mem.pat>", Dialect::Pattern, &shelf).expect("built in").len(), 3);
}

#[test]
fn pragmas_say_what_the_template_is_for()
{
    let mut preparation = Preparation::new(Dialect::Pattern, &Shelf(&[]));
    let text = "#pragma description A picture\n#pragma endian big\n#pragma magic [ 89 50 ?? 47 ] @ 0x00\n#pragma base_address 0x400000\n#pragma author me";
    preparation.text(text, 0).expect("known");
    let pragmas = &preparation.pragmas;
    assert_eq!(pragmas.description.as_deref(), Some("A picture"));
    assert_eq!(pragmas.base, Some(0x40_0000));
    assert_eq!(pragmas.magic[0].0.to_string(), "89 50 ?? 47");
    assert!(preparation.text("#pragma endian middle", 0).is_err());
}

#[test]
fn a_magic_can_be_written_in_many_ways()
{
    for (line, wanted) in [
        ("[ 53 50 30 31 ] @ 0x00 // \"SP01\"", Some(("53 50 30 31", 0))),
        ("[ \"Uni\\0\" ] @ 0x10", Some(("55 6E 69 00", 16))),
        ("\"FLhd\" @ 0x00;", Some(("46 4C 68 64", 0))),
        ("0x0F1B @ 2", Some(("0F 1B", 2))),
        ("[0x54 0x43]", Some(("54 43", 0))),
        ("[ 6B 6F ] @ -512", Some(("6B 6F", -512))),
        // What nobody understands is no reason to refuse the rest.
        ("something else", None),
        ("[ ] @ 0", None),
    ]
    {
        let mut preparation = Preparation::new(Dialect::Pattern, &Shelf(&[]));
        preparation.text(&format!("#pragma magic {line}"), 0).unwrap_or_else(|refusal| panic!("{line}: {refusal:?}"));
        let found = preparation.pragmas.magic.first().map(|(bytes, at)| return (bytes.to_string(), *at));
        assert_eq!(found, wanted.map(|(bytes, at)| return (bytes.to_string(), at)), "{line}");
    }
}

#[test]
fn what_an_editor_left_behind_is_passed_over()
{
    assert_eq!(alone("\u{FEFF}1 \\\r\n 2 \u{FFFD}\u{3163}3"), ["1", "2", "3"]);
    assert_eq!(alone("// a comment\r1\r// another\r2"), ["1", "2"]);
    assert_eq!(alone("$name"), ["name"]);
}
