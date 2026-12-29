//! Scripts of the 010 Editor: what they make of a file.

use crate::trials::notes;
use crate::{Dialect, NoIncludes, Outcome, Question, RunOptions, Template};

fn run(text: &str, bytes: &[u8], options: &RunOptions) -> Outcome
{
    let script = Template::parse(text, Dialect::Script, &NoIncludes).unwrap_or_else(|fault| panic!("{fault}\n{text}"));
    return script.run(&bytes, options);
}

fn options() -> RunOptions
{
    return RunOptions { may_change: true, file_name: "C:\\saves\\one.b".to_string(), ..RunOptions::default() };
}

/// What the script makes of the bytes.
fn changed(text: &str, bytes: &[u8]) -> Vec<u8>
{
    let outcome = run(text, bytes, &options());
    assert_eq!(outcome.fault, None, "{text}");
    return outcome.written.unwrap_or_else(|| panic!("nothing was written\n{text}"));
}

#[test]
fn numbers_are_written_in_the_order_that_the_script_asks_for()
{
    assert_eq!(changed("WriteByte(1, 0xAA);", &[0; 3]), [0, 0xAA, 0]);
    assert_eq!(changed("BigEndian(); WriteUShort(0, 0x1234); LittleEndian(); WriteUShort(2, 0x1234);", &[0; 4]), [0x12, 0x34, 0x34, 0x12]);
    assert_eq!(changed("WriteInt(0, -2); WriteFloat(4, 1.0);", &[0; 8]), [0xFE, 0xFF, 0xFF, 0xFF, 0, 0, 0x80, 0x3F]);
    assert_eq!(changed("WriteHFloat(0, 1.0); WriteUQuad(2, 1);", &[9; 10]), [0, 0x3C, 1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(changed("WriteString(1, \"ab\"); WriteWString(3, \"c\");", &[7; 6]), [7, b'a', b'b', b'c', 0, 7]);
}

#[test]
fn a_file_grows_and_shrinks()
{
    assert_eq!(changed("WriteByte(4, 1);", &[9; 2]), [9, 9, 0, 0, 1]);
    assert_eq!(changed("InsertBytes(1, 2, 0xFF); InsertBytes(FileSize(), 1);", &[1, 2]), [1, 0xFF, 0xFF, 2, 0]);
    assert_eq!(changed("DeleteBytes(1, 2); DeleteBytes(1, 100);", &[1, 2, 3, 4, 5]), [1]);
    assert_eq!(changed("OverwriteBytes(1, 3, 5);", &[1, 2]), [1, 5, 5, 5]);
    let read_again = "WriteByte(0, 200); InsertBytes(0, 1, 7); Printf(\"%d %d %d\", ReadUByte(0), ReadUByte(1), FileSize());";
    assert_eq!(notes(&run(read_again, &[1], &options())), ["7 200 2"]);
}

/// As scripts are mostly written: the marked part, or the whole file, byte by byte.
#[test]
fn a_loop_over_what_is_marked_changes_only_that()
{
    let script = r#"
int64 i, start = GetSelStart(), size = GetSelSize();
int key;
if (size == 0) { start = 0; size = FileSize(); }
key = InputNumber("Key", "Which key?", "255");
uchar one;
for (i = 0; i < size; i++)
{
    one = ReadUByte(start + i);
    WriteUByte(start + i, one ^ key);
}
Printf("%d bytes", size);
"#;
    let marked = RunOptions { selection: 1..3, answers: vec!["0x0F".to_string()], ..options() };
    let outcome = run(script, &[1, 2, 3, 4], &marked);
    assert_eq!(outcome.written.as_deref(), Some(&[1, 0x0D, 0x0C, 4][..]));
    assert_eq!(notes(&outcome), ["2 bytes"]);
    assert_eq!(outcome.questions, [Question { text: "Which key?".to_string(), answer: "0x0F".to_string(), is_given: true }]);
    let whole = run(script, &[1, 2], &options());
    assert_eq!(whole.written.as_deref(), Some(&[0xFE, 0xFD][..]));
    assert!(!whole.questions[0].is_given, "nobody answered, so the suggestion was taken");
}

#[test]
fn a_list_goes_out_of_the_file_and_into_it()
{
    let script = "uchar list[4]; int i; ReadBytes(list, 0, 4); for (i = 0; i < 4; i++) list[i] = list[i] * 2; WriteBytes(list, 2, 4);";
    assert_eq!(changed(script, &[1, 2, 3, 4]), [1, 2, 2, 4, 6, 8]);
    assert!(run("uchar list[2]; WriteBytes(list, 0, 3);", &[0; 4], &options()).fault.is_some());
}

#[test]
fn one_calculation_goes_over_many_numbers()
{
    assert_eq!(changed("HexOperation(HEXOP_BINARY_XOR, 1, 2, (uchar)0xFF);", &[0, 1, 2, 3]), [0, 0xFE, 0xFD, 3]);
    assert_eq!(changed("HexOperation(HEXOP_ADD, 0, 0, (ushort)1);", &[0xFF, 0, 0xFF, 0xFF]), [0, 1, 0, 0]);
    assert_eq!(changed("HexOperation(HEXOP_SWAP_BYTES, 0, 0, (ushort)0);", &[1, 2, 3, 4]), [2, 1, 4, 3]);
    assert_eq!(changed("HexOperation(HEXOP_ASSIGN, 0, 4, (uchar)10, 5);", &[0; 4]), [10, 15, 20, 25]);
    assert_eq!(changed("HexOperation(HEXOP_ASSIGN, 0, 5, (uchar)1, 0, 1);", &[0; 5]), [1, 0, 1, 0, 1]);
    assert_eq!(changed("HexOperation(HEXOP_ROTATE_LEFT, 0, 2, (uchar)1);", &[0x81, 0x40]), [0x03, 0x80]);
    assert_eq!(changed("HexOperation(HEXOP_ROTATE_RIGHT, 0, 1, (uchar)1);", &[0x81]), [0xC0]);
    assert_eq!(changed("HexOperation(HEXOP_SHIFT_RIGHT, 0, 2, (char)1);", &[0x80, 0x10]), [0xC0, 0x08]);
    assert_eq!(changed("HexOperation(HEXOP_SET_MAXIMUM, 0, 3, (uchar)5);", &[1, 9, 5]), [1, 5, 5]);
    assert_eq!(changed("HexOperation(HEXOP_MULTIPLY, 0, 4, (float)2.0f);", &1.5f32.to_le_bytes()), 3.0f32.to_le_bytes());
    let by_zero = run("HexOperation(HEXOP_DIVIDE, 0, 0, (uchar)0);", &[1], &options());
    assert!(by_zero.fault.is_some());
    assert_eq!(by_zero.written, None);
}

#[test]
fn a_block_is_shifted_as_one_long_number()
{
    assert_eq!(changed("HexOperation(HEXOP_SHIFT_BLOCK_LEFT, 0, 0, (uchar)4);", &[0x12, 0x34, 0x56]), [0x23, 0x45, 0x60]);
    assert_eq!(changed("HexOperation(HEXOP_SHIFT_BLOCK_RIGHT, 0, 0, (uchar)4);", &[0x12, 0x34, 0x56]), [0x01, 0x23, 0x45]);
    assert_eq!(changed("BigEndian(); HexOperation(HEXOP_SHIFT_BLOCK_LEFT, 0, 0, (ushort)8);", &[1, 2, 3, 4, 9]), [2, 3, 4, 0, 9]);
    assert!(run("HexOperation(HEXOP_SHIFT_BLOCK_LEFT, 0, 0, (uchar)9);", &[1], &options()).fault.is_some());
}

/// Two ways of writing that C has not, and that scripts use.
#[test]
fn a_value_is_given_in_the_middle_of_a_question()
{
    let script = "int twice(int x) { return x * 2; } int a, b; if (0 != a = twice(4)) Printf(\"%d \", a); a < 9 ? a = 1 : b = 2; a > 5 ? a = 1 : b = 2; Printf(\"%d %d\", a, b);";
    assert_eq!(notes(&run(script, &[], &options())).concat(), "8 1 2");
}

#[test]
fn a_line_of_text_is_put_in_place_of_another()
{
    assert_eq!(changed("TextWriteLine(\"longer\", 1, false);", b"a\r\nb\r\nc"), b"a\r\nlonger\r\nc");
    assert_eq!(changed("TextWriteLine(\"x\\n\", 0); TextWriteLine(\"y\", 2, false);", b"a\r\nb\r\nc"), b"x\nb\r\ny");
}

#[test]
fn a_script_opens_only_the_files_that_it_was_given()
{
    let script = r#"
string name = InputOpenFileName("Second file");
int first = GetFileNum(), second = FileOpen(name);
if (second < 0) { Printf("none"); Exit(1); }
int size = FileSize();
uchar all[size];
ReadBytes(all, 0, size);
WriteByte(0, 0);
FileSelect(first);
WriteBytes(all, FileSize(), size);
FPrintf(first, "<%d>", size);
"#;
    let given = crate::MadeFile { name: "D:\\second.bin".to_string(), bytes: vec![7, 8] };
    let allowed = RunOptions { answers: vec!["d:\\second.bin".to_string()], other_files: vec![given], ..options() };
    let outcome = run(script, &[1, 2, 3, 4], &allowed);
    assert_eq!((outcome.fault.clone(), outcome.written.as_deref()), (None, Some(&b"<2>\x04\x07\x08"[..])));
    assert!(outcome.made.is_empty(), "what was changed in the other file was not saved");
    let other = RunOptions { answers: vec!["C:\\secret.txt".to_string()], ..allowed };
    let refused = run(script, &[1], &other);
    assert_eq!(refused.written, None);
    assert!(refused.messages.iter().any(|message| return message.text.contains("secret.txt")), "{:?}", refused.messages);
}

#[test]
fn random_numbers_are_the_same_again_after_the_same_seed()
{
    let script = "int i; SRand(5); for (i = 0; i < 4; i++) Printf(\"%d,\", Random(100)); Printf(\"%d\", Random(1));";
    let first = notes(&run(script, &[], &options())).concat();
    assert_eq!(notes(&run(script, &[], &options())).concat(), first);
    let numbers: Vec<u32> = first.split(',').map(|number| return number.parse().expect("a number")).collect();
    assert!(numbers.iter().all(|number| return *number < 100) && numbers[4] == 0, "{first}");
}

#[test]
fn a_script_that_asks_without_end_is_stopped()
{
    let outcome = run("int n; while (n = InputNumber(\"Tag\", \"Which?\", \"\")) { if (n > 5) break; }", &[], &options());
    assert!(outcome.fault.is_some_and(|fault| return fault.to_string().contains("questions")));
    assert_eq!(notes(&run("if (InputNumber(\"a\", \"b\", \"x\") == BAD_VALUE) Printf(\"bad\");", &[], &options())), ["bad"]);
}

/// A template that a script finds by its name, as one that lies on the computer.
struct OneTemplate;

impl crate::Includes for OneTemplate
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        return (path == "Heads.bt").then(|| return HEADS.to_string());
    }
}

