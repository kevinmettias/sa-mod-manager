//! Where missions, activities and other things to do start. A table (`.xtbl`)
//! names the start point of each, and that is a navpoint in a `.cts` file.

use super::cts::{Navpoint, parse_navpoints};

/// The start places of one or more checklist categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartPlaces
{
    /// The position codec that reads them.
    pub codec_id: &'static str,
    /// The files with the start points.
    pub navpoints: &'static [&'static str],
    /// The table that says which start point belongs to which entry. Without
    /// one the navpoints are named after the entries.
    pub table: Option<StartTable>,
    /// What stands before the checklist's id in a name.
    pub name_prefix: &'static str,
    /// What a second checklist category for the same things puts before its
    /// ids: the gold medals of the races.
    pub second_id_prefix: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartTable
{
    pub file: &'static str,
    /// The element that holds one entry.
    pub row: &'static str,
    /// The element in it that the checklist's id comes from.
    pub name: &'static str,
    /// The element in it that names the start point.
    pub start: &'static str,
}

/// Every group of start places a position codec reads
/// (`docs/formats/saints-row-2-packfiles.md`).
pub const START_PLACES: [StartPlaces; 7] = [
    StartPlaces {
        codec_id: "saints-row-2.mission-positions",
        navpoints: &["mission_start_sr2_city.cts", "sr2_city.cts"],
        table: Some(StartTable { file: "sr2_city_missions.xtbl", row: "Mission", name: "Name", start: "StartNav" }),
        name_prefix: "",
        second_id_prefix: None,
    },
    StartPlaces {
        codec_id: "saints-row-2.activity-positions",
        navpoints: &["activity_start_sr2_city.cts"],
        table: None,
        name_prefix: "activity_start_sr2_city_",
        second_id_prefix: None,
    },
    StartPlaces {
        codec_id: "saints-row-2.hitman-positions",
        navpoints: &["hitman_sr2_city.cts"],
        table: Some(StartTable { file: "hitman_sr2_city.xtbl", row: "Hitman", name: "Name", start: "Start_Location" }),
        name_prefix: "hitman_sr2_city_",
        second_id_prefix: None,
    },
    StartPlaces {
        codec_id: "saints-row-2.chop-shop-positions",
        navpoints: &["sr2_city.cts"],
        table: Some(StartTable {
            file: "sr2_city_chop_diversion.xtbl",
            row: "Chop_Shop",
            name: "Name",
            start: "Start_Location",
        }),
        name_prefix: "",
        second_id_prefix: None,
    },
    StartPlaces {
        codec_id: "saints-row-2.race-positions",
        navpoints: &["diversion_start_sr2_city.cts"],
        table: Some(StartTable { file: "racing_sr2_city.xtbl", row: "Racing", name: "Name", start: "Start_Location" }),
        name_prefix: "",
        second_id_prefix: Some("gold-"),
    },
    StartPlaces {
        codec_id: "saints-row-2.crib-positions",
        navpoints: &["cribs_sr2_city.cts"],
        table: Some(StartTable { file: "cribs.xtbl", row: "Cribs", name: "Name", start: "CribIcon" }),
        name_prefix: "",
        second_id_prefix: None,
    },
    // A store goes by the sign beside its door where it is bought: that name is short,
    // has no spaces, and no two stores share it.
    StartPlaces {
        codec_id: "saints-row-2.store-positions",
        navpoints: &["shops_sr2_city.cts"],
        table: Some(StartTable {
            file: "shops_sr2_city.xtbl",
            row: "Shop",
            name: "Ownership_Trigger",
            start: "Ownership_Trigger",
        }),
        name_prefix: "shops_sr2_city_$",
        second_id_prefix: None,
    },
];

