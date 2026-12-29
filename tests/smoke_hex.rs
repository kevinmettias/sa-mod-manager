//! Smoke tests for `hex`: a file is looked at, changed, patched and put back by the real program.

#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

mod harness;

use harness::*;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Stdio;

fn out(root: &Path, args: &[&str]) -> String
{
    return String::from_utf8_lossy(&run(root, args).stdout).into_owned();
}

fn json(root: &Path, args: &[&str]) -> serde_json::Value
{
    let args: Vec<&str> = args.iter().copied().chain(["--json"]).collect();
    return serde_json::from_str(&out(root, &args)).expect("a JSON document");
}

fn refusal(root: &Path, args: &[&str]) -> String
{
    return String::from_utf8_lossy(&run_failing(root, args).stderr).into_owned();
}

#[test]
fn a_value_is_found_changed_and_taken_back()
{
    let root = temp_root("hex-change");
    let path = root.join("config.bin");
    let mut bytes = b"HEAD\0\0\0\0".to_vec();
    bytes.extend(1500i32.to_le_bytes());
    bytes.extend(b"a name\0");
    fs::write(&path, &bytes).expect("the file");
    let file = path.to_str().expect("a plain path");

    let shown = out(&root, &["hex", "show", file]);
    assert!(shown.contains("48 45 41 44") && shown.contains("HEAD"), "{shown}");
    assert_eq!(json(&root, &["hex", "find", file, "1500", "--type", "i32"])[0]["at"], 8);
    assert_eq!(json(&root, &["hex", "find", file, "48 ?? 41"])[0]["at"], 0);
    assert_eq!(json(&root, &["hex", "find", file, "A NAME", "--type", "text", "--any-case"])[0]["at"], 12);
    assert_eq!(json(&root, &["hex", "strings", file, "--shortest", "6"])[0]["text"], "a name");
    assert_eq!(json(&root, &["hex", "read", file, "--at", "8"])["at"], 8);

    let dry = out(&root, &["hex", "set", file, "i32:99", "--at", "0x8", "--dry-run"]);
    assert!(dry.contains("DC 05 00 00") && dry.contains("nothing was written"), "{dry}");
    assert_eq!(fs::read(&path).expect("the file"), bytes, "a dry run writes nothing");

    let written = out(&root, &["hex", "set", file, "i32:99", "--at", "0x8"]);
    let backup = written.lines().find_map(|line| return line.strip_prefix("backup: ")).expect("a backup is named");
    assert_eq!(fs::read(backup).expect("the backup"), bytes);
    assert_eq!(fs::read(&path).expect("the file")[8..12], 99i32.to_le_bytes());

    out(&root, &["hex", "undo", file]);
    assert_eq!(fs::read(&path).expect("the file"), bytes);
}

#[test]
fn a_change_goes_to_a_new_file_and_leaves_the_first_alone()
{
    let root = temp_root("hex-copy");
    let path = root.join("a.bin");
    fs::write(&path, b"one two two").expect("the file");
    let file = path.to_str().expect("a plain path");
    let copy = root.join("b.bin");
    let copy_name = copy.to_str().expect("a plain path");
    let refused = refusal(&root, &["hex", "replace", file, "two", "three", "--type", "text", "--out", copy_name]);
    assert!(refused.contains("2 times") && refused.contains("--all"), "{refused}");
    out(&root, &["hex", "replace", file, "two", "three", "--type", "text", "--all", "--out", copy_name]);
    assert_eq!(fs::read(&copy).expect("the copy"), b"one three three");
    assert_eq!(fs::read(&path).expect("the file"), b"one two two");
    assert!(refusal(&root, &["hex", "remove", file, "--at", "0", "--length", "4", "--out", copy_name]).contains("cannot create"));
    let moved = json(&root, &["hex", "compare", file, copy_name, "--moves"]);
    assert_eq!(moved[0]["first"]["at"], 5);
}

#[test]
fn a_patch_carries_a_change_from_one_copy_to_another()
{
    let root = temp_root("hex-patch");
    let paths = ["before.bin", "after.bin", "other.bin"].map(|name| return root.join(name));
    let mut bytes: Vec<u8> = (0..=255).cycle().take(5000).collect();
    fs::write(&paths[0], &bytes).expect("before");
    fs::write(&paths[2], &bytes).expect("other");
    bytes[1234] = 0x90;
    bytes[4000..4004].copy_from_slice(b"\xDE\xAD\xBE\xEF");
    fs::write(&paths[1], &bytes).expect("after");
    let [before, after, other] = paths.each_ref().map(|path| return path.to_str().expect("a plain path"));
    for name in ["change.bps", "change.ips", "change.ips32", "change.1337"]
    {
        let patch = root.join(name);
        let patch = patch.to_str().expect("a plain path");
        out(&root, &["hex", "patch", "make", before, after, "--out", patch]);
        let applied = out(&root, &["hex", "patch", "apply", other, patch]);
        assert!(applied.contains("000004D2"), "{name}: {applied}");
        assert_eq!(fs::read(&paths[2]).expect("patched"), bytes, "{name}");
        out(&root, &["hex", "undo", other]);
    }
    fs::write(&paths[2], b"something else").expect("other");
    let patch = root.join("change.bps");
    let refused = refusal(&root, &["hex", "patch", "apply", other, patch.to_str().expect("a plain path")]);
    assert!(refused.contains("change.bps"), "{refused}");
    assert_eq!(fs::read(&paths[2]).expect("other"), b"something else", "a patch for another file changes nothing");
}

#[test]
fn code_is_read_from_a_program_by_its_address_and_written_as_text()
{
    let root = temp_root("hex-code");
    let program = binary();
    let code = json(&root, &["hex", "code", program, "--limit", "8"]);
    assert_eq!(code["instructions"].as_array().map(Vec::len), Some(8));
    let address = code["instructions"][3]["at"].as_u64().expect("an address").to_string();
    let same = json(&root, &["hex", "code", program, "--address", &address, "--limit", "1"]);
    assert_eq!(same["instructions"][0]["text"], code["instructions"][3]["text"]);
    assert_eq!(out(&root, &["hex", "assemble", "mov eax, 1; ret"]).trim(), "B8 01 00 00 00 C3");
}