const HEADS: &str = "typedef struct { ushort size; uchar data[size]; } Head; BigEndian(); Head first; LittleEndian(); local int count = 1; Head second;";

fn with_template(text: &str, first: Option<(&str, &str)>, bytes: &[u8]) -> Outcome
{
    let script = Template::parse_script(text, first, &OneTemplate).unwrap_or_else(|fault| panic!("{fault}\n{text}"));
    return script.run(&bytes, &options());
}

#[test]
fn a_script_uses_the_fields_that_a_template_found()
{
    let bytes = [0, 1, 0xAA, 2, 0, 0xBB, 0xCC];
    let use_it = "int i; for (i = 0; i < second.size; i++) second.data[i] = second.data[i] + 1; first.size = 0x0102; Printf(\"%d at %d of %d\", sizeof(second), startof(second), count);";
    for (script, first) in [
        (format!("RunTemplate(\"C:\\\\010 Templates\\\\Heads.bt\"); {use_it}"), None),
        (format!("void find() {{ RunTemplate(\"Heads.bt\", true); }} find(); {use_it}"), None),
        (use_it.to_string(), Some(("Heads.bt", HEADS))),
    ]
    {
        let outcome = with_template(&script, first, &bytes);
        assert_eq!((outcome.fault.clone(), notes(&outcome)), (None, vec!["4 at 3 of 1"]), "{script}");
        assert_eq!(outcome.written.as_deref(), Some(&[1, 2, 0xAA, 2, 0, 0xBC, 0xCD][..]), "{script}");
    }
}

