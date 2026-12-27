//! Marking single items of a collection: the flag of the item, the counters
//! the game keeps beside it, and the list entry that follows from the count.

use super::body_edit::{Outcome, with_bit};
use super::decoded::Change;
use super::edits::{SaveEdit, takes_back};
use super::items::{self, End, HiddenPackages};
use super::list_edit::{packed_flag, percent, set_packed_flag};
use super::table::{
    BRIDGE_WORD_BITS, MOSAICS, MURDER_MYSTERY_STEPS, PEYOTE_PLANTS, SALE_SIGNS, STUNT_JUMPS,
};
use super::{WORD_BITS, word_bit};

const STORY_FLAGS: [&str; 3] = ["FLOW_STRUCT", "MF_CONTROLS_STRUCT", "MF_CONTROL_FLAGIDS"];
/// How many of a kind the game's own list asks for.
const JUMPS_NEEDED: u32 = 25;
const BRIDGES_NEEDED: u32 = 25;
const KNIFE_FLIGHTS_NEEDED: u32 = 8;
const BRIDGE_WORDS: [&str; 3] =
    ["BRIDGES_FLOWN_UNDER_FLAGS", "BRIDGES_FLOWN_UNDER_FLAGS_2", "BRIDGES_FLOWN_UNDER_FLAGS_3"];
const JUMPS_COPY: [&str; 2] = ["STUNT_JUMPS_SAVED_STRUCT", "STUNT_JUMPS_iStuntJumpsCompleted"];
const WILDLIFE: [&str; 1] = ["WILDLIFE_PHOTOGRAPHY_FLAGS"];
/// The state bits below the animals: the reward was given, and every
/// photograph was sent.
const WILDLIFE_ENDED: u32 = 0;
const WILDLIFE_ALL_SENT: u32 = 1;
const MOSAIC_WORDS: [&str; 2] = ["PHOTOGRAPHY_MONKEY_FLAGS_1", "PHOTOGRAPHY_MONKEY_FLAGS_2"];
const PEYOTE_WORDS: [&str; 3] = [
    "PEYOTE_PICKUP_OF_TYPE_FOUND_0",
    "PEYOTE_PICKUP_OF_TYPE_FOUND_1",
    "PEYOTE_PICKUP_OF_TYPE_FOUND_2",
];
/// The animals a kind of plant can turn the player into, as bits of
/// `PEYOTE_ANIMAL_SEEN`: land animals, birds, sea animals.
const PEYOTE_ANIMALS: [&[u32]; 3] = [
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
    &[15, 16, 17, 18, 19, 20],
    &[21, 22, 23, 24, 25, 26, 29],
];
/// The two steps of the murder mystery that need the ones before them.
const MURDER_HOUSE_STEP: u32 = 5;

impl SaveEdit<'_, '_>
{
    pub(super) fn hidden_packages(&mut self, kind: HiddenPackages, changes: &[Change]) -> Outcome
    {
        if takes_back(changes) && self.has_ended(kind.end)?
        {
            return Err(ended(kind.called));
        }
        for change in changes
        {
            let (item, done) = (change.number()?, change.is_done()?);
            set_packed_flag(&mut self.body, kind.first.saturating_add(item), done)?;
            if let Some(copy) = kind.copy
            {
                let (word, bit) = match item.checked_sub(WORD_BITS)
                {
                    Some(bit) => ("GLOBAL_SCRAP_DATA_iScrap32to63", bit),
                    None => ("GLOBAL_SCRAP_DATA_iScrap0to31", item),
                };
                self.body.set_bit(&[copy, word], bit, done)?;
            }
        }
        let mut found = 0i32;
        let mut gap = None;
        for item in 0..kind.count
        {
            if !packed_flag(&self.body, kind.first.saturating_add(item))?
            {
                gap = gap.or(Some(item));
                continue;
            }
            if let (true, Some(missing)) = (kind.in_order, gap)
            {
                return Err(format!(
                    "the game hides the {} one after the other, so number {} cannot be found before number {}",
                    kind.called,
                    item.saturating_add(1),
                    missing.saturating_add(1),
                ));
            }
            found = found.saturating_add(1);
        }
        self.body.set_stat(kind.counter, found)?;
        self.show_hidden_share();
        return Ok(());
    }

    /// The share of the 130 collectibles the pause menu shows.
    fn show_hidden_share(&mut self)
    {
        let mut found = 0i32;
        for kind in [items::LETTER_SCRAPS, items::SPACESHIP_PARTS, items::NUCLEAR_WASTE]
        {
            let Ok(count) = self.body.stat(kind.counter) else
            {
                return;
            };
            found = found.saturating_add(count);
        }
        if let Some(share) = percent(found, 130)
        {
            self.body.show_stat("PERCENT_HIDDEN_PACKAGES", share);
        }
    }

    fn has_ended(&self, end: End) -> Outcome<bool>
    {
        return match end
        {
            End::Entry(label) => Ok(self.list.is_done(label)),
            End::Flag(flag) =>
            {
                let [flow, controls, flags] = STORY_FLAGS;
                Ok(self.body.int(&[flow, controls, flags, flag])? != 0)
            }
        };
    }

