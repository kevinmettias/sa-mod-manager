//! Pointing at a category in the list brings its places out on the map: they
//! grow a little, those in a bubble come out of it, and everything else steps
//! back until the pointer leaves the list. While the map shows one time of playing
//! all of them stand back behind what that brought.

use super::super::motion::time_for;
use eframe::egui::{Context, Id, emath::easing};
use std::collections::BTreeMap;

/// How long a category takes to come out, in seconds.
const COMING_OUT: f32 = 0.2;

/// How much is left to be seen of what steps back.
const STEPPED_BACK: f32 = 0.2;

/// How visible the marks are behind something else that the map is about.
pub(super) fn opacity_behind(context: &Context, are_all_back: bool) -> f32
{
    let back = context.animate_bool_with_time_and_easing(Id::new("map_marks_back"), are_all_back, time_for(context, COMING_OUT), easing::quadratic_in_out);
    return 1.0 - back * (1.0 - STEPPED_BACK);
}

/// How far each category is brought out in this frame.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spotlight
{
    /// From 0 to 1, by category; without those that are not brought out.
    out: BTreeMap<String, f32>,
    /// How far the others have stepped back, from 0 to 1.
    whole: f32,
    /// How visible all of them are while no category is pointed at.
    seen: f32,
}

impl Spotlight
{
    /// Follow the pointer in the list. Only `drawn` categories can come out:
    /// without a place on the map there is nothing to look at.
    pub(super) fn follow<'c>(context: &Context, (pointed, seen): (Option<&str>, f32), drawn: impl Iterator<Item = &'c str>) -> Self
    {
        // A slow start, so that the map stays calm while the pointer only passes.
        let far = |category: &str| {
            let id = Id::new(("map_brought_out", category));
            return context.animate_bool_with_time_and_easing(id, pointed == Some(category), time_for(context, COMING_OUT), easing::quadratic_in_out);
        };
        return Self::of(drawn.map(|category| return (category, far(category))), seen);
    }

    fn of<'c>(far: impl Iterator<Item = (&'c str, f32)>, seen: f32) -> Self
    {
        let out: BTreeMap<String, f32> = far.filter(|(_, far)| return *far > 0.0).map(|(category, far)| return (category.to_string(), far)).collect();
        // From one category to the next the sum stays the same, and so does the rest.
        let whole = out.values().sum::<f32>().min(1.0);
        return Self { out, whole, seen };
    }

    /// How far this category is brought out, from 0 to 1.
    pub(super) fn on(&self, category: &str) -> f32
    {
        return self.out.get(category).copied().unwrap_or(0.0);
    }

    /// How visible a mark is that is brought out this far.
    pub(super) fn opacity(&self, out: f32) -> f32
    {
        let behind = (1.0 - self.whole * (1.0 - STEPPED_BACK)).min(self.seen);
        return behind + (1.0 - behind) * out;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn everything_is_seen_while_no_category_is_pointed_at()
    {
        let none = Spotlight::of([("tags", 0.0), ("oysters", 0.0)].into_iter(), 1.0);
        assert!((none.opacity(none.on("tags")) - 1.0).abs() < f32::EPSILON);
        let behind = Spotlight::of([("tags", 1.0), ("oysters", 0.0)].into_iter(), 0.0);
        assert!((behind.opacity(behind.on("tags")) - 1.0).abs() < f32::EPSILON, "it comes out from behind what the map is about");
        assert!(behind.opacity(behind.on("oysters")).abs() < f32::EPSILON);
    }

    #[test]
    fn the_others_step_back_and_stay_back_from_one_category_to_the_next()
    {
        let opacity = |far: [(&str, f32); 2], category: &str| {
            let spotlight = Spotlight::of(far.into_iter(), 1.0);
            return spotlight.opacity(spotlight.on(category));
        };
        let on_tags = [("tags", 1.0), ("oysters", 0.0)];
        assert!((opacity(on_tags, "tags") - 1.0).abs() < 1e-6);
        assert!((opacity(on_tags, "oysters") - STEPPED_BACK).abs() < 1e-6);
        let between = [("tags", 0.4), ("oysters", 0.6)];
        assert!((opacity(between, "jumps") - STEPPED_BACK).abs() < 1e-6, "a third one stays where it is");
    }
}