#[test]
fn a_template_that_is_not_there_is_named()
{
    let outcome = with_template("if (RunTemplate(\"None.bt\") < 0) Printf(\"none\");", None, &[1]);
    assert_eq!(notes(&outcome), ["none"]);
    assert!(outcome.messages.iter().any(|message| return message.text.contains("None.bt")), "{:?}", outcome.messages);
    let wrong = Template::parse_script("Printf(\"x\");", Some(("Broken.bt", "struct {")), &OneTemplate).expect_err("it cannot be read");
    assert!(wrong.to_string().contains("Broken.bt"), "{wrong}");
}

#[test]
fn what_is_found_is_replaced_everywhere()
{
    assert_eq!(changed("ReplaceAll(\"ab\", \"xyz\");", b"ab-ab-a"), b"xyz-xyz-a");
    assert_eq!(changed("ReplaceAll(\"abc\", \"x\", true, false, 0, 0.0, 1, 0, 0, true);", b"-abc-"), b"-x\0\0-");
    assert_eq!(changed("ReplaceAll((ushort)0x0201, (ushort)0x0909);", &[1, 2, 1, 2, 1]), [9, 9, 9, 9, 1]);
    let count = run("Printf(\"%d\", ReplaceAll(\"a\", \"b\", 1, 0, 0, 0.0, 1, 1, 2));", b"aaaa", &options());
    assert_eq!((notes(&count), count.written.as_deref()), (vec!["2"], Some(&b"abba"[..])));
}