#[test]
fn the_tools_of_other_makers_are_listed_and_one_can_be_named()
{
    let root = temp_root("hex-tools");
    let ids = |found: &serde_json::Value| {
        return found.as_array().expect("a list").iter().map(|tool| return tool["id"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>();
    };
    let found = json(&root, &["hex", "tools"]);
    let known = ids(&found);
    assert!(known.len() >= 4, "{known:?}");
    let program = root.join("editor.exe");
    assert!(refusal(&root, &["hex", "tools", "--set", &known[0], "nowhere.exe"]).contains("is not a program"));
    fs::write(&program, b"").expect("a file");
    out(&root, &["hex", "tools", "--set", &known[0], program.to_str().expect("a plain path")]);
    assert!(json(&root, &["hex", "tools"])[0]["program"].as_str().expect("found").ends_with("editor.exe"));
    assert!(refusal(&root, &["hex", "tools", "--set", "nobody", "editor.exe"]).contains("no package describes"));
}

/// The command is done when the other program has begun, also for a script that reads what it says.
#[cfg(windows)]
#[test]
fn the_other_program_goes_on_alone()
{
    let root = temp_root("hex-tool-alone");
    let (still, program) = (root.join("still-open"), root.join("editor.cmd"));
    fs::write(&still, b"").expect("a mark");
    // It is open as long as the mark is there, and at the most for a minute.
    let script = "@for /l %%n in (1,1,60) do @if exist \"%~dp0still-open\" ping -n 2 127.0.0.1 >nul\r\n";
    fs::write(&program, script).expect("the other program");
    // Another tool than the one that the test beside this one points somewhere: they share their settings.
    let ids = json(&root, &["hex", "tools"]);
    let tool = ids[1]["id"].as_str().expect("a tool");
    out(&root, &["hex", "tools", "--set", tool, program.to_str().expect("a plain path")]);
    let begun = std::time::Instant::now();
    out(&root, &["hex", "open", program.to_str().expect("a plain path"), "--in", tool]);
    let taken = begun.elapsed();
    fs::remove_file(&still).expect("the mark goes");
    assert!(taken < std::time::Duration::from_secs(40), "the command waited for the program: {taken:?}");
}

#[test]
fn a_file_is_read_with_a_template_and_says_where_each_field_is()
{
    let root = temp_root("hex-template");
    fs::write(root.join("pairs.bin"), [b"PAIR".as_slice(), &2u32.to_le_bytes(), &[1, 0, 2, 0], &[3, 0, 4, 0]].concat()).expect("the file");
    fs::write(root.join("pair.pat"), "struct Pair { u16 one; u16 two; };").expect("what it shares");
    let pattern = "#include <pair.pat>\n#pragma magic [ 50 41 49 52 ] @ 0x00\nchar mark[4] @ 0;\nu32 count @ 4;\nPair pairs[count] @ 8;";
    fs::write(root.join("pairs.hexpat"), pattern).expect("the pattern");
    let binary = "LittleEndian();\nchar mark[4];\nuint count;\nstruct Pair { ushort one; ushort two; } pairs[count];";
    fs::write(root.join("pairs.bt"), binary).expect("the binary template");
    let (file, pattern, binary) = (root.join("pairs.bin"), root.join("pairs.hexpat"), root.join("pairs.bt"));
    let [file, pattern, binary] = [&file, &pattern, &binary].map(|path| return path.to_str().expect("a plain path"));
    for template in [pattern, binary]
    {
        let found = json(&root, &["hex", "template", file, "--with", template]);
        assert_eq!(found["fault"], serde_json::Value::Null, "{found}");
        let two = found["fields"].as_array().expect("fields").iter().filter(|field| return field["name"] == "two").map(|field| return (field["at"].clone(), field["value"].clone()));
        assert_eq!(two.collect::<Vec<_>>(), [(10.into(), "2".into()), (14.into(), "4".into())], "{template}: {found}");
    }
    let listed = out(&root, &["hex", "template", file, "--with", pattern, "--search", "count"]);
    assert!(listed.contains("count = 2") && !listed.contains("mark"), "{listed}");
    let by_value = out(&root, &["hex", "template", file, "--with", pattern, "--search", "pair"]);
    assert!(by_value.contains("char[4] mark = PAIR"), "a value is found as well: {by_value}");
    let by_name = out(&root, &["hex", "template", file, "--with", pattern, "--search", "two"]);
    assert!(by_name.contains("u16 pairs[1].two = 4"), "each has its whole name: {by_name}");
    let refused = refusal(&root, &["hex", "template", file, "--with", "no-such-template"]);
    assert!(refused.contains("there is no template"), "{refused}");
}

/// What a package knows about a save goes out as a template, and a template that is run finds the same.
#[test]
fn the_named_places_of_a_save_go_out_as_a_template_and_come_back()
{
    let root = temp_root("hex-template-export");
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let save = packages.join("saints-row-2").join("fixtures").join("progress_fixture.bbsave");
    let copy = root.join("sr2save_00.bbsave");
    fs::copy(save, &copy).expect("a copy of the sample save");
    let copy = copy.to_str().expect("a plain path");
    let packages = packages.display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str())];
    let read = |args: &[&str]| -> serde_json::Value {
        return serde_json::from_slice(&run_with_env(&root, args, &env).stdout).expect("a JSON document");
    };
    let known = read(&["hex", "fields", copy, "--json"]);
    let known = known.as_array().expect("the named places");
    assert!(known.len() > 100, "the package knows this save: {}", known.len());
    for format in ["hexpat", "bt"]
    {
        let template = root.join(format!("save.{format}"));
        let template = template.to_str().expect("a plain path");
        run_with_env(&root, &["hex", "template", copy, "--export", format, "--out", template], &env);
        let found = read(&["hex", "template", copy, "--with", template, "--limit", "1000000", "--json"]);
        assert_eq!(found["fault"], serde_json::Value::Null, "{format}");
        let places = |fields: &[serde_json::Value], at: &str| -> std::collections::BTreeSet<(u64, u64)> {
            let places = fields.iter().filter_map(|field| return Some((field[at].as_u64()?, field["length"].as_u64()?)));
            return places.filter(|(_, length)| return *length > 0).collect();
        };
        assert_eq!(places(found["fields"].as_array().expect("fields"), "at"), places(known, "offset"), "{format}");
    }
    // Names with a number in them make lists, whose columns have names as well.
    let lists = read(&["hex", "rows", copy, "--json"]);
    let list = lists.as_array().and_then(|lists| return lists.iter().max_by_key(|list| return list["length"].as_u64())).expect("a list");
    let name = list["name"].as_str().expect("a name");
    let table = read(&["hex", "rows", copy, "--search", name, "--all", "--limit", "1", "--json"]);
    assert_eq!((&table["from"], &table["count"]), (&list["from"], &list["count"]), "{name}");
    let named: Vec<&serde_json::Value> = table["columns"].as_array().expect("columns").iter().filter(|column| return column["name"].is_string()).collect();
    assert!(!named.is_empty(), "{table}");
    let is_known = |column: &serde_json::Value| {
        let at = table["from"].as_u64().unwrap_or(0) + column["offset"].as_u64().unwrap_or(0);
        return known.iter().any(|field| return field["offset"].as_u64() == Some(at) && field["length"] == column["length"]);
    };
    assert!(named.iter().all(|column| return is_known(column)), "{table}");
}

