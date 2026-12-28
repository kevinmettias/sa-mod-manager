//! The fares Niko drives for Roman.
//!
//! `roman8m.sco` puts a cab at the depot, sends Niko to a customer and has him
//! drive them on. It knows ten customers and ten ways to go. The first time
//! Niko asks for a job, `roman8p.sco` shuffles both and the save keeps the
//! order, so the script alone cannot tell whose turn it is.

use crate::{CodecError, FileSource};

use super::item_places::{Choice, ItemPlaces, chosen};
use super::script_places::{blip_choices, created_cars};
use super::scripts::Scripts;

const JOB_SCRIPT: &str = "roman8m.sco";
const FARES: usize = 10;
/// The id that all fares share.
const ANY_FARE: &str = "taxi";

/// The depot, where the cab waits, then the ten customers and, as the end of
/// each, the ten places to take one to. Which two belong together is up to the
/// save, which has a number for each. Until it has them there is only the depot.
///
/// The script knows one more place for the cab, by the flat in Bohan, and names it
/// first. Roman gives no more jobs by the time he lives there.
///
/// # Errors
///
/// When the script is missing, does not place the cab or does not have ten of
/// both: the numbers in the save would then mean something else.
pub fn cab_jobs<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let script = scripts.script(JOB_SCRIPT)?;
    let mut choices = blip_choices(&script, FARES).into_iter();
    let (Some(depot), Some(customers), Some(ends)) = (created_cars(&script).pop(), choices.next(), choices.next()) else
    {
        return Err(CodecError::new(format!("{JOB_SCRIPT} does not have the cab, {FARES} customers and {FARES} ways to go")));
    };
    let place = |number, place, end| return Choice { id: ANY_FARE.to_string(), number, place, end };
    let fares = (0..).zip(customers).zip(ends);
    let fares = fares.map(|((number, customer), end)| return place(Some(number), customer, Some(end)));
    return chosen("Roman's cab jobs", std::iter::once(place(None, depot, None)).chain(fares));
}
