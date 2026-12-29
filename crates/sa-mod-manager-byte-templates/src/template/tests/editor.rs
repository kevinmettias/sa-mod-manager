//! What the 010 Editor does in a way of its own, and real templates lean on.

use crate::trials::{at, found_template, notes};

#[test]
fn what_is_shown_is_worked_out_when_all_is_read()
{
    let text = "
        struct Name; typedef struct { ubyte index; local int own = index * 2; } Entry <read=ReadEntry, comment=Say>;
        ubyte count; Entry entry; Entry entries[2] <optimize=false>;
        typedef struct { char text[3]; } Name; Name name;
        string ReadEntry(Entry &x) { return Str(\"%s/%d\", name.text, x.own); }
        string Say(Entry &x) { return exists(name) ? \"known\" : \"unknown\"; }";
    let outcome = found_template(text, b"\x02\x01\x04\x05abc");
    assert_eq!(at(&outcome, "entry").shown.as_deref(), Some("abc/2"));
    assert_eq!(at(&outcome, "entries/[1]").shown.as_deref(), Some("abc/10"));
    assert_eq!(at(&outcome, "entry").comment.as_deref(), Some("known"));
}

#[test]
fn a_template_counts_as_the_editor_does()
{
    let text = "
        enum <uchar> Kind { NIL = 2, TRUE = 3 }; const int LIST[3] = { 1, 2, 3 }; local uint64 zeros[4] = 0;
        Kind kind; switch (kind) { case TRUE: Printf(\"true \"); break; default: Printf(\"else \"); }
        Printf(\"%d %d %d \", sizeof(LIST) / sizeof(LIST[0]), sizeof(LIST), zeros[3]);
        typedef struct { uchar x; uchar y; } Pair; Pair pair; Printf(\"%d \", pair[0].y);
        local struct { int x; } own; typedef local struct { int x; } Own; Own other; other.x = 4; Printf(\"%d %d\", other.x, FTell());";
    let outcome = found_template(text, &[3, 1, 9]);
    assert_eq!(notes(&outcome).concat(), "true 3 12 0 9 4 3");
    assert_eq!(outcome.fields.len(), 2);
}

#[test]
fn a_seek_leaves_the_rest_of_a_number_of_bits()
{
    let text = "
        BitfieldDisablePadding(); struct { byte a : 1; byte b : 7; } flags; FSeek(3); uchar after; ushort c : 3; FSkip(-2); uchar last;";
    let outcome = found_template(text, &[0x81, 2, 3, 4, 5, 6]);
    assert_eq!((at(&outcome, "after").at, at(&outcome, "last").at), (3, 3));
}

#[test]
fn a_function_may_say_how_long_a_structure_is()
{
    let text = "
        int64 Length(Item &x) { return ReadUByte(FTell()) * 2; }
        typedef struct { uchar half; } Item <size=Length>; Item item; Item next; uchar after;";
    let outcome = found_template(text, &[2, 0, 0, 0, 1, 0, 7]);
    assert_eq!((at(&outcome, "next").at, at(&outcome, "after").at), (4, 6));
}