#[test]
fn a_script_makes_files_of_its_own()
{
    let script = r#"
int source = GetFileNum(), made = FileNew();
WriteString(0, "first");
FileSelect(source);
uchar byte = ReadUByte(0);
FileSelect(made);
WriteUByte(FileSize(), byte);
FileSave("D:\\out\\one.txt");
FileClose();
FileNew("Text");
WriteString(0, "left open");
FileSelect(source);
Printf("%d of %d, %s", FileSize(), FileCount(), FileNameGetBase(GetFileName()));
FileSaveRange("part.bin", 1, 2);
"#;
    let outcome = run(script, &[0x21, 2, 3], &options());
    assert_eq!(outcome.fault, None);
    let made: Vec<(&str, &[u8])> = outcome.made.iter().map(|made| return (made.name.as_str(), made.bytes.as_slice())).collect();
    assert_eq!(made, [("D:\\out\\one.txt", &b"first!"[..]), ("part.bin", &[2, 3]), ("", b"left open")]);
    assert_eq!(notes(&outcome), ["3 of 2, one.b"]);
    assert_eq!(outcome.written, None, "the file itself was only read");
}

#[test]
fn a_file_that_is_saved_under_another_name_stays_as_it_was()
{
    let outcome = run("WriteByte(0, 9); FileSave(\"copy.bin\");", &[1, 2], &options());
    assert_eq!(outcome.written, None);
    assert_eq!(outcome.made[0].bytes, [9, 2]);
    assert_eq!(changed("WriteByte(0, 9); FileSave();", &[1, 2]), [9, 2]);
}

