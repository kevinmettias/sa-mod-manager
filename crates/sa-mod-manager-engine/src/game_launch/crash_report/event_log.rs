//! The crashes Windows logged in its Application log ("Application Error", event 1000): where a game crashed when no dump of it was written.

/// One crash as the Application log records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoggedCrash
{
    pub(crate) program: String,
    pub(crate) pid: u32,
    pub(crate) code: u32,
    pub(crate) module: String,
    pub(crate) offset: u64,
}

/// The longest look back: a game session longer than this still finds its
/// crash, since the crash is near its end.
const LOOK_BACK_LIMIT_MS: u64 = 7 * 24 * 60 * 60 * 1000;
/// The most events read in one query.
const EVENT_LIMIT: u32 = 20;

/// The crashes of the named programs Windows logged in the last
/// `look_back_ms` milliseconds, newest first. Empty where the log cannot be
/// read: it is evidence to add, never a reason to fail.
pub(crate) fn crashes_within(look_back_ms: u64, programs: &[String]) -> Vec<LoggedCrash>
{
    #[cfg(windows)]
    {
        let query = format!(
            "/q:*[System[Provider[@Name='Application Error'] and (EventID=1000) and TimeCreated[timediff(@SystemTime) <= {}]]]",
            look_back_ms.min(LOOK_BACK_LIMIT_MS)
        );
        let Ok(output) = crate::prelude::Tool::new("wevtutil")
            .arg("qe")
            .arg("Application")
            .arg(query)
            .arg("/f:xml")
            .arg("/rd:true")
            .arg(format!("/c:{EVENT_LIMIT}"))
            .output()
        else
        {
            return Vec::new();
        };
        return parse_events(&String::from_utf8_lossy(&output.stdout), programs);
    }
    #[cfg(not(windows))]
    {
        let _ = (look_back_ms, programs);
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
        crashes.push(LoggedCrash {
            program,
            pid: u32::try_from(pid).unwrap_or(0),
            code,
            module: field("ModuleName").unwrap_or_default(),
            offset,
        });
    }
    return crashes;
}

fn data_field(event: &str, name: &str) -> Option<String>
{
    let opening = format!("<Data Name='{name}'>");
    let (_, after) = event.split_once(&opening)?;
    let (value, _) = after.split_once("</Data>")?;
    let value = value.trim();
    return (!value.is_empty()).then(|| value.to_string());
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

    const LOGGED: &str = "<Events><Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System><EventID>1000</EventID></System><EventData>\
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
                program: "Skylark.exe".to_string(),
                pid: 0x7320,
                code: 0xC000_0005,
                module: "Skylark.exe".to_string(),
                offset: 0x001B_27B9,
            }]
        );
        assert!(parse_events(LOGGED, &["other.exe".to_string()]).is_empty());
    }
}
