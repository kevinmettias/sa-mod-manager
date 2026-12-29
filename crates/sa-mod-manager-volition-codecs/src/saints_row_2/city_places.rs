//! What there is in the city that no checklist has: where notoriety is forgiven, the train
//! stops, an elevator goes up, and where the game goes on after a death or an arrest. The
//! placement files say it with what a trigger does
//! (`docs/formats/saints-row-2-packfiles.md`, "Places in the city").

use super::cts::parse_navpoints;
use std::collections::BTreeMap;

/// The position codec that gives them.
pub const CITY_PLACE_CODEC: &str = "saints-row-2.city-place-positions";

/// The sounds of the hotels, of which one belongs to the lobby of the casino.
const HOTEL_SOUNDS: &str = "amb_hotels.cts";
const CASINO_LOBBY: &str = "amb_hotels_casino_lobby_muzak";

/// The files [`city_places`] reads: those of all that the city includes which have such a
/// trigger. A mod can have other ones: Gentlemen of the Row takes the train stations out.
pub const CITY_PLACE_FILES: [&str; 14] = [
    "apartments.cts", "docks.cts", "museum.cts", "saintsrow.cts", "suburbs.cts", "airport.cts", "highend.cts",
    "hotels.cts", "redlight.cts", "university.cts", "train_stations.cts", "julius_kiosk.cts", "player_respawns.cts",
    HOTEL_SOUNDS,
];

/// One place with what is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CityPlace
{
    pub kind: &'static str,
    /// As the game's own texts call it.
    pub name: &'static str,
    /// The two axes of the map, x and z.
    pub position: [f64; 2],
}

/// What a file says between one trigger and the next.
#[derive(Default)]
struct Trigger
{
    action: String,
    navpoint: String,
    /// The text that the game shows for the key.
    message: String,
    is_after_death: bool,
    is_after_arrest: bool,
}

/// The places in the order of the files. `read` answers with the bytes of a file of
/// [`CITY_PLACE_FILES`].
#[must_use]
pub fn city_places(read: impl Fn(&str) -> Vec<u8>) -> Vec<CityPlace>
{
    let mut places = Vec::new();
    for file in CITY_PLACE_FILES
    {
        let bytes = read(file);
        let points: BTreeMap<String, [f64; 2]> =
            parse_navpoints(&bytes, "").into_iter().map(|point| return (point.name, point.position)).collect();
        if file == HOTEL_SOUNDS
        {
            places.extend(points.get(CASINO_LOBBY).map(|position| return CityPlace { kind: "casino", name: "Casino", position: *position }));
        }
        places.extend(triggers(&String::from_utf8_lossy(&bytes)).into_iter().filter_map(|trigger| {
            let (kind, name) = what_it_is(&trigger)?;
            return Some(CityPlace { kind, name, position: *points.get(&trigger.navpoint)? });
        }));
    }
    return places;
}

/// The kind of the place and its name; none for a trigger that is something else.
fn what_it_is(trigger: &Trigger) -> Option<(&'static str, &'static str)>
{
    return match (trigger.action.as_str(), trigger.message.as_str())
    {
        ("forgive and forget", _) => Some(("forgive-and-forget", "Forgive and Forget")),
        ("train station", _) => Some(("train-station", "Train station")),
        ("audio kiosk", _) => Some(("audio-kiosk", "Audio kiosk")),
        ("warp", "USE_TRIGGER_UGMALL_ENTER") => Some(("way-in", "Ultor Depot shopping mall")),
        ("warp", "USE_TRIGGER_ULTORBASE_ENTER") => Some(("way-in", "The Pyramid")),
        // The other end of each has a message that ends with `_EXIT`.
        ("warp", message) if message.ends_with("_ENTER") => Some(("way-in", "Elevator")),
        _ if trigger.is_after_death && trigger.navpoint.ends_with("_hospital") => Some(("hospital", "Hospital")),
        _ if trigger.is_after_arrest && trigger.navpoint.ends_with("_police") => Some(("police-station", "Police station")),
        _ if trigger.is_after_arrest => Some(("police-station", "Courthouse")),
        _ => None,
    };
}

fn triggers(text: &str) -> Vec<Trigger>
{
    let mut found: Vec<Trigger> = Vec::new();
    for line in text.lines().map(str::trim)
    {
        if line.starts_with("$Trigger:") || line.starts_with("$Respawn:")
        {
            found.push(Trigger::default());
            continue;
        }
        let Some(trigger) = found.last_mut() else
        {
            continue;
        };
        let value = |head: &str| return line.strip_prefix(head).map(|rest| return rest.trim().trim_matches('"').to_string());
        if let Some(action) = value("$Trigger action:")
        {
            trigger.action = action;
        }
        else if let Some(navpoint) = value("$Start nav:")
        {
            trigger.navpoint = navpoint;
        }
        else if let Some(message) = value("+UseMessage:")
        {
            trigger.message = message;
        }
        trigger.is_after_death |= line == "+Death";
        trigger.is_after_arrest |= line == "+Busted";
    }
    return found;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_place_is_what_its_trigger_does()
    {
        let point = |name: &str, x: u8| return format!("$Navpoint:\t\"{name}\"\r\n$Pos:\t<{x}.0 9.0 {x}.5>\r\n");
        let trigger = |name: &str, action: &str, rest: &str| {
            return format!("$Trigger:\t\"{name}\"\r\n$Trigger action:\t\"{action}\"\r\n$Start nav:\t\"{name}\"\r\n{rest}\r\n");
        };
        let read = |file: &str| {
            let text = match file
            {
                "highend.cts" => [
                    point("mall_out", 1), point("mall_in", 2), point("shop", 3), point("up", 4),
                    trigger("mall_out", "warp", "+UseMessage:\t\"USE_TRIGGER_UGMALL_ENTER\""),
                    trigger("mall_in", "warp", "+UseMessage:\t\"USE_TRIGGER_UGMALL_EXIT\""),
                    trigger("shop", "clothing store", ""),
                    trigger("up", "warp", "+UseMessage:\t\"USE_TRIGGER_HE_CRIB_ENTER\""),
                    trigger("nowhere", "forgive and forget", ""),
                ].concat(),
                "player_respawns.cts" => [
                    point("DT_hospital", 5), point("DT_court", 6), point("NukePlant", 7), point("PI_police", 8),
                    "$Respawn:\t\"a\"\r\n$Start nav:\t\"DT_hospital\"\r\n+Death\r\n".to_string(),
                    "$Respawn:\t\"b\"\r\n$Start nav:\t\"DT_court\"\r\n+Busted\r\n".to_string(),
                    "$Respawn:\t\"c\"\r\n$Start nav:\t\"NukePlant\"\r\n+Death\r\n".to_string(),
                    "$Respawn:\t\"d\"\r\n$Start nav:\t\"PI_police\"\r\n+Busted\r\n".to_string(),
                ].concat(),
                HOTEL_SOUNDS => point(CASINO_LOBBY, 9),
                _ => String::new(),
            };
            return text.into_bytes();
        };
        let told: Vec<_> = city_places(read).into_iter().map(|place| return (place.kind, place.name, place.position)).collect();
        assert_eq!(told, [
            ("way-in", "Ultor Depot shopping mall", [1.0, 1.5]),
            ("way-in", "Elevator", [4.0, 4.5]),
            ("hospital", "Hospital", [5.0, 5.5]),
            ("police-station", "Courthouse", [6.0, 6.5]),
            ("police-station", "Police station", [8.0, 8.5]),
            ("casino", "Casino", [9.0, 9.5]),
        ], "the way back, a shop and a trigger without a place are left out");
    }
}
