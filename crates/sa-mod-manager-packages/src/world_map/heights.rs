//! How high the places of a map lie.
//!
//! A map is flat, and so are its marks. The 3D view needs the height as well: a thing on a
//! ledge below a bridge or on a roof is found by it. It is kept beside the marks and looked
//! up by the place, because an item can have many places and changes between them.

use super::MarkerPosition;
use std::collections::BTreeMap;

/// The heights the game files give, by the place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceHeights(BTreeMap<[u64; 2], f64>);

impl PlaceHeights
{
    /// Of several things that lie one above the other the first counts.
    pub(super) fn take_in(&mut self, places: &[MarkerPosition])
    {
        for place in places
        {
            if let Some(height) = place.height
            {
                self.0.entry(place.world.map(f64::to_bits)).or_insert(height);
            }
        }
    }

    /// Every place with its height.
    pub fn all(&self) -> impl Iterator<Item = ([f64; 2], f64)> + '_
    {
        return self.0.iter().map(|(place, height)| return (place.map(f64::from_bits), *height));
    }
}

#[cfg(test)]
mod tests
{
    use super::{MarkerPosition, PlaceHeights};

    #[test]
    fn a_height_is_kept_by_its_place_and_the_first_of_two_counts()
    {
        let at = |world, height| return MarkerPosition { world, height, ..MarkerPosition::default() };
        let mut heights = PlaceHeights::default();
        heights.take_in(&[at([1.0, 2.0], Some(30.0)), at([3.0, 4.0], None), at([1.0, 2.0], Some(5.0))]);
        heights.take_in(&[at([-7.0, 8.0], Some(-2.5))]);
        let mut all: Vec<([f64; 2], f64)> = heights.all().collect();
        all.sort_by(|left, right| return left.1.total_cmp(&right.1));
        assert_eq!(all, [([-7.0, 8.0], -2.5), ([1.0, 2.0], 30.0)]);
    }
}
