//! What holds for all items of a list, or for all below one of its headings: said once, where
//! else it would stand on the card of each.

use crate::capabilities::progress::Facts;
use crate::capabilities::world_map::MarkerState;
use super::listing::ListedItem;

/// What the package says of all of these that are still to be done.
pub(super) fn shared_facts<'i>(items: impl IntoIterator<Item = &'i ListedItem>) -> Facts
{
    let open = items.into_iter().filter(|item| return item.state != MarkerState::Done);
    let facts: Option<Vec<&Facts>> = open.map(|item| return item.standing.as_ref().map(|standing| return &standing.facts)).collect();
    return Facts::shared_by(facts.unwrap_or_default());
}

/// Where to go for what stands below a heading, unless the list has said so for all of it.
/// The place of a shop begins with its name, which the heading has.
pub(super) fn beside_heading(title: &str, below: &Facts, of_list: &Facts) -> Option<String>
{
    let place = below.place.as_deref().filter(|_| return of_list.place.is_none());
    let note = below.note.as_deref().filter(|_| return of_list.note.is_none());
    let told = place.or(note)?;
    let told = told.strip_prefix(title).and_then(|rest| return rest.strip_prefix(": ")).unwrap_or(told);
    return Some(told.trim_end_matches('.').to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::bunch::tests::item;
    use crate::capabilities::progress::{Availability, ItemStanding};

    fn at(place: &str) -> Facts
    {
        return Facts { place: Some(place.to_string()), ..Facts::default() };
    }

    fn sold_at(place: &str, state: MarkerState) -> ListedItem
    {
        let standing = ItemStanding { availability: Availability::Now { ends: None }, facts: at(place), name: String::new(), category: String::new() };
        return ListedItem { state, standing: Some(standing), ..item("clothes", "Cap", None) };
    }

    #[test]
    fn what_is_done_has_no_say_in_what_the_rest_shares()
    {
        let (binco, zip) = (sold_at("Binco", MarkerState::Missing), sold_at("Zip", MarkerState::Done));
        assert_eq!(shared_facts([&binco, &binco, &zip]), at("Binco"));
        let zip = sold_at("Zip", MarkerState::Missing);
        assert_eq!(shared_facts([&binco, &zip]), Facts::default());
        let unknown = item("clothes", "Cap", None);
        assert_eq!(shared_facts([&binco, &binco, &unknown]), Facts::default(), "nothing is known of one of them");
    }

    #[test]
    fn a_heading_says_where_the_shop_is_and_not_its_name_again()
    {
        let binco = at("Binco: Ganton and Las Venturas");
        assert_eq!(beside_heading("Binco", &binco, &Facts::default()).as_deref(), Some("Ganton and Las Venturas"));
        assert_eq!(beside_heading("Hats", &at("Perseus"), &Facts::default()).as_deref(), Some("Perseus"));
        assert_eq!(beside_heading("Binco", &binco, &binco), None, "it stands above the whole list");
        let note = Facts { note: Some("Only by night.".to_string()), ..Facts::default() };
        assert_eq!(beside_heading("Binco", &note, &Facts::default()).as_deref(), Some("Only by night"));
    }
}
