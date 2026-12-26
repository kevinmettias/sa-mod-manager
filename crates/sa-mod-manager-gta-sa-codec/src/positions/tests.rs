use super::*;

const OYSTER: &str = "gta-sa.oyster-positions";
const SNAPSHOT: &str = "gta-sa.snapshot-positions";
const STUNT_JUMP: &str = "gta-sa.stunt-jump-positions";

fn call_bytes(codec_id: &str, floats: &[f32], rest: &[u8]) -> Vec<u8>
{
    let call = SCRIPT_CALLS
        .iter()
        .find(|call| return call.codec_id == codec_id)
        .expect("known script codec");
    let mut bytes = call.opcode.to_le_bytes().to_vec();
    for value in floats
    {
        bytes.push(FLOAT_ARGUMENT);
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(rest);
    return bytes;
}

#[test]
fn script_positions_keep_the_script_order_and_skip_other_calls()
{
    let mut script = vec![0x58, 0x09, 0x00];
    script.extend(call_bytes(OYSTER, &[10.0, -20.5, 3.0], &[2, 0x98, 0x2E]));
    script.extend(call_bytes(SNAPSHOT, &[7.0, 8.0, 9.0], &[2, 0, 0]));
    // The same opcode bytes with an integer after the floats: not a pickup.
    script.extend(call_bytes(OYSTER, &[1.0, 1.0, 1.0], &[4, 0]));
    script.extend(call_bytes(OYSTER, &[-5.25, 6.0, 0.0], &[2, 0x9C, 0x2E]));
    script.extend(call_bytes(STUNT_JUMP, &[4.0; 15], &[5, 0xF4, 0x01]));
    // Cut short at the end of the file.
    script.extend(call_bytes(OYSTER, &[1.0, 1.0], &[]));
    let read = |path: &str| return (path == SCRIPT_FILE).then(|| return script.clone());
    let positions = |codec_id| return marker_positions(codec_id, &read).expect("positions");
    assert_eq!(positions(OYSTER), vec![[10.0, -20.5], [-5.25, 6.0]]);
    assert_eq!(positions(SNAPSHOT), vec![[7.0, 8.0]]);
    assert_eq!(positions(STUNT_JUMP), vec![[4.0, 4.0]]);
    assert_eq!(position_sources(OYSTER, &read).expect("sources"), vec![SCRIPT_FILE]);
    let error = marker_positions("gta-sa.horseshoe-positions", &read).expect_err("none placed");
    assert_eq!(error.to_string(), "`data/script/main.scm` creates no horseshoes");
}

/// A level with one definition file and two placement files. `flags` are the
/// flags of the model `spray`.
fn level(path: &str, flags: u32) -> Option<Vec<u8>>
{
    let text = match path
    {
        "data/gta.dat" =>
        {
            "# level\nIDE DATA\\A.IDE\nIPL DATA\\TWO.IPL\nIPL DATA\\ONE.IPL\n".to_string()
        }
        "DATA/A.IDE" => format!("objs\n7, spray, txd, 50, {flags}\n8, wall, txd, 50, 4\nend\n"),
        "DATA/ONE.IPL" =>
        {
            "inst\n7, spray, 0, 1.5, 2.5, 3, 0, 0, 0, 1, -1\nend\ncull\n7, 9, 9, 9, 9\nend\n"
                .to_string()
        }
        "DATA/TWO.IPL" =>
        {
            "inst\n8, wall, 0, 9, 9, 9, 0, 0, 0, 1, -1\n7, spray, 0, -4, 6, 3, 0, 0, 0, 1, -1\nend\n"
                .to_string()
        }
        _ => return None,
    };
    return Some(text.into_bytes());
}

#[test]
fn tag_positions_follow_the_level_file_and_the_model_flag()
{
    let read = |path: &str| return level(path, TAG_FLAG | 4);
    assert_eq!(marker_positions(TAG_CODEC, &read), Ok(vec![[-4.0, 6.0], [1.5, 2.5]]));
    assert_eq!(
        position_sources(TAG_CODEC, &read).expect("sources"),
        vec!["data/gta.dat", "DATA/A.IDE", "DATA/TWO.IPL", "DATA/ONE.IPL"]
    );
}

#[test]
fn an_install_without_the_collectibles_is_refused_with_the_reason()
{
    let refusal = |codec_id: &str, read: ReadFile<'_>| {
        return marker_positions(codec_id, read).expect_err("refused").to_string();
    };
    let nothing = |_: &str| return None;
    let error = refusal(TAG_CODEC, &nothing);
    assert!(error.contains("no readable `data/gta.dat`"), "{error}");
    let error = refusal(OYSTER, &nothing);
    assert!(error.contains("no readable `data/script/main.scm`"), "{error}");
    let error = refusal(TAG_CODEC, &|path| return level(path, 4));
    assert!(error.contains("is a gang tag"), "{error}");
    let error = refusal(TAG_CODEC, &|path| {
        return level(path, TAG_FLAG).filter(|_| return path != "DATA/ONE.IPL");
    });
    assert!(error.contains("no readable `DATA/ONE.IPL`"), "{error}");
    let error = refusal("gta-sa.seventh-positions", &nothing);
    assert!(error.contains("names no collectible") && error.contains(TAG_CODEC), "{error}");
}