/// A small program of Windows itself, which is only read.
#[cfg(windows)]
#[test]
fn code_is_shown_with_what_it_speaks_of_and_found_by_what_it_uses()
{
    let root = temp_root("hex-uses");
    let windows = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).expect("Windows");
    let program = windows.join("System32").join("where.exe").display().to_string();
    let program = program.as_str();
    let code = json(&root, &["hex", "code", program, "--limit", "3000"]);
    let rows = code["instructions"].as_array().expect("instructions");
    let named = rows.iter().find(|row| return row["memory"].is_u64() && row["meaning"].as_str().is_some_and(|words| return words.contains('.') && !words.starts_with('"'))).expect("a function of Windows");
    let slot = named["memory"].to_string();
    let uses = json(&root, &["hex", "uses", program, "--address", &slot, "--limit", "100000"]);
    assert!(uses["uses"].as_array().expect("uses").iter().any(|used| return used["address"] == named["at"]), "{named}");
    assert!(refusal(&root, &["hex", "uses", program, "no such text in the whole program", "--type", "text"]).contains("is not in the program"));
    let text = root.join("text.txt");
    fs::write(&text, "only a text").expect("a file");
    assert!(refusal(&root, &["hex", "uses", text.to_str().expect("a plain path"), "--at", "0"]).contains("no Windows program"));
}

#[test]
fn something_is_found_in_all_files_of_a_folder_and_in_all_mods()
{
    let root = temp_root("hex-find-many");
    let folder = root.join("many");
    fs::create_dir_all(folder.join("deep")).expect("folders");
    fs::write(folder.join("one.asi"), b"--CARL--CARL").expect("a file");
    fs::write(folder.join("deep").join("two.txt"), b"carl").expect("a file");
    let place = folder.to_str().expect("a plain path");
    let told = out(&root, &["hex", "find", place, "carl", "--type", "text", "--any-case"]);
    assert!(told.contains("one.asi") && told.contains("two.txt") && told.contains("in 2 of 2 files"), "{told}");
    let found = json(&root, &["hex", "find", place, "CARL", "--type", "text", "--name", "*.asi", "--limit", "1"]);
    assert_eq!((&found["searched"], &found["files"][0]["places"][0]["at"], &found["files"][0]["has_more"]), (&1.into(), &2.into(), &true.into()), "{found}");
    assert!(out(&root, &["hex", "find", "--mods", "carl", "--type", "text", "--game", place]).contains("in 0 of 0 files"));
}

/// An archive of San Andreas: a list of its files, each in blocks of 2048 bytes behind it.
#[test]
fn a_place_in_an_archive_is_told_with_the_file_it_belongs_to()
{
    let root = temp_root("hex-find-archive");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("a game");
    let mods = root.join("cars");
    fs::create_dir_all(&mods).expect("a folder");
    let mut archive = b"VER2".to_vec();
    archive.extend(2_u32.to_le_bytes());
    for (block, name) in [(1_u32, "admiral.txd"), (2, "bobcat.dff")]
    {
        archive.extend(block.to_le_bytes());
        archive.extend([1_u16, 0].map(u16::to_le_bytes).concat());
        let mut own = name.as_bytes().to_vec();
        own.resize(24, 0);
        archive.extend(own);
    }
    archive.resize(3 * 2048, 0);
    archive[2 * 2048 + 0x40..2 * 2048 + 0x46].copy_from_slice(b"chrome");
    fs::write(mods.join("cars.img"), archive).expect("an archive");
    let (place, game) = (mods.to_str().expect("a plain path"), root.to_str().expect("a plain path"));
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages").display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str())];
    let told = run_with_env(&root, &["hex", "find", place, "chrome", "--type", "text", "--game", game], &env);
    let told = String::from_utf8_lossy(&told.stdout).into_owned();
    assert!(told.contains("in bobcat.dff at 40"), "{told}");
}

