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
