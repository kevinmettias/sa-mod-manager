use super::decode_response;
use crate::MapImage;

/// Two pictures of one and of two pixels, as they lie in a module's memory.
const MEMORY: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

fn icon(name: &str, size: [u32; 2], at: [u32; 2]) -> String
{
    let ([width, height], [start, length]) = (size, at);
    return format!(r#"{{"name":"{name}","width":{width},"height":{height},"rgba_ptr":{start},"rgba_len":{length}}}"#);
}

fn answer(icons: &[String]) -> String
{
    return format!(r#"{{"icons":[{}]}}"#, icons.join(","));
}

#[test]
fn every_icon_is_copied_out_of_the_module_memory_by_its_name()
{
    let given = answer(&[icon("shop", [1, 1], [0, 4]), icon("home", [2, 1], [4, 8])]);
    let icons = decode_response(&given, None, Some(&MEMORY)).expect("the answer is read").expect("icons");
    assert_eq!(icons.keys().map(String::as_str).collect::<Vec<_>>(), ["home", "shop"]);
    assert_eq!(icons.get("home"), Some(&MapImage { width: 2, height: 1, rgba: vec![5, 6, 7, 8, 9, 10, 11, 12] }));
    assert_eq!(icons.get("shop"), Some(&MapImage { width: 1, height: 1, rgba: vec![1, 2, 3, 4] }));
    let asked = decode_response(&given, Some(&["shop", "gym"]), Some(&MEMORY)).expect("the answer is read").expect("icons");
    assert_eq!(asked.keys().map(String::as_str).collect::<Vec<_>>(), ["shop"], "what was not asked for is dropped");
}

#[test]
fn a_game_without_icons_says_so_and_does_not_give_an_empty_list()
{
    assert_eq!(decode_response(r#"{"icons":null}"#, None, None), Ok(None));
    let error = decode_response(r#"{"icons":[]}"#, None, None).expect_err("refused");
    assert!(error.contains("no icons"), "{error}");
    let none_of_them = decode_response(r#"{"icons":[]}"#, Some(&["shop"]), None).expect("it has none of those").expect("a list");
    assert!(none_of_them.is_empty());
}

#[test]
fn an_answer_that_is_not_a_set_of_small_pictures_is_refused()
{
    let shop = || return icon("shop", [1, 1], [0, 4]);
    for (icons, reason) in [
        (vec![icon("shop", [513, 1], [0, 4])], "a side has 1 to 512"),
        (vec![icon("shop", [1, 0], [0, 0])], "a side has 1 to 512"),
        (vec![icon("shop", [2, 1], [0, 4])], "expected 8"),
        (vec![icon("shop", [1, 1], [9, 4])], "lies outside"),
        (vec![icon("Shop", [1, 1], [0, 4])], "lower case"),
        (vec![icon(" ", [1, 1], [0, 4])], "no name"),
        (vec![shop(), shop()], "there twice"),
        (vec![shop(); 2049], "more than the 2048"),
        (vec![r#"{"name":"shop","width":1,"height":1}"#.to_string()], "rgba_ptr"),
    ]
    {
        let error = decode_response(&answer(&icons), None, Some(&MEMORY)).expect_err("refused");
        assert!(error.contains(reason), "{reason}: {error}");
    }
}

#[test]
fn all_the_icons_together_have_a_largest_size()
{
    let side = 512_usize;
    let memory = vec![0_u8; side.saturating_mul(side).saturating_mul(4)];
    let length = u32::try_from(memory.len()).expect("a megabyte");
    let icons: Vec<String> = (0..65).map(|number| return icon(&format!("icon-{number}"), [512, 512], [0, length])).collect();
    let error = decode_response(&answer(&icons), None, Some(&memory)).expect_err("65 MB");
    assert!(error.contains("more than 64 MB"), "{error}");
}