    /// The list entry of a collection is done once enough items are.
    fn follow_count(&mut self, label: &str, needed: u32, before: u32, after: u32) -> Outcome
    {
        if after >= needed
        {
            return self.list.mark(&mut self.body, label, true);
        }
        if before >= needed
        {
            return self.list.mark(&mut self.body, label, false);
        }
        return Ok(());
    }

    pub(super) fn stunt_jumps(&mut self, changes: &[Change]) -> Outcome
    {
        let before = self.body.wide_bits("USJS_COMPLETED_MASK")?.count_ones();
        for change in changes
        {
            let (item, done) = (change.number()?, change.is_done()?);
            self.body.set_wide_bit("USJS_COMPLETED_MASK", item, done)?;
            if done
            {
                self.body.set_wide_bit("USJS_FOUND_MASK", item, true)?;
            }
        }
        let after = self.body.wide_bits("USJS_COMPLETED_MASK")?.count_ones();
        let completed = whole(after)?;
        self.body.set_stat("USJS_COMPLETED", completed)?;
        self.body.set_stat("USJS_FOUND", whole(self.body.wide_bits("USJS_FOUND_MASK")?.count_ones())?)?;
        if let Some(share) = percent(completed, whole(STUNT_JUMPS)?)
        {
            self.body.show_stat("PERCENT_USJS", share);
        }
        // The scripts give driving points for the jumps above this number.
        if self.body.int(&JUMPS_COPY)? > completed
        {
            self.body.set_int(&JUMPS_COPY, completed)?;
        }
        return self.follow_count("SC_MSC_STJ", JUMPS_NEEDED, before, after);
    }

    pub(super) fn bridges(&mut self, changes: &[Change]) -> Outcome
    {
        let before = self.flights_under_bridges()?;
        self.set_flights(&items::BRIDGE_BITS, changes)?;
        let after = self.flights_under_bridges()?;
        self.body.set_stat("SP_UNDER_THE_BRIDGE_COUNT", whole(after)?)?;
        return self.follow_count("SC_MSC_BRG", BRIDGES_NEEDED, before, after);
    }

    pub(super) fn knife_flights(&mut self, changes: &[Change]) -> Outcome
    {
        let before = self.count_flights(&items::KNIFE_FLIGHT_BITS)?;
        self.set_flights(&items::KNIFE_FLIGHT_BITS, changes)?;
        let after = self.count_flights(&items::KNIFE_FLIGHT_BITS)?;
        self.body.set_stat("SP_KNIFE_FLIGHTS_COUNT", whole(after)?)?;
        return self.follow_count("SC_MSC_KFT", KNIFE_FLIGHTS_NEEDED, before, after);
    }