#[test]
fn the_clipboard_and_what_is_marked_belong_to_the_script()
{
    let marked = RunOptions { selection: 1..3, ..options() };
    let outcome = run("CutToClipboard(); SetCursorPos(0); PasteFromClipboard(); SetSelection(1, 2);", &[1, 2, 3, 4], &marked);
    assert_eq!(outcome.written.as_deref(), Some(&[2, 3, 1, 4][..]));
    assert_eq!((outcome.clipboard.as_deref(), outcome.selection), (Some(&[2, 3][..]), 1..3));
    let text = run("string s; SPrintf(s, \"db %02Xh\", ReadUByte(0)); CopyStringToClipboard(s);", &[0x90], &options());
    assert_eq!(text.clipboard.as_deref(), Some(&b"db 90h"[..]));
}

#[test]
fn questions_have_the_answers_that_were_given()
{
    let script = r#"
if (MessageBox(idYes | idNo, "Sure", "Change %d bytes?", 3) == idYes) WriteByte(0, 1);
int which = InputRadioButtonBox("Which", "One of", 0, "first", "second", "third");
WriteByte(1, which);
string name = InputSaveFileName("Save as", "All files (*)", "", "txt");
FileSaveRange(name, 0, 1);
"#;
    let given = |answers: &[&str]| return RunOptions { answers: answers.iter().map(ToString::to_string).collect(), ..options() };
    let all = run(script, &[0; 2], &given(&["yes", "Second", "mine.txt"]));
    assert_eq!((all.written.as_deref(), all.made[0].name.as_str()), (Some(&[1, 1][..]), "mine.txt"));
    let none = run(script, &[0; 2], &given(&["no", "2"]));
    assert_eq!((none.written.as_deref(), none.made[0].name.as_str()), (Some(&[0, 2][..]), "new file.txt"));
    let asked: Vec<&str> = none.questions.iter().map(|question| return question.text.as_str()).collect();
    assert_eq!(asked, ["Change 3 bytes? (no, yes)", "Which (first, second, third)", "Save as"]);
}

/// A structure in a script is kept in the script, and one in a template is the file.
#[test]
fn a_template_that_may_change_the_file_does_so_through_its_fields()
{
    let text = "typedef struct { ushort kind; uchar list[2]; } Head; Head head; head.kind = 0x0102; head.list[1] = 7;";
    let template = Template::parse(text, Dialect::Template, &NoIncludes).expect("a template");
    let bytes = [0_u8, 0, 5, 6];
    assert_eq!(template.run(&&bytes[..], &options()).written.as_deref(), Some(&[2, 1, 5, 7][..]));
    let only_looking = template.run(&&bytes[..], &RunOptions::default());
    assert_eq!(only_looking.written, None);
    assert!(only_looking.messages.iter().any(|message| return message.text.contains("left out")), "{:?}", only_looking.messages);
    let script = run(&format!("{text} Printf(\"%d %d\", head.kind, FTell());"), &bytes, &options());
    assert_eq!((notes(&script), script.written.as_deref()), (vec!["258 0"], None));
}

#[test]
fn a_script_that_may_not_change_anything_says_so()
{
    let outcome = run("WriteByte(0, 1); FileNew(); HexOperation(HEXOP_ADD, 0, 0, (uchar)1); InsertBytes(0, 4);", &[0; 2], &RunOptions::default());
    assert_eq!((outcome.written, outcome.made.len()), (None, 0));
    assert_eq!(outcome.messages.len(), 1, "{:?}", outcome.messages);
}

#[test]
fn a_script_cannot_make_more_than_there_is_room_for()
{
    for endless in ["while (1) InsertBytes(0, 0x100000);", "while (1) FileNew();", "WriteByte(0x7FFFFFFFFFFF, 1);", "int i; while (1) { FileSaveRange(Str(\"%d\", i), 0, 1); i++; }"]
    {
        assert!(run(endless, &[0; 2], &options()).fault.is_some(), "{endless}");
    }
}

/// So deep that the usual stack is not enough, and the script is run a second time on a larger one.
#[test]
fn a_second_run_on_a_larger_stack_does_not_change_the_file_twice()
{
    let script = "void deeper(int depth) { if (depth > 0) { WriteByte(0, ReadByte(0) + 1); deeper(depth - 1); } } deeper(100);";
    assert_eq!(changed(script, &[0]), [100]);
}