/// The letters of a made-up game: the small ones begin at 0x10, the large ones at 0x60.
#[test]
fn texts_in_letters_of_their_own_are_read_found_and_changed()
{
    let root = temp_root("hex-table");
    let [file, table] = ["text.dat", "game.tbl"].map(|name| return root.join(name).to_str().expect("a plain path").to_string());
    let hidden = |text: &str| return text.bytes().map(|letter| return if letter.is_ascii_lowercase() { letter - b'a' + 0x10 } else { letter - b'A' + 0x60 }).collect::<Vec<u8>>();
    fs::write(&file, [vec![0xEE; 40], hidden("Welcome"), vec![0xEE; 3], hidden("Liberty"), vec![0xEE; 20]].concat()).expect("a file");
    let told = out(&root, &["hex", "table", &file, "Liberty", "--out", &table]);
    assert!(told.contains("Liberty") && told.contains("written to"), "{told}");
    assert_eq!(json(&root, &["hex", "find", &file, "come", "--type", "text", "--table", &table])[0]["at"], 43);
    assert_eq!(json(&root, &["hex", "strings", &file, "--table", &table])[0]["text"], "Welcome");
    assert!(out(&root, &["hex", "show", &file, "--table", &table]).contains("Welc"));
    out(&root, &["hex", "set", &file, "Goodbye", "--at", "40", "--table", &table]);
    assert_eq!(fs::read(&file).expect("the file")[40..47], hidden("Goodbye"));
    assert!(refusal(&root, &["hex", "set", &file, "a-b", "--at", "40", "--table", &table]).contains("nothing for `-`"));
    assert!(refusal(&root, &["hex", "table", &file, "aa"]).contains("different letters"));
}

#[test]
fn a_file_is_cut_into_parts_and_joined_again()
{
    let root = temp_root("hex-parts");
    let [file, folder, whole] = ["one.bin", "parts", "whole.bin"].map(|name| return root.join(name).to_str().expect("a plain path").to_string());
    fs::write(&file, [1, 2, 3, 4, 5]).expect("a file");
    assert!(out(&root, &["hex", "split", &file, "--every", "2", "--files", &folder]).contains("3 parts"));
    let first = Path::new(&folder).join("one.bin.001").display().to_string();
    assert!(out(&root, &["hex", "join", &first, "--out", &whole]).contains("3 files with 5 bytes"));
    assert_eq!(fs::read(&whole).expect("the file"), [1, 2, 3, 4, 5]);
    let last = Path::new(&folder).join("one.bin.003").display().to_string();
    let other = root.join("other.bin").display().to_string();
    out(&root, &["hex", "join", &last, &first, "--out", &other]);
    assert_eq!(fs::read(&other).expect("the file"), [5, 1, 2]);
}

#[test]
fn a_script_changes_a_file_and_makes_others()
{
    let root = temp_root("hex-script");
    let [file, script, folder] = ["data.bin", "key.1sc", "made"].map(|name| return root.join(name).to_str().expect("a plain path").to_string());
    fs::write(&file, [1, 2, 3, 4]).expect("the file");
    let text = "int key = InputNumber(\"Key\", \"Which key?\", \"255\");\nHexOperation(HEXOP_BINARY_XOR, GetSelStart(), GetSelSize(), (uchar)key);\nFileSaveRange(\"C:\\\\part.bin\", 0, 2);\nPrintf(\"done with %d\", key);\n";
    fs::write(&script, text).expect("the script");
    let dry = out(&root, &["hex", "script", &file, &script, "--dry-run"]);
    assert!(dry.contains("asked: Which key? -> 255") && dry.contains("done with 255") && dry.contains("part.bin with 2 bytes"), "{dry}");
    assert_eq!(fs::read(&file).expect("the file"), [1, 2, 3, 4], "a dry run writes nothing");

    let told = out(&root, &["hex", "script", &file, &script, "--at", "1", "--length", "2", "--answer", "0x0F", "--files", &folder]);
    assert!(told.contains("written to") && told.contains("Which key? -> 0x0F"), "{told}");
    assert_eq!(fs::read(&file).expect("the file"), [1, 0x0D, 0x0C, 4]);
    assert_eq!(fs::read(Path::new(&folder).join("part.bin")).expect("the new file"), [1, 0x0D]);
    assert!(refusal(&root, &["hex", "script", &file, &script, "--files", &folder]).contains("there already"));
    out(&root, &["hex", "undo", &file]);
    assert_eq!(fs::read(&file).expect("the file"), [1, 2, 3, 4]);

    // With a template that runs first the script knows its fields.
    let template = root.join("parts.bt");
    fs::write(&template, "ushort first; ushort second;").expect("a template");
    fs::write(&script, "second = first;").expect("a script that needs it");
    out(&root, &["hex", "script", &file, &script, "--with", template.to_str().expect("a plain path")]);
    assert_eq!(fs::read(&file).expect("the file"), [1, 2, 1, 2]);
    out(&root, &["hex", "undo", &file]);

    fs::write(&script, "WriteByte(0, 9); ReadByte(100);").expect("a script with a fault");
    assert!(refusal(&root, &["hex", "script", &file, &script]).contains("nothing was changed"));
    assert_eq!(fs::read(&file).expect("the file"), [1, 2, 3, 4]);
    assert!(refusal(&root, &["hex", "template", &file, "--with", &script]).contains("is a script"));
}

