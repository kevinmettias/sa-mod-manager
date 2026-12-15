//! Tests of Steam client discovery, library and app-manifest reading, and the workshop inventory.

use crate::prelude::{FixtureValue, PathBuf};
use std::env;
use std::fs;
use super::*;
use super::app_manifest::parse_app_state;
#[cfg(windows)]
use super::client_roots::registry_steam_roots;
use super::client_roots::steam_client_roots_from;
use super::game_status::steam_status_line;
use super::library_inventory::{collect_steam_library_roots_with, parse_library_paths};
use super::workshop_inventory::{parse_workshop_items, workshop_item_line};

/// Fixture values: the Steam status under judgment is what these name.
const SAMPLE_STATE_FLAGS: u64 = 4;
const SAMPLE_BUILD_ID: u64 = 9001;
const SAMPLE_UPDATED_UNIX: u64 = 1_766_000_000;
const SAMPLE_COUNT: usize = 2;
const SAMPLE_SMALL_BYTES: u64 = 10;
const SAMPLE_ITEM_UPDATED_UNIX: u64 = 5;
const SAMPLE_LARGE_BYTES: u64 = 20;
const SAMPLE_TOTAL_BYTES: u64 = 30;
const BACKSLASH_BYTE: u8 = 92;
const QUOTE_BYTE: u8 = 34;

