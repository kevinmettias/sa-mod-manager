//! The Saints Row: The Third codecs, as the package's module runs them.

use crate::adapter_codecs::CodecSet;
use crate::prelude::*;

fn temp_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr3-codecs-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create test root");
    return root;
}

fn align_up(value: usize, alignment: usize) -> usize
{
    let mask = alignment.saturating_sub(1);
    return value
        .saturating_add(mask)
        .checked_div(alignment)
        .unwrap_or(0)
        .saturating_mul(alignment);
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32)
{
    write_test(bytes, offset, &value.to_le_bytes());
}

/// Build an uncompressed synthetic VPP_PC v6 archive.
fn pack_v6(entries: &[(&str, &[u8])]) -> Vec<u8>
{
    let mut names = Vec::new();
    let mut name_offsets = Vec::new();
    for (name, _) in entries
    {
        name_offsets.push(u32::try_from(names.len()).expect("name offset fits"));
        names.extend_from_slice(name.as_bytes());
        names.push(0);
    }
    let index_size = entries.len().saturating_mul(24);
    let names_offset = align_up(0x800usize.saturating_add(index_size), 0x800);
    let data_offset = align_up(names_offset.saturating_add(names.len()), 0x800);
    let mut bodies = Vec::new();
    let mut body_offsets = Vec::new();
    for (_, data) in entries
    {
        let aligned = align_up(bodies.len(), 16);
        bodies.resize(aligned, 0);
        body_offsets.push(u32::try_from(bodies.len()).expect("body offset fits"));
        bodies.extend_from_slice(data);
    }
    let file_len = data_offset.saturating_add(bodies.len());
    let mut out = vec![0u8; file_len];
    write_u32(&mut out, 0, 0x5189_0ace);
    write_u32(&mut out, 4, 6);
    write_u32(&mut out, 0x154, u32::try_from(entries.len()).expect("count fits"));
    write_u32(&mut out, 0x158, u32::try_from(file_len).expect("size fits"));
    write_u32(&mut out, 0x15c, u32::try_from(index_size).expect("index fits"));
    write_u32(&mut out, 0x160, u32::try_from(names.len()).expect("names fit"));
    write_u32(&mut out, 0x164, u32::try_from(bodies.len()).expect("data fits"));
    write_u32(&mut out, 0x168, u32::MAX);
    for (index, (name_offset, body_offset, (_, data))) in name_offsets
        .iter()
        .zip(body_offsets.iter())
        .zip(entries.iter())
        .enumerate()
        .map(|(index, ((name_offset, body_offset), entry))| {
            (index, (*name_offset, *body_offset, entry))
        })
    {
        let row = 0x800usize.saturating_add(index.saturating_mul(24));
        write_u32(&mut out, row, name_offset);
        write_u32(&mut out, row.saturating_add(8), body_offset);
        write_u32(
            &mut out,
            row.saturating_add(12),
            u32::try_from(data.len()).expect("entry size fits"),
        );
        write_u32(&mut out, row.saturating_add(16), u32::MAX);
    }
    write_test(&mut out, names_offset, &names);
    write_test(&mut out, data_offset, &bodies);
    return out;
}

fn gekv_v13_header() -> Vec<u8>
{
    let mut header = vec![0u8; 0x76];
    write_test(&mut header, 0, b"GEKV");
    write_u32(&mut header, 4, 13);
    write_u32(&mut header, 8, 0x76);
    write_u32(&mut header, 0x0c, 8);
    write_test(&mut header, 0x20, &2u16.to_le_bytes());
    write_test(&mut header, 0x22, &2u16.to_le_bytes());
    write_test(&mut header, 0x24, &400u16.to_le_bytes());
    return header;
}

fn write_interface(root: &Path, archive: &[u8])
{
    let cache = root.join("packfiles").join("pc").join("cache");
    fs::create_dir_all(&cache).expect("create cache dir");
    fs::write(cache.join("interface.vpp_pc"), archive).expect("write archive");
}

