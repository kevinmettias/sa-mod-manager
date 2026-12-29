//! Places and borders that a codec gives by the numbers of the save's records.
//! The files of a game know those numbers and not the ids of a checklist, and
//! the checklist says by which number it finds the record of an item.

use super::{MarkerPosition, NamedArea};
use crate::prelude::*;
use crate::progress::ProgressCategory;

/// What the ids are that a codec gives its places or borders by.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IdsOf
{
    /// The items of the checklist.
    #[default]
    Items,
    /// The records of the save, by the value of `where` in the state of an item.
    Records,
}

/// The items of one category by the values their records are found by.
struct RecordItems<'c>(BTreeMap<String, Vec<&'c str>>);

impl<'c> RecordItems<'c>
{
    fn of(category: &'c ProgressCategory) -> Self
    {
        let mut items: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for (index, item) in category.items.iter().enumerate()
        {
            for key in category.state.record_keys(index)
            {
                items.entry(key).or_default().push(&item.id);
            }
        }
        return Self(items);
    }

    /// Two items can have the same record, as the steps of one thing do.
    fn named(&self, record: &str) -> impl Iterator<Item = String>
    {
        return self.0.get(record).into_iter().flatten().map(|id| return (*id).to_string());
    }
}

impl IdsOf
{
    /// The places by the ids of the items. One of a record that no item stands
    /// for is left out.
    pub(super) fn places(self, category: &ProgressCategory, places: Vec<MarkerPosition>) -> Vec<MarkerPosition>
    {
        if self == Self::Items
        {
            return places;
        }
        let items = RecordItems::of(category);
        let of_items = |place: MarkerPosition| -> Vec<MarkerPosition> {
            let ids = place.id.as_deref().into_iter().flat_map(|record| return items.named(record));
            return ids.map(|id| return MarkerPosition { id: Some(id), ..place.clone() }).collect();
        };
        return places.into_iter().flat_map(of_items).collect();
    }

    /// The borders in the same way, by the ids of the items as their names.
    pub(super) fn borders(self, category: Option<&ProgressCategory>, borders: Vec<NamedArea>) -> Vec<NamedArea>
    {
        if self == Self::Items
        {
            return borders;
        }
        let Some(items) = category.map(RecordItems::of) else
        {
            return Vec::new();
        };
        let of_items = |border: &NamedArea| -> Vec<NamedArea> {
            return items.named(&border.name).map(|name| return NamedArea { name, ..border.clone() }).collect();
        };
        return borders.iter().flat_map(of_items).collect();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::progress::parse_progress;

    const CHECKLIST: &str = r#"
[[category]]
id = "docks"
name = "Docks"
item = [
    { id = "north", name = "North", state = { array = "dock", where = { field = "handle", equals = 0x10 }, field = "open", equals = 1 } },
    { id = "south", name = "South", state = { array = "dock", where = { field = "handle", any = [17, 18] }, field = "open", equals = 1 } },
    { id = "named", name = "Named", state = { array = "dock", where = { field = "name", equals = "pier" }, field = "open", equals = 1 } },
    { id = "plain", name = "Plain", state = { field = "plain" } },
]
"#;

    fn category() -> ProgressCategory
    {
        let layout = parse_progress(CHECKLIST).expect("a checklist");
        return layout.categories.into_iter().next().expect("the docks");
    }

    fn place(id: &str, x: f64) -> MarkerPosition
    {
        return MarkerPosition { id: Some(id.to_string()), world: [x, 0.0], ..MarkerPosition::default() };
    }

    #[test]
    fn a_place_goes_to_the_item_whose_record_has_its_number()
    {
        let places = vec![place("16", 1.0), place("18", 2.0), place("pier", 3.0), place("99", 4.0), place("plain", 5.0)];
        let found = IdsOf::Records.places(&category(), places.clone());
        let ids: Vec<Option<&str>> = found.iter().map(|place| return place.id.as_deref()).collect();
        assert_eq!(ids, [Some("north"), Some("south"), Some("named")]);
        assert_eq!(IdsOf::Items.places(&category(), places.clone()), places);
    }

    #[test]
    fn a_border_gets_the_id_of_its_item_as_its_name()
    {
        let border = |name: &str| return NamedArea { name: name.to_string(), region: None, outline: vec![[0.0, 0.0]] };
        let borders = vec![border("17"), border("18"), border("5")];
        let names = |areas: Vec<NamedArea>| return areas.into_iter().map(|area| return area.name).collect::<Vec<_>>();
        assert_eq!(names(IdsOf::Records.borders(Some(&category()), borders.clone())), ["south", "south"]);
        assert_eq!(names(IdsOf::Records.borders(None, borders.clone())), Vec::<String>::new());
        assert_eq!(names(IdsOf::Items.borders(None, borders)), ["17", "18", "5"]);
    }
}
