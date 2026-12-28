//! The crashes Windows logged in its Application log ("Application Error", event 1000): where a game crashed when no dump of it was written.

use super::super::launcher_handoff::unix_from_file_time;
#[cfg(windows)]
use crate::parsing::decode_text_with_encoding;
use crate::reporting::unix_of_utc;

/// One crash as the Application log records it. A path that Windows did not know is
/// empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LoggedCrash
{
    pub(crate) at_unix: u64,
    pub(crate) program: String,
    pub(crate) program_path: String,
    pub(crate) pid: u32,
    /// How long the program ran before it crashed.
    pub(crate) ran_for_seconds: Option<u64>,
    pub(crate) code: u32,
    /// The file it crashed in; `unknown` for memory that belongs to no file.
    pub(crate) module: String,
    pub(crate) module_path: String,
    pub(crate) offset: u64,
}

/// The longest look back: a game session longer than this still finds its
/// crash, since the crash is near its end.
const LOOK_BACK_LIMIT_MS: u64 = 7 * 24 * 60 * 60 * 1000;
/// The most events read for the crash of one launch.
const EVENT_LIMIT: u32 = 20;
/// The most events read for all the crashes there are. Windows keeps some months of
/// them, and those of every program are among them.
const MOST_EVENTS: u32 = 2000;

/// The crashes of the named programs Windows logged in the last
/// `look_back_ms` milliseconds, newest first. Empty where the log cannot be
/// read: it is evidence to add, never a reason to fail.
pub(crate) fn crashes_within(look_back_ms: u64, programs: &[String]) -> Vec<LoggedCrash>
{
    let within = format!(" and TimeCreated[timediff(@SystemTime) <= {}]", look_back_ms.min(LOOK_BACK_LIMIT_MS));
    return logged_crashes(&within, EVENT_LIMIT, programs);
}

/// Every crash of the named programs that Windows still has in its log, newest first.
pub(crate) fn every_crash(programs: &[String]) -> Vec<LoggedCrash>
{
    return logged_crashes("", MOST_EVENTS, programs);
}

fn logged_crashes(condition: &str, limit: u32, programs: &[String]) -> Vec<LoggedCrash>
{
    #[cfg(windows)]
    {
        let query = format!("/q:*[System[Provider[@Name='Application Error'] and (EventID=1000){condition}]]");
        let Ok(output) = crate::prelude::Tool::new("wevtutil")
            .arg("qe")
            .arg("Application")
            .arg(query)
            .arg("/f:xml")
            .arg("/rd:true")
            .arg(format!("/c:{limit}"))
            // The path of a game may have letters that the code page of the console has not.
            .arg("/uni:true")
            .output()
        else
        {
            return Vec::new();
        };
        return parse_events(&decode_text_with_encoding(&output.stdout).text, programs);
    }
    #[cfg(not(windows))]
    {
        let _ = (condition, limit, programs);
        return Vec::new();
    }
}

/// The crashes in `wevtutil qe /f:xml` output whose program is one of
/// `programs`, compared without case.
pub(crate) fn parse_events(xml: &str, programs: &[String]) -> Vec<LoggedCrash>
{
    let mut crashes = Vec::new();
    for event in xml.split("<Event ").skip(1)
    {
        let field = |name: &str| data_field(event, name);
        let Some(program) = field("AppName") else
        {
            continue;
        };
        if !programs.iter().any(|known| known.eq_ignore_ascii_case(&program))
        {
            continue;
        }
        let pid = field("ProcessId").and_then(|text| parse_number(&text)).unwrap_or(0);
        let code = field("ExceptionCode").and_then(|text| u32::from_str_radix(text.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        let offset = field("FaultingOffset").and_then(|text| u64::from_str_radix(text.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        let at_unix = written_at(event).unwrap_or(0);
        let began = field("ProcessCreationTime").and_then(|text| parse_number(&text)).map(unix_from_file_time);
        crashes.push(LoggedCrash {
            at_unix,
            program,
            program_path: field("AppPath").unwrap_or_default(),
            pid: u32::try_from(pid).unwrap_or(0),
            ran_for_seconds: began.filter(|began| return *began > 0).and_then(|began| return at_unix.checked_sub(began)),
            code,
            module: field("ModuleName").unwrap_or_default(),
            module_path: field("ModulePath").unwrap_or_default(),
            offset,
        });
    }
    return crashes;
}

/// When Windows wrote the event.
fn written_at(event: &str) -> Option<u64>
{
    let (_, after) = event.split_once("<TimeCreated SystemTime='")?;
    let (time, _) = after.split_once('\'')?;
    return unix_of_utc(time);
}

fn data_field(event: &str, name: &str) -> Option<String>
{
    let opening = format!("<Data Name='{name}'>");
    let (_, after) = event.split_once(&opening)?;
    let (value, _) = after.split_once("</Data>")?;
    let value = value.trim();
    return (!value.is_empty()).then(|| return without_entities(value));
}

/// The characters that XML writes in words, as in the path `Cops &amp; Robbers`.
fn without_entities(text: &str) -> String
{
    return text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
}

/// A number written as `0x…` hexadecimal or decimal.
fn parse_number(text: &str) -> Option<u64>
{
    return match text.strip_prefix("0x")
    {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    const LOGGED: &str = "<Events><Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><EventID>1000</EventID>\
        <TimeCreated SystemTime='2023-11-14T22:13:20.6495952Z'/></System><EventData>\
        <Data Name='AppPath'>C:\\Games\\Birds &amp; Bees\\Skylark.exe</Data><Data Name='ProcessCreationTime'>0x1da17474f376c00</Data>\
        <Data Name='AppName'>Skylark.exe</Data><Data Name='ModuleName'>Skylark.exe</Data><Data Name='ExceptionCode'>c0000005</Data>\
        <Data Name='FaultingOffset'>00000000001b27b9</Data><Data Name='ProcessId'>0x7320</Data></EventData></Event>\
        <Event xmlns='x'><EventData><Data Name='AppName'>notepad.exe</Data><Data Name='ExceptionCode'>c0000409</Data></EventData></Event></Events>";

    #[test]
    fn the_application_log_gives_a_crash_of_the_game_and_skips_other_programs()
    {
        let crashes = parse_events(LOGGED, &["skylark.exe".to_string()]);
        assert_eq!(
            crashes,
            vec![LoggedCrash {
                at_unix: 1_700_000_000,
                program: "Skylark.exe".to_string(),
                program_path: r"C:\Games\Birds & Bees\Skylark.exe".to_string(),
                pid: 0x7320,
                ran_for_seconds: Some(200),
                code: 0xC000_0005,
                module: "Skylark.exe".to_string(),
                module_path: String::new(),
                offset: 0x001B_27B9,
            }]
        );
        assert!(parse_events(LOGGED, &["other.exe".to_string()]).is_empty());
    }
}