#[test]
fn a_steam_client_installed_outside_program_files_is_found()
{
    // Steam is often installed on another drive (`D:\Steam`), and
    // Windows records where. Only Program Files and the local app data
    // folder were tried, so that client was never found: its library
    // list went unread, so installs in its other libraries went
    // undiscovered, the launch prompt could not find its config, and its
    // cloud saves were not snapshotted.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-steam-client-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let client = root.join("Steam");
    let library = root.join("SteamLibrary");
    fs::create_dir_all(client.join("steamapps")).fixture("the Steam client");
    fs::create_dir_all(&library).fixture("the other library");
    let escaped = library.display().to_string().replace('\\', "\\\\");
    fs::write(
        client.join("steamapps").join("libraryfolders.vdf"),
        format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{escaped}\"\n\t}}\n}}\n"),
    )
    .fixture("the client's library list");

    let clients = steam_client_roots_from(vec![client.clone()]);

    assert_eq!(clients.first(), Some(&client), "the recorded client comes first: {clients:?}");
    let libraries = collect_steam_library_roots_with(&[], &clients);
    assert!(libraries.iter().any(|found| is_same_path(found, &library)), "{libraries:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn the_steam_client_windows_records_leads_the_candidates()
{
    let reported = registry_steam_roots();
    assert!(reported.iter().all(|root| root.is_absolute()), "{reported:?}");
    if let Some(first) = reported.first()
    {
        let clients = steam_client_roots();
        assert!(clients.first().is_some_and(|client| is_same_path(client, first)), "{clients:?}");
    }
    println!("reported Steam clients: {reported:?}");
}

#[test]
fn a_game_folder_spelled_in_another_case_is_found_in_its_library()
{
    // Windows folders match whatever their case, and a game folder reaches
    // the manager spelled however it was typed (or as Steam's registry
    // spells it, in lowercase). Its library was matched against the folder
    // names on disk case-sensitively, so such a folder read as outside
    // Steam: its app id, workshop items and launch prompt were never found.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-steam-case-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("SteamLibrary").join("steamapps").join("common").join("GTA Test");
    fs::create_dir_all(&game).fixture("the installed game");
    let typed = PathBuf::from(game.display().to_string().to_lowercase());

    let library = steam_library_for(&typed);

    assert_eq!(
        library.as_ref().map(|library| library.install_folder.as_str()),
        Some("GTA Test"),
        "{}",
        typed.display()
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn app_state_ignores_nested_sections()
{
    let text = "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Probe Game\"\n\t\"UserConfig\"\n\t{\n\t\t\"name\"\t\t\"nested\"\n\t}\n\t\"InstalledDepots\"\n\t{\n\t\t\"42\"\n\t\t{\n\t\t\t\"installdir\"\t\t\"nested-depot\"\n\t\t}\n\t}\n}\n";
    let fields = parse_app_state(text);
    assert_eq!(fields.get("appid").map(String::as_str), Some("42"));
    assert_eq!(fields.get("name").map(String::as_str), Some("Probe Game"));
    assert_eq!(fields.get("stateflags").map(String::as_str), Some("4"));
    assert_eq!(
        fields.get("installdir").map(String::as_str),
        Some("Probe Game")
    );
}

#[test]
fn status_links_a_nested_game_root_to_its_manifest_and_workshop()
{
    let library = env::temp_dir().join(format!(
        "sa-mod-manager-steam-library-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    let common = library.join("steamapps").join("common").join("Probe Game");
    let root = common.join("nested");
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(
        library.join("steamapps").join("appmanifest_42.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"buildid\"\t\t\"9001\"\n\t\"LastUpdated\"\t\t\"1766000000\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
    )
    .fixture("write manifest");
    fs::create_dir_all(
        library
            .join("steamapps")
            .join("workshop")
            .join("content")
            .join("42")
            .join("1001"),
    )
    .fixture("create workshop fixture");

    let statuses = collect_steam_status(&[("probe".to_string(), root)]);
    assert_eq!(statuses.len(), 1);
    let status = statuses.first().expect("one status");
    assert_eq!(status.app_id.as_deref(), Some("42"));
    assert_eq!(status.name.as_deref(), Some("Probe Game"));
    assert_eq!(status.state_flags, Some(SAMPLE_STATE_FLAGS));
    assert_eq!(status.build_id, Some(SAMPLE_BUILD_ID));
    assert_eq!(status.last_updated, Some(SAMPLE_UPDATED_UNIX));
    assert_eq!(status.workshop_items, 1);
    assert!(status.library.is_some());
    fs::remove_dir_all(&library).fixture("remove fixture");
}

#[test]
fn a_root_outside_steam_is_reported_honestly()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-steam-plain-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let statuses = collect_steam_status(&[("plain".to_string(), root.clone())]);
    let status = statuses.first().expect("one status");
    assert!(status.library.is_none());
    assert!(status.app_id.is_none());
    assert!(steam_status_line(status).contains("not inside a Steam library"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn workshop_items_parse_only_the_installed_block()
{
    let text = "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"111\"\n\t\t{\n\t\t\t\"size\"\t\t\"10\"\n\t\t\t\"timeupdated\"\t\t\"5\"\n\t\t\t\"manifest\"\t\t\"m1\"\n\t\t}\n\t\t\"222\"\n\t\t{\n\t\t\t\"size\"\t\t\"20\"\n\t\t}\n\t}\n\t\"WorkshopItemDetails\"\n\t{\n\t\t\"999\"\n\t\t{\n\t\t\t\"size\"\t\t\"30\"\n\t\t}\n\t}\n}\n";
    let items = parse_workshop_items(text);
    assert_eq!(items.len(), SAMPLE_COUNT);
    let first = items.first().expect("item 111");
    let second = items.get(1).expect("item 222");
    assert_eq!(first.id, "111");
    assert_eq!(first.bytes, SAMPLE_SMALL_BYTES);
    assert_eq!(first.updated_unix, SAMPLE_ITEM_UPDATED_UNIX);
    assert_eq!(first.manifest.as_deref(), Some("m1"));
    assert_eq!(second.id, "222");
    assert_eq!(second.bytes, SAMPLE_LARGE_BYTES);
}

#[test]
fn workshop_inventory_marks_downloaded_content()
{
    let library = env::temp_dir().join(format!(
        "sa-mod-manager-workshop-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    let workshop = library.join("steamapps").join("workshop");
    fs::create_dir_all(&workshop).fixture("create fixture");
    fs::write(
        workshop.join("appworkshop_42.acf"),
        "\"AppWorkshop\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"WorkshopItemsInstalled\"\n\t{\n\t\t\"111\"\n\t\t{\n\t\t\t\"size\"\t\t\"10\"\n\t\t}\n\t\t\"222\"\n\t\t{\n\t\t\t\"size\"\t\t\"20\"\n\t\t}\n\t}\n}\n",
    )
    .fixture("write manifest");
    fs::create_dir_all(workshop.join("content").join("42").join("111"))
        .fixture("create content");
    let inventory = collect_workshop_inventory(&library, "42").fixture("inventory");
    assert_eq!(inventory.items.len(), SAMPLE_COUNT);
    assert_eq!(inventory.total_bytes, SAMPLE_TOTAL_BYTES);
    let downloaded = inventory.items.first().expect("item 111");
    let missing = inventory.items.get(1).expect("item 222");
    assert!(downloaded.content_folder.is_some());
    assert!(missing.content_folder.is_none());
    assert!(workshop_item_line(downloaded).contains("downloaded"));
    fs::remove_dir_all(&library).fixture("remove fixture");
}

#[test]
fn library_folders_manifest_paths_are_unescaped()
{
    let backslash = char::from(BACKSLASH_BYTE);
    let quote = char::from(QUOTE_BYTE);
    let text = format!(
        "{quote}path{quote} {quote}C:{backslash}{backslash}Program Files (x86){backslash}{backslash}Steam{quote}
{quote}path{quote} {quote}G:{backslash}{backslash}SteamLibrary{quote}
"
    );
    let paths = parse_library_paths(&text);
    assert_eq!(paths.len(), SAMPLE_COUNT);
    assert_eq!(
        paths.first(),
        Some(&PathBuf::from(format!("C:{backslash}Program Files (x86){backslash}Steam")))
    );
    assert_eq!(paths.get(1), Some(&PathBuf::from(format!("G:{backslash}SteamLibrary"))));
    assert_eq!(
        comparable_path(&format!("F:/SteamLibrary{backslash}steamapps/")),
        "f:/steamlibrary/steamapps"
    );
}