/// A game does not load a save whose checksum is wrong, so an edit of its bytes brings the right one along.
#[test]
fn a_changed_save_keeps_a_checksum_that_fits()
{
    let root = temp_root("hex-checksum");
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages");
    let path = root.join("sr2save_00.bbsave");
    fs::copy(packages.join("saints-row-2").join("fixtures").join("progress_fixture.bbsave"), &path).expect("a copy of the sample save");
    let save = path.to_str().expect("a plain path");
    let packages = packages.display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str())];
    let first = fs::read(&path).expect("the save");
    let changed_places = || {
        let now = fs::read(&path).expect("the save");
        return first.iter().zip(&now).enumerate().filter(|(_, (old, new))| return old != new).map(|(at, _)| return at).collect::<Vec<_>>();
    };
    let set = |byte: u8, more: &[&str]| {
        let value = format!("u8:{byte}");
        let args: Vec<&str> = ["hex", "set", save, value.as_str(), "--at", "0x4000"].into_iter().chain(more.iter().copied()).collect();
        return String::from_utf8_lossy(&run_with_env(&root, &args, &env).stdout).into_owned();
    };
    let other = first[0x4000].wrapping_add(1);
    assert!(!set(other, &["--exact"]).contains("the checksum of the save"));
    assert_eq!(changed_places(), [0x4000], "only the byte that was asked for");
    set(first[0x4000], &["--exact"]);
    assert!(set(other, &[]).contains("the checksum of the save is set"));
    assert!(changed_places().len() > 1, "the checksum changed with it");
    set(first[0x4000], &[]);
    assert_eq!(changed_places(), [0_usize; 0], "the same bytes have the same checksum as the game gave them");
}

/// What was found out about one file is of use for the next one.
#[test]
fn a_place_is_noted_and_the_notes_read_another_file()
{
    let root = temp_root("hex-notes");
    let [first, second, template] = ["first.bin", "second.bin", "gold.hexpat"].map(|name| return root.join(name).to_str().expect("a plain path").to_string());
    fs::write(&first, [&[0; 4][..], &1500_i32.to_le_bytes(), b"Carl"].concat()).expect("a file");
    fs::write(&second, [&[0; 4][..], &72_i32.to_le_bytes(), b"Gash"].concat()).expect("another file");
    assert!(out(&root, &["hex", "note", &first, "gold", "--at", "4", "--type", "i32", "--note", "what he has"]).contains("gold = 1500"));
    out(&root, &["hex", "note", &first, "name", "--at", "8", "--type", "text", "--length", "4"]);
    assert!(refusal(&root, &["hex", "note", &first, "far", "--at", "100", "--type", "i32"]).contains("no 4 bytes"));
    let noted = json(&root, &["hex", "notes", &first]);
    assert_eq!((noted[0]["name"].as_str(), noted[0]["value"].as_str(), noted[0]["note"].as_str()), (Some("gold"), Some("1500"), Some("what he has")), "{noted}");
    assert_eq!(json(&root, &["hex", "notes", &second]), serde_json::json!([]), "the notes are about one file");
    out(&root, &["hex", "notes", &first, "--export", "hexpat", "--out", &template]);
    let read = json(&root, &["hex", "template", &second, "--with", &template]);
    let values: Vec<_> = read["fields"].as_array().expect("fields").iter().filter_map(|field| return field["value"].as_str()).collect();
    assert_eq!(values, ["72", "Gash"], "{read}");
    out(&root, &["hex", "note", &first, "gold", "--delete"]);
    assert_eq!(json(&root, &["hex", "notes", &first]).as_array().map(Vec::len), Some(1));
}

#[test]
fn files_inside_of_a_file_are_listed_and_taken_out()
{
    let root = temp_root("hex-inside");
    let mut sound = b"RIFF\x5C\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x22\x56\0\0".to_vec();
    sound.resize(100, 3);
    let whole = [&b"game data"[..], &sound, b"more of it", &sound].concat();
    let path = root.join("sounds.bin");
    fs::write(&path, &whole).expect("the file");
    let file = path.to_str().expect("a plain path");
    let found = json(&root, &["hex", "files", file]);
    assert_eq!((&found[0]["at"], &found[0]["length"], &found[0]["kind"], &found[0]["note"]), (&9.into(), &100.into(), &"wav".into(), &"22050 Hz, mono".into()), "{found}");
    assert_eq!(json(&root, &["hex", "files", file, "--search", "png"]), serde_json::json!([]));
    let folder = root.join("out");
    let told = out(&root, &["hex", "files", file, "--files", folder.to_str().expect("a plain path")]);
    assert!(told.contains("2 files written"), "{told}");
    assert_eq!(fs::read(folder.join("sounds-00000077.wav")).expect("the second"), sound);
    assert!(refusal(&root, &["hex", "files", file, "--files", folder.to_str().expect("a plain path")]).contains("there already"));

    // Two files of the same name in two folders, and one with nothing in it.
    let many = root.join("many");
    for name in ["one/x.bin", "two/x.bin"]
    {
        fs::create_dir_all(many.join(name).parent().expect("a folder")).expect("made");
        fs::write(many.join(name), &whole).expect("the file");
    }
    fs::write(many.join("empty.txt"), "nothing").expect("the file");
    let folder = many.to_str().expect("a plain path");
    let report = json(&root, &["hex", "files", folder]);
    assert_eq!((&report["searched"], report["in"].as_array().map(Vec::len)), (&3.into(), Some(2)), "{report}");
    assert_eq!(json(&root, &["hex", "files", folder, "--name", "*.txt"])["in"], serde_json::json!([]));
    let taken = root.join("taken");
    assert!(out(&root, &["hex", "files", folder, "--files", taken.to_str().expect("a plain path")]).contains("4 files written"));
    assert_eq!(fs::read(taken.join("two_x.bin-00000009.wav")).expect("one of them"), sound);
}

