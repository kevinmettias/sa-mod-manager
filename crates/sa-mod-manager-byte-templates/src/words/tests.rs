use super::*;

fn words(text: &str, dialect: Dialect) -> Vec<Word>
{
    let mut names = Names::default();
    let mut words: Vec<Word> = scan(text, dialect, 0, &mut names).into_iter().map(|token| return token.word).collect();
    assert_eq!(words.pop(), Some(Word::End));
    return words;
}

fn whole(text: &str, dialect: Dialect) -> i128
{
    return match words(text, dialect).as_slice()
    {
        [Word::Whole(number)] => *number,
        other => panic!("{text}: {other:?}"),
    };
}

#[test]
fn whole_numbers_are_read_in_every_way_they_are_written()
{
    for (text, number) in [("0", 0), ("42", 42), ("0x1F", 31), ("0xffU", 255), ("0b1010", 10), ("0o17", 15), ("1'000'000", 1_000_000), ("0xDEAD'BEEF", 0xDEAD_BEEF), ("12ULL", 12)]
    {
        assert_eq!(whole(text, Dialect::Pattern), number, "{text}");
        assert_eq!(whole(text, Dialect::Template), number, "{text}");
    }
    assert_eq!(whole("1Fh", Dialect::Template), 31);
    assert_eq!(whole("010", Dialect::Template), 8);
    assert_eq!(whole("010", Dialect::Pattern), 10);
    assert_eq!(whole("'RIFF'", Dialect::Template), 0x5249_4646);
}

#[test]
fn real_numbers_and_ranges_are_told_apart()
{
    assert_eq!(words("1.5", Dialect::Pattern), [Word::Real(1.5)]);
    assert_eq!(words("2F", Dialect::Pattern), [Word::Real(2.0)]);
    assert_eq!(words("1e3 .5 2.", Dialect::Template), [Word::Real(1000.0), Word::Real(0.5), Word::Real(2.0)]);
    assert_eq!(words("1...5", Dialect::Pattern), [Word::Whole(1), Word::Mark("..."), Word::Whole(5)]);
    assert_eq!(words("0xE+1", Dialect::Pattern), [Word::Whole(14), Word::Mark("+"), Word::Whole(1)]);
}

#[test]
fn texts_keep_the_bytes_their_escapes_stand_for()
{
    assert_eq!(words(r#""\x89PNG\r\n""#, Dialect::Pattern), [Word::Text(Arc::from(&b"\x89PNG\r\n"[..]))]);
    assert_eq!(words(r"'\n'", Dialect::Pattern), [Word::Character(10)]);
    assert_eq!(words(r"L'A'", Dialect::Template), [Word::Character(65)]);
    assert!(matches!(words("\"open", Dialect::Pattern).as_slice(), [Word::Bad(_)]));
}

#[test]
fn a_line_with_a_hash_is_taken_whole()
{
    let read = words("#define A 5 // five\n#pragma description See https://a.b/c\n#define B \\\n 6\nx", Dialect::Pattern);
    let lines: Vec<&str> = read.iter().filter_map(|word| return if let Word::Directive(line) = word { Some(&**line) } else { None }).collect();
    assert_eq!(lines, ["define A 5", "pragma description See https://a.b/c", "define B   6"]);
    assert_eq!(read.len(), 4);
}

#[test]
fn places_count_lines_and_columns_from_one()
{
    let mut names = Names::default();
    let tokens = scan("a /* one\ntwo */ b\n  c", Dialect::Pattern, 0, &mut names);
    let places: Vec<(u32, u32)> = tokens.iter().map(|token| return (token.place.line, token.place.column)).collect();
    assert_eq!(places, [(1, 1), (2, 8), (3, 3), (3, 4)]);
}
