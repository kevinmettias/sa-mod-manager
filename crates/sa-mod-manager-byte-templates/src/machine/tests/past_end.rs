use crate::trials::{at, found_pattern, notes, run, stopped, warnings};
use crate::Dialect;

#[test]
fn a_pattern_goes_on_with_zeros_behind_the_end()
{
    let text = "
        struct End { u8 kind; u32 number; char name[]; };
        End end @ 2;
        std::print(\"{} {} [{}] {}\", end.kind, end.number, end.name, $);
        std::print(\"{} {}\", std::mem::read_unsigned(100, 4), std::mem::read_unsigned(-1, 1));";
    let outcome = found_pattern(text, &[9, 9, 7, 1, 2]);
    // The two bytes that are there still count.
    assert_eq!(notes(&outcome), ["7 513 [] 7", "0 0"]);
    assert_eq!(warnings(&outcome), ["4 bytes are wanted at 0x3, but the file has only 5 bytes; what is not there is taken for zeros"]);
    // Whoever gets the fields reads them, so none of them is outside of the file.
    let (number, end) = (at(&outcome, "end/number"), at(&outcome, "end"));
    assert_eq!((number.at, number.length, end.at, end.length), (3, 2, 2, 3));
    assert_eq!(end.children.len(), 2);
}

#[test]
fn a_row_ends_where_the_file_does()
{
    let outcome = found_pattern("u16 numbers[3] @ 1; char text[] @ 4; u8 most[while(true)] @ 0;", b"\x01\x02\x03\x04ab");
    assert_eq!((at(&outcome, "numbers").length, at(&outcome, "text").length), (5, 2));
    assert_eq!(at(&outcome, "most").length, 6);
}

#[test]
fn what_cannot_be_in_the_file_ends_the_run()
{
    for text in ["u8 x[9] @ 0;", "u8 x[while(true)] @ 0; struct S { u8 a; }; S s[while(true)] @ 0;", "u8 x @ 0xFFFFFFFFFFFFFFFF;"]
    {
        stopped(text, Dialect::Pattern, &[1; 8]);
    }
    // The 010 Editor stops at once.
    let outcome = run("uchar a; uint b;", Dialect::Template, &[1, 2, 3]);
    assert_eq!(outcome.fault.expect("past the end").to_string(), "line 1: 4 bytes are wanted at 0x1, but nothing can be read there; the file has 3 bytes");
    assert_eq!(outcome.fields.len(), 1);
}