#[test]
fn sr3_codecs_decode_real_vpp_v6_gekv_dxt1_map_texture()
{
    let root = temp_root("map");
    let header = gekv_v13_header();
    let mut pixels = vec![0u8; 8];
    write_test(&mut pixels, 0, &0xF800u16.to_le_bytes());
    write_interface(
        &root,
        &pack_v6(&[
            ("ui_map_world_city.cvbm_pc", &header),
            ("ui_map_world_city.gvbm_pc", &pixels),
        ]),
    );
    let codecs = CodecSet::of_bundled("saints-row-3-saves");
    let image = codecs
        .map_image(
            "saints-row-3-saves.vbm-pc",
            &root,
            None,
            Some("ui_map_world_city"),
        )
        .expect("decode map")
        .expect("image present");
    assert_eq!(image.width, 2);
    assert_eq!(image.height, 2);
    assert_eq!(image.rgba, vec![255, 0, 0, 255].repeat(4));
    assert!(
        codecs
            .source_identity(
                "saints-row-3-saves.vbm-pc",
                &root,
                None,
                Some("ui_map_world_city")
            )
            .expect("identity")
            .is_some()
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

/// The Remastered writes the saves of the original game, so both editions read
/// them with the package they share.
#[test]
fn both_editions_of_saints_row_3_read_their_saves_with_the_same_package()
{
    let packages = crate::package_store::platform_packages().expect("the bundled packages");
    for executable in ["SaintsRowTheThird.exe", "SRTTR.exe"]
    {
        let root = temp_root("editions");
        fs::write(root.join(executable), b"stub").expect("write the executable");
        let of_game = packages.for_game_root(&root);
        let owner = crate::save_layout::unique_package_layout(&of_game, "sr3save_00.sr3s_pc", 108_776)
            .expect("the layouts can be read")
            .map(|(record, _)| return record.id.clone());
        assert_eq!(owner.as_deref(), Some("saints-row-3-saves"), "{executable}");
        fs::remove_dir_all(&root).expect("remove test root");
    }
}

#[test]
fn sr3_codecs_refuse_compressed_or_missing_textures_with_reasons()
{
    let root = temp_root("errors");
    let codecs = CodecSet::of_bundled("saints-row-3-saves");
    let missing = codecs
        .map_image(
            "saints-row-3-saves.vbm-pc",
            &root,
            None,
            Some("ui_map_world_city"),
        )
        .expect_err("missing archive is reported");
    assert!(missing.to_string().contains("sandbox:"), "{missing}");

    let header = gekv_v13_header();
    let mut pixels = vec![0u8; 8];
    write_test(&mut pixels, 0, &0xF800u16.to_le_bytes());
    let valid = pack_v6(&[
        ("ui_map_world_city.cvbm_pc", &header),
        ("ui_map_world_city.gvbm_pc", &pixels),
    ]);
    let mut compressed = valid.clone();
    write_u32(&mut compressed, 0x168, 12);
    write_interface(&root, &compressed);
    let error = codecs
        .map_image(
            "saints-row-3-saves.vbm-pc",
            &root,
            None,
            Some("ui_map_world_city"),
        )
        .expect_err("compressed archive refused");
    assert!(error.to_string().contains("sandbox:"), "{error}");

    let mut compressed_entry = valid.clone();
    write_u32(&mut compressed_entry, 0x800usize.saturating_add(16), 12);
    write_interface(&root, &compressed_entry);
    let error = codecs
        .map_image(
            "saints-row-3-saves.vbm-pc",
            &root,
            None,
            Some("ui_map_world_city"),
        )
        .expect_err("compressed entry refused");
    assert!(error.to_string().contains("sandbox:"), "{error}");

    let missing_name = codecs
        .map_image("saints-row-3-saves.vbm-pc", &root, None, None)
        .expect_err("name is required");
    assert!(missing_name.to_string().contains("sandbox:"), "{missing_name}");
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn sr3_codecs_check_real_game_roots_when_requested()
{
    let Some(roots) = env::var_os("SA_MOD_MANAGER_REAL_SR3_ROOTS") else
    {
        eprintln!("sr3_codecs: skipped (SA_MOD_MANAGER_REAL_SR3_ROOTS is not set)");
        return;
    };
    let roots: Vec<PathBuf> = env::split_paths(&roots)
        .filter(|root| !root.as_os_str().is_empty())
        .collect();
    assert!(!roots.is_empty(), "SA_MOD_MANAGER_REAL_SR3_ROOTS has no roots");
    let codecs = CodecSet::of_bundled("saints-row-3-saves");
    for root in roots
    {
        let image = codecs
            .map_image(
                "saints-row-3-saves.vbm-pc",
                &root,
                None,
                Some("ui_map_world_city"),
            )
            .expect("decode SR3 map")
            .expect("map image present");
        println!(
            "sr3_codecs real check: {} map {}x{}",
            root.display(),
            image.width,
            image.height
        );
        assert_eq!(image.width, 2048);
        assert_eq!(image.height, 2048);
        assert_eq!(image.rgba.len(), 2048 * 2048 * 4);
    }
}

fn write_test(bytes: &mut [u8], offset: usize, data: &[u8])
{
    let end = offset.checked_add(data.len()).expect("range end fits");
    bytes
        .get_mut(offset..end)
        .expect("test buffer range")
        .copy_from_slice(data);
}
