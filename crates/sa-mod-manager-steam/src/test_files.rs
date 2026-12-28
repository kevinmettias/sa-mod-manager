//! Made-up files of a Steam client for the tests: game 4711, account 99.

use sa_mod_manager_foundation::test_support::{remove_fixture_tree, test_fixture_root};
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Path, PathBuf};
use crate::app::{SteamApp, SteamPlaces, read_app};
use crate::key_values::Value;

pub(crate) const APP: &str = "4711";
pub(crate) const ACCOUNT: &str = "99";
pub(crate) const FIRST_UNLOCK: u64 = 1_700_000_100;

/// Pairs of keys and values, as the binary form has them.
pub(crate) type Pairs = Vec<(&'static str, Value)>;

pub(crate) fn text(value: &str) -> Value
{
    return Value::Text(value.to_string());
}

pub(crate) fn binary(pairs: &Pairs) -> Vec<u8>
{
    let mut bytes = Vec::new();
    for (key, value) in pairs
    {
        write_value(&mut bytes, value, key.as_bytes(), true);
    }
    bytes.push(8);
    return bytes;
}

pub(crate) fn table(pairs: Pairs) -> Value
{
    let read = crate::key_values::read_binary(&binary(&pairs), crate::key_values::Keys::InPlace).expect("its own form");
    return Value::Table(read);
}

/// `key` is the text of the key, or its number in the list of a catalog file.
fn write_value(bytes: &mut Vec<u8>, value: &Value, key: &[u8], ends: bool)
{
    let kind = match value
    {
        Value::Table(_) => 0,
        Value::Text(_) => 1,
        Value::Bits(_) => 2,
        Value::Real(_) => 3,
        Value::Wide(_) => 7,
    };
    bytes.push(kind);
    bytes.extend(key);
    if ends
    {
        bytes.push(0);
    }
    match value
    {
        Value::Table(table) =>
        {
            for (key, value) in table.iter()
            {
                write_value(bytes, value, key.as_bytes(), true);
            }
            bytes.push(8);
        }
        Value::Text(text) =>
        {
            bytes.extend(text.as_bytes());
            bytes.push(0);
        }
        Value::Bits(bits) => bytes.extend(bits.to_le_bytes()),
        // cast: allow a value of a test, which thirty-two bits hold
        Value::Real(real) => bytes.extend((*real as f32).to_le_bytes()),
        Value::Wide(wide) => bytes.extend(wide.to_le_bytes()),
    }
}

/// A file of the catalog with these apps.
pub(crate) fn catalog_file(apps: &[(u32, Pairs)]) -> Vec<u8>
{
    let mut names: Vec<String> = Vec::new();
    let mut records = Vec::new();
    let mut tables = Vec::new();
    for (app, pairs) in apps
    {
        let start = tables.len();
        tables.extend([7u8; 20]);
        for (key, value) in pairs
        {
            write_listed(&mut tables, key, value, &mut names);
        }
        tables.push(8);
        let size = tables.len().checked_sub(start).expect("it grew");
        let mut record: Vec<u8> = [*app, u32::try_from(start).expect("small"), u32::try_from(size).expect("small"), 64, 5, 1_700_000_000]
            .iter()
            .flat_map(|number| return number.to_le_bytes())
            .collect();
        record.resize(80, 0);
        records.extend(record);
    }
    let mut listed: Vec<u8> = names.join("\0").into_bytes();
    listed.push(0);
    let head = [
        0x0756_442a, 1, 0, 256, apps.len(), records.len(), names.len(), listed.len(), tables.len(), 0, 0,
    ];
    let mut file: Vec<u8> = head.iter().flat_map(|number| return u32::try_from(*number).expect("small").to_le_bytes()).collect();
    file.extend(records);
    file.extend(listed);
    file.extend(tables);
    return file;
}

fn write_listed(bytes: &mut Vec<u8>, key: &str, value: &Value, names: &mut Vec<String>)
{
    let at = names.iter().position(|name| return name == key).unwrap_or_else(|| {
        names.push(key.to_string());
        return names.len().saturating_sub(1);
    });
    let key = u32::try_from(at).expect("small").to_le_bytes();
    let Value::Table(table) = value else
    {
        write_value(bytes, value, &key, false);
        return;
    };
    bytes.push(0);
    bytes.extend(key);
    for (key, value) in table.iter()
    {
        write_listed(bytes, key, value, names);
    }
    bytes.push(8);
}

/// A client with one library beside it, and the account that used it.
pub(crate) struct TestSteam
{
    pub(crate) root: PathBuf,
    pub(crate) client: PathBuf,
    libraries: Vec<PathBuf>,
}

impl TestSteam
{
    /// Nothing but the folders.
    pub(crate) fn empty(name: &str) -> Self
    {
        let root = test_fixture_root(name);
        let client = root.join("Steam");
        let library = root.join("Library");
        fs::create_dir_all(client.join("userdata").join(ACCOUNT)).expect("the client");
        fs::create_dir_all(library.join("steamapps")).expect("the library");
        return Self { root, client, libraries: vec![library] };
    }

    /// A game that is installed, was played and has everything.
    pub(crate) fn with_game(name: &str) -> Self
    {
        let steam = Self::empty(name);
        steam.write_library(&format!("steamapps/appmanifest_{APP}.acf"), MANIFEST.as_bytes());
        steam.write("appcache/appinfo/appinfo_00.vdf", &catalog_file(&[(5000, vec![("appinfo", table(vec![]))])]));
        steam.write("appcache/appinfo/appinfo_01.vdf", &catalog_file(&[(4711, catalog_entry()), (4712, extra_entry())]));
        steam.write("appcache/packageinfo.vdf", &packages());
        steam.write(&format!("appcache/stats/UserGameStatsSchema_{APP}.bin"), &binary(&schema()));
        steam.write_record(0b101, &[("0", FIRST_UNLOCK), ("2", FIRST_UNLOCK + 50)], 12);
        let icon = Sha1::digest(b"first.jpg").iter().map(|byte| return format!("{byte:02x}")).collect::<String>();
        steam.write(&format!("appcache/achievementscache/{APP}/{icon}"), b"picture");
        steam.write(&format!("appcache/librarycache/{APP}/header.jpg"), b"old");
        steam.write(&format!("appcache/librarycache/{APP}/0a/library_header.jpg"), b"new");
        steam.write_account("config/localconfig.vdf", local_config(620, 95).as_bytes());
        steam.write_account(&format!("config/librarycache/{APP}.json"), LIBRARY_PAGE.as_bytes());
        steam.write_account(&format!("{APP}/remotecache.vdf"), CLOUD.as_bytes());
        steam.write_account("760/screenshots.vdf", SCREENSHOTS.as_bytes());
        return steam;
    }

    pub(crate) fn write(&self, path: &str, bytes: &[u8])
    {
        write_file(&self.client.join(path), bytes);
    }

    pub(crate) fn write_account(&self, path: &str, bytes: &[u8])
    {
        write_file(&self.client.join("userdata").join(ACCOUNT).join(path), bytes);
    }

    pub(crate) fn write_library(&self, path: &str, bytes: &[u8])
    {
        write_file(&self.root.join("Library").join(path), bytes);
    }

    /// The account's record: the unlocked bits, their times, and the statistic.
    pub(crate) fn write_record(&self, bits: u32, times: &[(&'static str, u64)], jumps: u32)
    {
        let times = times.iter().map(|(bit, unix)| return (*bit, Value::Bits(u32::try_from(*unix).expect("a time")))).collect();
        let record = vec![(
            "cache",
            table(vec![
                ("crc", Value::Bits(1)),
                ("1", table(vec![("data", Value::Bits(bits)), ("AchievementTimes", table(times))])),
                ("2", table(vec![("data", Value::Bits(jumps))])),
                ("3", table(vec![("data", Value::Bits(12.5f32.to_bits()))])),
            ]),
        )];
        self.write(&format!("appcache/stats/UserGameStats_{ACCOUNT}_{APP}.bin"), &binary(&record));
    }

    pub(crate) fn read(&self) -> SteamApp
    {
        return read_app(APP, &SteamPlaces { client: &self.client, account: Some(ACCOUNT), libraries: &self.libraries });
    }

    pub(crate) fn remove(self)
    {
        remove_fixture_tree(&self.root);
    }
}

fn write_file(path: &Path, bytes: &[u8])
{
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    fs::write(path, bytes).expect("the file");
}

pub(crate) fn local_config(minutes: u64, two_weeks: u64) -> String
{
    return format!(
        "\"UserLocalConfigStore\"\n{{\n\"Software\"\n{{\n\"Valve\"\n{{\n\"Steam\"\n{{\n\"Apps\"\n{{\n\"{APP}\"\n{{\n\
         \"LastPlayed\"\t\t\"1700000500\"\n\"Playtime\"\t\t\"{minutes}\"\n\"Playtime2wks\"\t\t\"{two_weeks}\"\n\
         \"LaunchOptions\"\t\t\"\\\"C:/tools/x.exe\\\" -- %command%\"\n\
         \"cloud\"\n{{\n\"last_sync_state\"\t\t\"synchronized\"\n}}\n}}\n}}\n}}\n}}\n}}\n}}\n"
    );
}

const MANIFEST: &str = r#"
"AppState"
{
    "appid"        "4711"
    "name"        "Made-up Game"
    "StateFlags"        "4"
    "installdir"        "Made-up"
    "LastUpdated"        "1690000000"
    "LastPlayed"        "1700000400"
    "SizeOnDisk"        "2048"
    "buildid"        "10"
    "LastOwner"        "76561190000000000"
    "TargetBuildID"        "10"
    "AutoUpdateBehavior"        "1"
    "InstalledDepots"
    {
        "4713"
        {
            "manifest"        "123456789012345678"
            "size"        "2000"
        }
        "4714"
        {
            "manifest"        "2"
            "size"        "48"
            "dlcappid"        "4712"
        }
    }
    "UserConfig"
    {
        "language"        "german"
    }
}
"#;

const CLOUD: &str = r#"
"4711"
{
    "ChangeNumber"        "4"
    "saves/one.sav"
    {
        "size"        "100"
        "time"        "1700000300"
    }
    "saves/two.sav"
    {
        "size"        "50"
        "time"        "1700000350"
    }
}
"#;

const SCREENSHOTS: &str = r#"
"screenshots"
{
    "4711"
    {
        "0"
        {
            "filename"        "4711/screenshots/b.jpg"
            "thumbnail"        "4711/screenshots/thumbnails/b.jpg"
            "width"        "1920"
            "height"        "1080"
            "creation"        "1700000210"
        }
        "1"
        {
            "filename"        "4711/screenshots/a.jpg"
            "creation"        "1700000200"
            "caption"        "The bridge"
        }
        "2"
        {
            "filename"        "../../elsewhere.jpg"
            "creation"        "1700000220"
        }
    }
}
"#;

/// The first achievement in one list, the third in the other.
const LIBRARY_PAGE: &str = r#"[
    ["achievements", {"version": 2, "data": {
        "vecHighlight": [{"strID": "FIRST", "flAchieved": 57.5}],
        "vecUnachieved": [{"strID": "SECOND", "flAchieved": 0}],
        "nTotal": 3}}],
    ["achievementmap", {"version": 5, "data": "[[4711,[[\"THIRD\",{\"strID\":\"THIRD\",\"flAchieved\":3.25}]]]]"}],
    ["news", {"version": 1}]
]"#;

pub(crate) fn schema() -> Pairs
{
    let shown = |name: &str, description: &str, hidden: &str, icon: &str| {
        return table(vec![
            ("name", table(vec![("german", text("Erstes")), ("english", text(name))])),
            ("desc", table(vec![("english", text(description))])),
            ("hidden", text(hidden)),
            ("icon", text(icon)),
            ("icon_gray", text("gray.jpg")),
        ]);
    };
    let bits = vec![
        ("0", table(vec![("name", text("FIRST")), ("display", shown("The First", "Begin.", "0", "first.jpg"))])),
        (
            "1",
            table(vec![
                ("name", text("SECOND")),
                ("display", shown("All Jumps", "Do all jumps.", "0", "second.jpg")),
                (
                    "progress",
                    table(vec![
                        ("min_val", Value::Bits(0)),
                        ("max_val", Value::Bits(50)),
                        ("value", table(vec![("operation", text("statvalue")), ("operand1", text("JUMPS"))])),
                    ]),
                ),
            ]),
        ),
        ("2", table(vec![("name", text("THIRD")), ("display", shown("The Third", "A secret.", "1", "third.jpg"))])),
    ];
    let stats = vec![
        ("1", table(vec![("type", text("ACHIEVEMENTS")), ("bits", table(bits))])),
        ("2", table(vec![("type", text("INT")), ("name", text("JUMPS")), ("max", text("50")), ("display", table(vec![("name", text("Jumps"))]))])),
        ("3", table(vec![("type", text("2")), ("type_int", text("2")), ("name", text("MILES"))])),
        ("4", table(vec![("type", text("1")), ("name", text("NEVER")), ("default", text("3"))])),
    ];
    return vec![(APP, table(vec![("version", text("2")), ("gamename", text("The list's name")), ("stats", table(stats))]))];
}

fn catalog_entry() -> Pairs
{
    let link = |kind: &str, name: &str| return table(vec![("type", text(kind)), ("name", text(name))]);
    let common = vec![
        ("name", text("Made-up Game")),
        ("associations", table(vec![("0", link("developer", "Studio")), ("1", link("publisher", "House")), ("2", link("franchise", "Row"))])),
        ("steam_release_date", Value::Bits(1_600_000_000)),
        ("review_score", Value::Bits(8)),
        ("review_percentage", Value::Bits(83)),
        ("languages", table(vec![("english", Value::Bits(1)), ("german", Value::Bits(1))])),
    ];
    let public = table(vec![("buildid", Value::Bits(12)), ("timeupdated", Value::Bits(1_699_000_000))]);
    let depots = vec![
        ("4714", table(vec![("dlcappid", Value::Bits(4712))])),
        ("branches", table(vec![("public", public)])),
    ];
    return vec![(
        "appinfo",
        table(vec![
            ("common", table(common)),
            ("extended", table(vec![("listofdlc", text("4712,4720"))])),
            ("depots", table(depots)),
            ("ufs", table(vec![("quota", Value::Bits(1000))])),
        ]),
    )];
}

fn extra_entry() -> Pairs
{
    return vec![("appinfo", table(vec![("common", table(vec![("name", text("More of it"))]))]))];
}

/// Two packages: the game with its first extra content, and something else.
fn packages() -> Vec<u8>
{
    let mut bytes = vec![0x28, 0x55, 0x56, 0x06, 1, 0, 0, 0];
    for (id, key, apps) in [(300u32, "300", vec![("0", Value::Bits(4711)), ("1", Value::Bits(4712))]), (301, "301", vec![("0", Value::Bits(7))])]
    {
        bytes.extend(id.to_le_bytes());
        bytes.extend([1u8; 32]);
        bytes.extend(binary(&vec![(key, table(vec![("packageid", Value::Bits(id)), ("appids", table(apps))]))]));
    }
    bytes.extend([0xff; 4]);
    return bytes;
}