    fn set_flights(&mut self, bits: &[u32], changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            let bit = bits.get(change.item).copied().ok_or_else(unknown_item)?;
            let (word, bit) = split_bit(&BRIDGE_WORDS, bit)?;
            self.body.set_bit(&[word], bit, change.is_done()?)?;
        }
        return Ok(());
    }

    fn count_flights(&self, bits: &[u32]) -> Outcome<u32>
    {
        let mut words = [0u32; 3];
        for (word, name) in words.iter_mut().zip(BRIDGE_WORDS)
        {
            *word = self.body.int(&[name])?.cast_unsigned();
        }
        return Ok(count_bits(&words, bits));
    }

    /// The scripts count every set bit that is not a knife flight.
    fn flights_under_bridges(&self) -> Outcome<u32>
    {
        let bits: Vec<u32> = (0..BRIDGE_WORD_BITS)
            .filter(|bit| return !items::KNIFE_FLIGHT_BITS.contains(bit))
            .collect();
        return self.count_flights(&bits);
    }

    pub(super) fn wildlife_photos(&mut self, changes: &[Change]) -> Outcome
    {
        let mut word = self.body.int(&WILDLIFE)?.cast_unsigned();
        if takes_back(changes) && word_bit(&[word], WILDLIFE_ENDED) == Some(true)
        {
            return Err(ended("wildlife photographs"));
        }
        for change in changes
        {
            let bit = items::WILDLIFE_BITS.get(change.item).copied().ok_or_else(unknown_item)?;
            word = with_bit(word, bit, change.is_done()?)?;
        }
        let sent = count_bits(&[word], &items::WILDLIFE_BITS);
        let all = whole(sent)? == i32::try_from(items::WILDLIFE_BITS.len()).unwrap_or(i32::MAX);
        word = with_bit(word, WILDLIFE_ALL_SENT, all)?;
        self.body.set_int(&WILDLIFE, word.cast_signed())?;
        self.body.show_stat("NUM_HIDDEN_PACKAGES_7", whole(sent)?);
        return Ok(());
    }

    pub(super) fn monkey_mosaics(&mut self, changes: &[Change]) -> Outcome
    {
        let place = |word: &'static str| return ["PHOTOGRAPHY_MONKEY_FLAGS", word];
        let [first, second] = MOSAIC_WORDS;
        // The scripts fill the second word when the reward was given.
        if takes_back(changes) && self.body.int(&place(second))? == -1
        {
            return Err(ended("monkey mosaics"));
        }
        for change in changes
        {
            let (word, bit) = split_bit(&MOSAIC_WORDS, change.number()?)?;
            self.body.set_bit(&place(word), bit, change.is_done()?)?;
        }
        let words =
            [self.body.int(&place(first))?.cast_unsigned(), self.body.int(&place(second))?.cast_unsigned()];
        let bits: Vec<u32> = (0..MOSAICS).collect();
        let found = count_bits(&words, &bits);
        if found == MOSAICS
        {
            return Err("the last monkey mosaic has to be photographed in the game, which gives the reward \
                        with that photograph; leave one of them open"
                .to_owned());
        }
        self.body.show_stat("NUM_HIDDEN_PACKAGES_6", whole(found)?);
        return Ok(());
    }

    pub(super) fn peyotes(&mut self, changes: &[Change]) -> Outcome
    {
        if takes_back(changes) && self.body.int(&["PEYOTE_PROGRESSION_COMPLETE"])? != 0
        {
            return Err(ended("peyote plants"));
        }
        for change in changes
        {
            let mut plant = change.number()?;
            let mut kinds = PEYOTE_WORDS.iter().zip(items::PEYOTE_PLANTS);
            let word = kinds.find_map(|(word, count)| {
                if plant < count
                {
                    return Some(*word);
                }
                plant = plant.saturating_sub(count);
                return None;
            });
            let word = word.ok_or_else(unknown_item)?;
            self.body.set_bit(&["PEYOTE_PICKUP_OF_TYPE_FOUND", word], plant, change.is_done()?)?;
        }
        let mut found = 0u32;
        let mut seen = self.body.int(&["PEYOTE_ANIMAL_SEEN"])?.cast_unsigned();
        for (word, animals) in PEYOTE_WORDS.iter().zip(PEYOTE_ANIMALS)
        {
            let plants =
                self.body.int(&["PEYOTE_PICKUP_OF_TYPE_FOUND", word])?.cast_unsigned().count_ones();
            found = found.saturating_add(plants);
            // Each plant shows an animal the player has not been yet, so there
            // are never more of them than plants.
            let mut extra = count_bits(&[seen], animals).saturating_sub(plants);
            for animal in animals.iter().filter(|_| return takes_back(changes))
            {
                if extra > 0 && word_bit(&[seen], *animal) == Some(true)
                {
                    seen = with_bit(seen, *animal, false)?;
                    extra = extra.saturating_sub(1);
                }
            }
        }
        self.body.set_int(&["PEYOTE_ANIMAL_SEEN"], seen.cast_signed())?;
        self.body.show_stat("NUM_HIDDEN_PACKAGES_5", whole(found.min(PEYOTE_PLANTS))?);
        return Ok(());
    }

    pub(super) fn murder_mystery(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            self.body.set_bit(&["MURDER_MYSTERY_PROGRESS"], change.number()?, change.is_done()?)?;
        }
        let word = self.body.int(&["MURDER_MYSTERY_PROGRESS"])?.cast_unsigned();
        for step in MURDER_HOUSE_STEP..MURDER_MYSTERY_STEPS
        {
            let before: Vec<u32> = (0..step).collect();
            if word_bit(&[word], step) == Some(true) && count_bits(&[word], &before) < step
            {
                return Err(format!(
                    "the game opens step {} of the murder mystery only after all the ones before it",
                    step.saturating_add(1)
                ));
            }
        }
        return Ok(());
    }

    pub(super) fn sale_signs(&mut self, changes: &[Change]) -> Outcome
    {
        if takes_back(changes) && self.has_ended(End::Flag("FLAG_FOR_SALE_SIGNS_DESTROYED"))?
        {
            return Err(ended("for-sale signs"));
        }
        for change in changes
        {
            let sign = change.number()?;
            if sign >= SALE_SIGNS
            {
                return Err(unknown_item());
            }
            self.body.set_bit(&["FOR_SALE_SIGN_DESTROYED_FLAGS"], sign, change.is_done()?)?;
        }
        return Ok(());
    }
}

fn ended(called: &str) -> String
{
    return format!("the game has closed the search for the {called} and given its reward, so none can be taken back");
}

fn unknown_item() -> String
{
    return "the game has no item of this number".to_owned();
}

/// The word a running flag number falls in, and its bit there.
fn split_bit<'n>(words: &[&'n str], flag: u32) -> Outcome<(&'n str, u32)>
{
    let word = flag.checked_div(WORD_BITS).and_then(|word| return usize::try_from(word).ok());
    let name = word.and_then(|word| return words.get(word).copied()).ok_or_else(unknown_item)?;
    return Ok((name, flag.checked_rem(WORD_BITS).unwrap_or(0)));
}

fn count_bits(words: &[u32], bits: &[u32]) -> u32
{
    let set = bits.iter().filter(|bit| return word_bit(words, **bit) == Some(true)).count();
    return u32::try_from(set).unwrap_or(u32::MAX);
}

fn whole(count: u32) -> Outcome<i32>
{
    return i32::try_from(count).map_err(|_| return "a counter would be too large".to_owned());
}