impl StartPlaces
{
    /// The start places by checklist id. `navpoints` and `table` are the texts
    /// of the files, the table's when there is one.
    #[must_use]
    pub fn parse(&self, navpoints: &[Vec<u8>], table: Option<&[u8]>) -> Vec<Navpoint>
    {
        let points: Vec<Navpoint> =
            navpoints.iter().flat_map(|text| return parse_navpoints(text, "")).collect();
        let mut places: Vec<Navpoint> = match self.table.zip(table)
        {
            Some((columns, text)) => start_names(text, &columns)
                .into_iter()
                .filter_map(|(name, start)| {
                    let point = points.iter().find(|point| return point.name.eq_ignore_ascii_case(&start))?;
                    return Some(Navpoint { name, position: point.position, height: point.height });
                })
                .collect(),
            None => points,
        };
        places.retain_mut(|place| {
            let Some(id) = place.name.strip_prefix(self.name_prefix) else
            {
                return false;
            };
            place.name = id.to_string();
            return true;
        });
        if let Some(prefix) = self.second_id_prefix
        {
            let second: Vec<Navpoint> = places
                .iter()
                .map(|place| return Navpoint { name: format!("{prefix}{}", place.name), ..*place })
                .collect();
            places.extend(second);
        }
        return places;
    }
}

/// The name and the start point of every row that has both.
fn start_names(table: &[u8], columns: &StartTable) -> Vec<(String, String)>
{
    let text = String::from_utf8_lossy(table);
    return text
        .split(&format!("<{}>", columns.row))
        .skip(1)
        .filter_map(|row| return Some((element(row, columns.name)?, element(row, columns.start)?)))
        .collect();
}

/// The text of the first element called `tag`.
pub(super) fn element(text: &str, tag: &str) -> Option<String>
{
    let (_, rest) = text.split_once(&format!("<{tag}>"))?;
    let (value, _) = rest.split_once('<')?;
    let value = value.trim();
    return (!value.is_empty()).then(|| return value.to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;

    const POINTS: &str = "$Navpoint:\t\"race_start_a\"\r\n$Type:\t\"ground\"\r\n$Pos:\t<1.0 5.0 2.0>\r\n\r\n\
$Navpoint:\t\"race_start_b\"\r\n$Pos:\t<-3.0 5.0 4.0>\r\n\r\n\
$Navpoint:\t\"activity_start_sr2_city_crowd\"\r\n$Pos:\t<7.0 5.0 8.0>\r\n";

    fn places(codec_id: &str) -> StartPlaces
    {
        return START_PLACES
            .into_iter()
            .find(|places| return places.codec_id == codec_id)
            .expect("known position codec");
    }

    fn found(places: &[Navpoint]) -> Vec<(&str, [f64; 2])>
    {
        return places.iter().map(|place| return (place.name.as_str(), place.position)).collect();
    }

    #[test]
    fn a_table_names_the_start_point_of_each_entry()
    {
        let table = "<root><Table>\r\n<Racing>\r\n<Name>bike</Name>\r\n<Start_Location>Race_Start_B</Start_Location>\r\n\
<Rewards><Name>cash</Name></Rewards></Racing>\r\n<Racing><Name>car</Name><Start_Location></Start_Location></Racing>\
<Racing><Name>boat</Name><Start_Location>not_there</Start_Location></Racing></Table></root>";
        let races = places("saints-row-2.race-positions").parse(&[POINTS.as_bytes().to_vec()], Some(table.as_bytes()));
        assert_eq!(found(&races), [("bike", [-3.0, 4.0]), ("gold-bike", [-3.0, 4.0])]);
    }

    #[test]
    fn a_store_goes_by_the_sign_where_it_is_bought()
    {
        let signs = "$Navpoint:\t\"shops_sr2_city_$RL_liq_front\"\r\n$Pos:\t<1.0 5.0 2.0>\r\n\r\n\
$Navpoint:\t\"shops_sr2_city_$RL_liq_own\"\r\n$Pos:\t<3.0 5.0 4.0>\r\n";
        let table = "<root><Table><Shop><Name>RL Liquor</Name><Ownership_Trigger>shops_sr2_city_$RL_liq_own\
</Ownership_Trigger></Shop><Shop><Name>Not for sale</Name></Shop></Table></root>";
        let stores = places("saints-row-2.store-positions").parse(&[signs.as_bytes().to_vec()], Some(table.as_bytes()));
        assert_eq!(found(&stores), [("RL_liq_own", [3.0, 4.0])]);
    }

    #[test]
    fn without_a_table_the_start_points_carry_the_ids()
    {
        let activities = places("saints-row-2.activity-positions").parse(&[POINTS.as_bytes().to_vec()], None);
        assert_eq!(found(&activities), [("crowd", [7.0, 8.0])]);
    }
}