#[test]
fn a_checksum_is_found_and_kept_right_and_a_part_of_another_file_is_taken_over()
{
    let root = temp_root("hex-checksum");
    let name = |file: &str| return root.join(file).to_str().expect("a plain path").to_string();
    let (one, other) = (name("one.dat"), name("other.dat"));
    let content = |seed: u32| return (0..500_u32).map(|index| return u8::try_from((index * index + seed) % 251).expect("small")).collect::<Vec<u8>>();
    fs::write(&one, content(1)).expect("the file");
    fs::write(&other, content(9)).expect("the file");
    let rule = "crc32-jam 0x4..end at 0x0";
    for file in [&one, &other]
    {
        out(&root, &["hex", "checksum", file, "--set", rule]);
    }
    assert_eq!(json(&root, &["hex", "checksum", &one, &other])[0]["rule"], rule);
    assert!(refusal(&root, &["hex", "set", &one, "hex:77", "--at", "100", "--checksum", "sum32 0x4..end at 0x0"]).contains("is not how"));
    out(&root, &["hex", "set", &one, "hex:77", "--at", "100", "--checksum", rule]);
    assert_eq!(json(&root, &["hex", "checksum", &one])[0]["rule"], rule, "it still fits");
    // Four bytes of the other file, and the checksum that belongs to the whole.
    out(&root, &["hex", "take", &one, &other, "--at", "200", "--length", "4", "--checksum", rule]);
    let (now, there) = (fs::read(&one).expect("read"), fs::read(&other).expect("read"));
    assert_eq!((&now[200..204], now[204] == there[204]), (&there[200..204], false));
    assert_eq!(json(&root, &["hex", "checksum", &one])[0]["rule"], rule);
    out(&root, &["hex", "take", &one, &other]);
    assert_eq!(fs::read(&one).expect("read"), there);
    assert!(refusal(&root, &["hex", "take", &one, &other, "--search", "money"]).contains("no place of this file"));
}

#[test]
fn a_value_is_followed_through_two_saves()
{
    let root = temp_root("hex-follow");
    let save = |name: &str, money: i32, east: f32| {
        let mut bytes = vec![7; 300];
        bytes.splice(0x40..0x44, money.to_le_bytes());
        bytes.splice(0x80..0x84, east.to_le_bytes());
        let path = root.join(name);
        fs::write(&path, bytes).expect("the save");
        return path.to_str().expect("a plain path").to_string();
    };
    let (one, other) = (save("one.sav", 48_594, 12.5), save("other.sav", 1_200, -1687.25));
    let found = json(&root, &["hex", "follow", &one, "48594", &other, "1200"]);
    assert_eq!((found.as_array().map(Vec::len), &found[0]["at"], &found[0]["type"]), (Some(1), &0x40.into(), &"i32".into()), "{found}");
    let found = json(&root, &["hex", "follow", &one, "12.5", &other, "-1687.25"]);
    assert_eq!((&found[0]["at"], &found[0]["type"]), (&0x80.into(), &"f32".into()), "{found}");
    assert!(out(&root, &["hex", "follow", &one, "485.94", &other, "12"]).contains("kept 100 times as large"));
    assert!(out(&root, &["hex", "follow", &one, "48594", &other, "1201"]).contains("no place"));
    assert!(refusal(&root, &["hex", "follow", &one, "48594", &other]).contains("say what the value is in"));
    assert!(refusal(&root, &["hex", "follow", &one, "5", &other, "6", "--type", "text"]).contains("kind of number"));
}

#[test]
fn a_packed_part_is_taken_out_changed_and_put_back()
{
    let root = temp_root("hex-repack");
    // Packed without any gain: two marks, one block that is kept as it is, and Adler's sum.
    let packed = |content: &[u8]| {
        let length = u16::try_from(content.len()).expect("small");
        let (low, high) = content.iter().fold((1_u32, 0_u32), |(low, high), byte| {
            let low = (low + u32::from(*byte)) % 65_521;
            return (low, (high + low) % 65_521);
        });
        return [&[0x78, 0x01, 1], length.to_le_bytes().as_slice(), &(!length).to_le_bytes(), content, &((high << 16) | low).to_be_bytes()].concat();
    };
    let part = packed(&b"money=500;".repeat(30));
    let save = [&b"SAVE"[..], &u32::try_from(part.len()).expect("small").to_le_bytes(), &300_u32.to_be_bytes(), &part].concat();
    let path = root.join("slot.sav");
    fs::write(&path, &save).expect("the save");
    let file = path.to_str().expect("a plain path");
    let folder = root.join("out");
    out(&root, &["hex", "files", file, "--files", folder.to_str().expect("a plain path")]);
    let content = folder.join("slot-0000000C.txt");
    assert_eq!(fs::read(&content).expect("unpacked").len(), 300);
    fs::write(&content, b"money=99999;".repeat(30)).expect("changed");
    let name = content.to_str().expect("a plain path");
    let told = out(&root, &["hex", "repack", file, name, "--at", "0xC"]);
    assert!(told.contains("4 (packed), 8 (unpacked)"), "{told}");
    let found = json(&root, &["hex", "files", file]);
    assert_eq!((&found[0]["at"], &found[0]["unpacked_length"]), (&12.into(), &360.into()), "{found}");
    let written = fs::read(&path).expect("read");
    assert_eq!((written[8..12].to_vec(), u64::from(u32::from_le_bytes(written[4..8].try_into().expect("four")))), (360_u32.to_be_bytes().to_vec(), found[0]["length"].as_u64().expect("a length")));
    assert!(refusal(&root, &["hex", "repack", file, name, "--at", "3"]).contains("no packed part"));
}

#[test]
fn a_key_that_lies_over_a_file_is_found_and_taken_off()
{
    let root = temp_root("hex-key");
    let plain: Vec<u8> = (0..3000_u32).flat_map(|number| return if number % 3 == 0 { [0; 4] } else { (number * 7 % 900).to_le_bytes() }).collect();
    let key = [0x13, 0x37, 0xC0, 0xDE, 0x55];
    let hidden: Vec<u8> = plain.iter().zip(key.iter().cycle()).map(|(byte, key)| return byte ^ key).collect();
    let (path, other) = (root.join("slot.sav"), root.join("plain.sav"));
    fs::write(&path, &hidden).expect("the save");
    let (file, out_name) = (path.to_str().expect("a plain path"), other.to_str().expect("a plain path"));
    let found = json(&root, &["hex", "key", file]);
    assert_eq!((&found["key"], &found["from"]), (&"13 37 C0 DE 55".into(), &0.into()), "{found}");
    out(&root, &["hex", "change", file, "xor", "--with", "13 37 C0 DE 55", "--at", "0", "--out", out_name]);
    assert_eq!(fs::read(&other).expect("the plain one"), plain);
    assert!(out(&root, &["hex", "key", out_name]).contains("no key lies over it"));
    assert_eq!(json(&root, &["hex", "key", out_name]), serde_json::Value::Null);
}

