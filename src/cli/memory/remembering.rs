//! `memory remember`, `recall` and `remembered`: values that are kept together under a name and put back together.

use crate::prelude::AppError;
use crate::workspace::game_memory::Purpose;
use crate::workspace::game_memory::kept::{keep_own_table, own_table};
use crate::workspace::game_memory::remembered::{Remembered, key_id, meant_entries};
use super::{Given, open, print_json_report};

fn values_of(remembered: &Remembered) -> String
{
    return remembered.values.iter().map(|one| return format!("{}={}", one.entry, one.value)).collect::<Vec<_>>().join("  ");
}

pub(super) fn remember(mut given: Given) -> Result<(), AppError>
{
    let name = given.word("name")?;
    let root = given.game_root();
    if given.has("--delete")
    {
        given.nothing_more()?;
        let mut own = own_table(&root)?;
        let gone = own.forget_remembered(&name)?;
        keep_own_table(&root, &own)?;
        println!("`{}` is forgotten; it was {}", gone.name, values_of(&gone));
        return Ok(());
    }
    let mut words = vec![given.word("entry or group")?];
    words.extend(std::iter::from_fn(|| return given.next_word()));
    let memory = open(&given, Purpose::Change)?;
    let values = memory.values_now(&meant_entries(&memory.table(), &words)?)?;
    let mut own = own_table(&root)?;
    let id = own.remember(&name, values)?;
    keep_own_table(&root, &own)?;
    let (_, kept) = own.remembered_as(&id)?;
    println!("{}", values_of(kept));
    println!("remembered as `{}`; `memory recall {id}` puts it back, and `memory key {} F6` gives it a key", kept.name, key_id(&id));
    return Ok(());
}

pub(super) fn recall(mut given: Given) -> Result<(), AppError>
{
    let name = given.word("name")?;
    given.nothing_more()?;
    let own = own_table(&given.game_root())?;
    let (_, remembered) = own.remembered_as(&name)?;
    let memory = open(&given, Purpose::Change)?;
    let count = memory.put_back(remembered)?;
    println!("{count} values put back: {}", values_of(remembered));
    return Ok(());
}

pub(super) fn list(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let own = own_table(&given.game_root())?;
    if given.is_json()
    {
        let rows: Vec<_> = own.remembered.iter().map(|(id, one)| {
            return serde_json::json!({ "id": id, "name": one.name, "key": own.keys.get(&key_id(id)), "values": one.values });
        }).collect();
        return print_json_report(&rows);
    }
    for (id, one) in &own.remembered
    {
        let key = own.keys.get(&key_id(id)).map(|key| return format!("  [{key}]")).unwrap_or_default();
        println!("{id:<26} {}{key}\n    {}", one.name, values_of(one));
    }
    println!("{} remembered", own.remembered.len());
    return Ok(());
}
