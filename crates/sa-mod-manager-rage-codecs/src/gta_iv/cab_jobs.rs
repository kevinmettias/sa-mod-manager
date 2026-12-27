//! The fares Niko drives for Roman.
//!
//! `roman8m.sco` puts a cab at the depot, sends Niko to a customer and has him
//! drive them on. It knows ten customers and ten ways to go. The first time
//! Niko asks for a job, `roman8p.sco` shuffles both and the save keeps the
//! order, so the script alone cannot tell whose turn it is.

use crate::{CodecError, FileSource};

use super::item_places::{Choice, ItemPlaces, chosen, named};
use super::script_places::{blip_choices, created_cars};
use super::scripts::Scripts;

const JOB_SCRIPT: &str = "roman8m.sco";
const FARES: usize = 10;
/// The id that all fares share.
const ANY_FARE: &str = "taxi";

/// Where every job begins: the cab waits at the depot. The script knows one
/// more place, by the flat in Bohan, and names it first. Roman gives no more
/// jobs by the time he lives there.
///
/// # Errors
///
/// When the script is missing or does not place the cab.
pub fn cab_jobs<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let depot = created_cars(&scripts.script(JOB_SCRIPT)?).pop();
    return named("Roman's cab jobs", [(ANY_FARE, depot)]);
}

/// The ten customers and, as the end of each, the ten places to take one to.
/// Which two belong together is up to the save, which has a number for each.
///
/// # Errors
///
/// When the script is missing or does not have ten of both.
pub fn cab_customers<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let mut choices = blip_choices(&scripts.script(JOB_SCRIPT)?, FARES).into_iter();
    let (customers, ends) = (choices.next().unwrap_or_default(), choices.next().unwrap_or_default());
    let fares = (0..).zip(customers).zip(ends);
    return chosen(
        "Roman's customers",
        fares.map(|((number, place), end)| {
            return Choice { id: ANY_FARE.to_string(), number, place, end: Some(end) };
        }),
    );
}