#[test]
fn a_list_of_equal_records_is_shown_as_a_table()
{
    let root = temp_root("hex-rows");
    let mut save = vec![0xEE; 200];
    save.extend(12_u32.to_le_bytes());
    for index in 0..12_u32
    {
        save.extend((100 + index).to_le_bytes());
        save.extend((index * 700 + 90_000).to_le_bytes());
        save.extend([0; 8]);
    }
    save.extend(vec![0xDD; 300]);
    let path = root.join("some.sav");
    fs::write(&path, &save).expect("the save");
    let file = path.to_str().expect("a plain path");
    let found = json(&root, &["hex", "rows", file, "--at", "300"]);
    assert_eq!((&found["from"], &found["length"], &found["count"], &found["has_count"]), (&204.into(), &16.into(), &12.into(), &true.into()), "{found}");
    assert_eq!(found["rows"][3]["cells"], serde_json::json!(["103", "92100"]));
    let shown = out(&root, &["hex", "rows", file, "--at", "204", "--every", "16", "--length", "5"]);
    assert!(shown.starts_with("5 records of 16 bytes from 0xcc on") && shown.contains("2 columns are the same"), "{shown}");
    assert!(refusal(&root, &["hex", "rows", file]).contains("--at says where"));
}

#[test]
fn the_values_of_a_list_are_changed_here_and_in_a_spreadsheet()
{
    let root = temp_root("hex-rows-changed");
    let mut save = vec![0xEE; 200];
    for index in 0..12_u32
    {
        save.extend((100 + index).to_le_bytes());
        save.extend((index * 700 + 90_000).to_le_bytes());
        save.extend([0; 8]);
    }
    // An empty place at its end.
    save.extend([0; 16]);
    let path = root.join("some.sav");
    fs::write(&path, &save).expect("the save");
    let file = path.to_str().expect("a plain path");
    let list = ["hex", "rows", file, "--at", "200", "--every", "16", "--length", "13"];
    let with = |more: &[&str]| return out(&root, &[list.as_slice(), more].concat());
    let second = |row: usize| return u32::from_le_bytes(fs::read(&path).expect("the save")[204 + row * 16..208 + row * 16].try_into().expect("four"));
    let dry = with(&["--set", "+4=5", "--dry-run"]);
    assert!(dry.contains("12 of 13 records change") && dry.contains("1 is empty and left alone") && dry.contains("nothing was written"), "{dry}");
    with(&["--set", "+4=777", "--row", "2..3"]);
    assert_eq!([0, 1, 2, 3].map(second), [90_000, 777, 777, 92_100]);
    let table = root.join("list.csv");
    let table_name = table.to_str().expect("a plain path");
    with(&["--export", "csv", "--out", table_name]);
    let text = fs::read_to_string(&table).expect("the table");
    assert!(text.starts_with("record,at,i32 +0,i32 +4\n1,0xC8,100,90000\n2,0xD8,101,777\n"), "{text}");
    fs::write(&table, text.replace("101,777", "101,42")).expect("changed");
    let taken = out(&root, &["hex", "rows", file, "--import", table_name]);
    assert!(taken.contains("1 values are different"), "{taken}");
    assert_eq!([1, 2].map(second), [42, 777]);
    let refused = |more: &[&str]| return refusal(&root, &[list.as_slice(), more].concat());
    assert!(refused(&["--set", "+5=1"]).contains("there are +0, +4"));
    assert!(refused(&["--set", "+4=1", "--row", "14"]).contains("only 13 records"));
    assert!(refused(&["--set", "+4=1", "--row", "0"]).contains("the first is 1"));
    assert!(refused(&["--set", "4"]).contains("such as +8=1000"));
    let read = with(&["--as", "+4=u16", "--row", "1"]);
    assert!(read.contains("+4") && read.contains("+6") && read.contains("u16"), "{read}");
}

/// From a save that nobody knows to one whose changes are told by name.
#[test]
fn a_list_is_described_and_its_template_reads_another_save()
{
    let root = temp_root("hex-described");
    let save = |name: &str, health: u32| {
        let mut save = vec![0xEE; 200];
        for index in 0..12_u32
        {
            save.extend((100 + index).to_le_bytes());
            save.extend(if index == 7 { health } else { 90_000 + index }.to_le_bytes());
            save.extend([0; 8]);
        }
        let path = root.join(name);
        fs::write(&path, save).expect("a save");
        return path.to_str().expect("a plain path").to_string();
    };
    let (one, two) = (save("one.sav", 5), save("two.sav", 6));
    let list = ["hex", "rows", one.as_str(), "--at", "200", "--every", "16", "--length", "12"];
    assert!(refusal(&root, &[list.as_slice(), &["--name", "+5=health"]].concat()).contains("no column is called `+5`"));
    out(&root, &[list.as_slice(), &["--as", "+0=u32", "--name", "+0=model,+4=health", "--note", "cars"]].concat());
    // It is known by its name from now on, and so are its columns.
    let known = json(&root, &["hex", "rows", &one]);
    assert_eq!((&known[0]["name"], &known[0]["count"]), (&"cars".into(), &12.into()), "{known}");
    assert!(out(&root, &["hex", "rows", &one, "--search", "cars", "--set", "health=9", "--row", "2", "--dry-run"]).contains("1 of 12 records change"));
    assert!(out(&root, &["hex", "notes", &one]).contains("cars: 12 records  model, health"));
    for ending in ["hexpat", "bt"]
    {
        let template = root.join(format!("cars.{ending}"));
        let template = template.to_str().expect("a plain path");
        out(&root, &["hex", "notes", &one, "--export", ending, "--out", template]);
        let told = out(&root, &["hex", "compare", &one, &two, "--with", template]);
        assert!(told.contains("cars[7].health  5 -> 6\n1 values differ"), "{ending}: {told}");
    }
    out(&root, &["hex", "note", &one, "cars", "--delete"]);
    assert!(out(&root, &["hex", "notes", &one]).contains("0 notes"));
}

#[test]
fn a_field_that_a_template_finds_is_changed_by_its_name()
{
    let root = temp_root("hex-template-set");
    let path = root.join("some.sav");
    fs::write(&path, [2, 0, 100, 0, 60, 0, 1]).expect("the save");
    let template = root.join("made.hexpat");
    fs::write(&template, "enum Gang : u8 { Grove = 1, Ballas = 5 };\nstruct Man { u16 health; };\nstruct All { u16 count; Man men[count]; Gang gang; };\nAll all @ 0;").expect("the template");
    let (file, with) = (path.to_str().expect("a plain path"), template.to_str().expect("a plain path"));
    let told = out(&root, &["hex", "template", file, "--with", with, "--set", "men[1].health=999"]);
    assert!(told.contains("all.men[1].health was 60"), "{told}");
    out(&root, &["hex", "template", file, "--with", with, "--set", "gang=Ballas"]);
    assert_eq!(fs::read(&path).expect("the save"), [2, 0, 100, 0, 0xE7, 3, 5]);
    out(&root, &["hex", "undo", file]);
    assert_eq!(fs::read(&path).expect("the save")[6], 1);
    let refused = |set: &str| return refusal(&root, &["hex", "template", file, "--with", with, "--set", set]);
    assert!(refused("health=1").contains("all.men[0].health, all.men[1].health"));
    assert!(refused("money=1").contains("no field called `money`"));
    assert!(refused("gang=Police").contains("Grove, Ballas"));
}

#[test]
fn two_saves_are_compared_by_the_names_of_a_template()
{
    let root = temp_root("hex-compare-named");
    let template = root.join("made.hexpat");
    fs::write(&template, "struct Man { u16 health; u8 gang; };\nstruct All { u8 count; Man men[count]; u32 money; };\nAll all @ 0;").expect("the template");
    let save = |name: &str, men: &[[u8; 3]], money: u32| {
        let path = root.join(name);
        let count = u8::try_from(men.len()).expect("few");
        fs::write(&path, [vec![count], men.concat(), money.to_le_bytes().to_vec()].concat()).expect("a save");
        return path.to_str().expect("a plain path").to_string();
    };
    let (one, two) = (save("one.sav", &[[100, 0, 1]], 500), save("two.sav", &[[90, 0, 1], [80, 0, 5]], 450));
    let with = template.to_str().expect("a plain path");
    let told = out(&root, &["hex", "compare", &one, &two, "--with", with]);
    for line in ["all.men[0].health  100 -> 90", "00000007  all.money  500 -> 450", "all.men[1]  new -> 3 bytes", "4 values differ"]
    {
        assert!(told.contains(line), "{line}: {told}");
    }
    // Somebody has come before him, and he is still compared with himself.
    let three = save("three.sav", &[[80, 0, 5], [90, 0, 1]], 500);
    let told = out(&root, &["hex", "compare", &one, &three, "--with", with, "--search", "men"]);
    assert!(told.contains("all.men[0]  new -> 3 bytes") && told.contains("all.men[0].health, now all.men[1].health  100 -> 90"), "{told}");
    let found = json(&root, &["hex", "compare", &one, &two, "--with", with, "--limit", "1"]);
    assert_eq!((&found["count"], &found["differences"][0]["name"], &found["differences"][0]["second"]["value"]), (&4.into(), &"all.count".into(), &"2".into()), "{found}");
    assert!(out(&root, &["hex", "compare", &one, &two, "--with", with, "--search", "MONEY"]).ends_with("500 -> 450\n1 values differ\n"));
    assert!(out(&root, &["hex", "compare", &one, &one, "--with", with]).contains("the values are the same"));
}

#[test]
fn the_saves_of_a_game_are_watched()
{
    let root = temp_root("hex-watch");
    let path = root.join("slot.sav");
    let save = |clock: u8, money: i32| {
        let mut save = vec![7; 200];
        save[20] = clock;
        save.splice(100..104, money.to_le_bytes());
        return save;
    };
    fs::write(&path, save(1, 500)).expect("the save");
    let file = path.to_str().expect("a plain path");
    let mut command = manager_command(&root);
    command.args(["hex", "watch", file, "--idle", "1", "--for", "60"]).stdout(Stdio::piped());
    let mut watching = command.spawn().expect("it starts");
    let mut told = String::new();
    // Each save is written once the program has said that it waits for it, however slow the computer is just now.
    for line in BufReader::new(watching.stdout.take().expect("what it says")).lines()
    {
        let line = line.expect("a line");
        told.push_str(&line);
        told.push('\n');
        if line.contains("do nothing before you save")
        {
            fs::write(&path, save(2, 500)).expect("the next save");
        }
        if line.contains("left out from now on")
        {
            fs::write(&path, save(3, 900)).expect("the next save");
        }
        if line.contains("F4 01 -> 84 03")
        {
            watching.kill().expect("it is stopped");
        }
    }
    watching.wait().expect("it ends");
    assert!(told.contains("1 places change without anything being done"), "{told}");
    assert!(told.contains("00000064  F4 01 -> 84 03") && !told.contains("00000014  "), "{told}");
    assert!(refusal(&root, &["hex", "watch", root.to_str().expect("a plain path")]).contains("name a save"));
}
