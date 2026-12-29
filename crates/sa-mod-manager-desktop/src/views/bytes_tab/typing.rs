//! The keys of the hex view: moving, marking, typing, copying and pasting.

use eframe::egui::{self, Event, EventFilter, Key, Modifiers};
use super::super::super::window::{BytesPanelState, COLUMNS, TypedInto};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::{ValueKind, hex};
use crate::prelude::AppError;

/// So much is copied at the most: more is no text to paste anywhere.
const MOST_COPIED: u64 = 16 * 1024 * 1024;

/// The keys that belong to the view while it has the focus: egui would go to the next widget with them.
const OWN_KEYS: EventFilter = EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false };

pub(super) fn take_keys(ui: &egui::Ui, panel: &mut BytesPanelState, response: &egui::Response, shown: u64) -> Result<(), AppError>
{
    if !response.has_focus()
    {
        return Ok(());
    }
    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, OWN_KEYS));
    let events = ui.input(|input| return input.filtered_events(&OWN_KEYS));
    let mut done = Ok(());
    for event in events
    {
        let answer = match event
        {
            Event::Key { key, pressed: true, modifiers, .. } => key_pressed(panel, key, modifiers, shown),
            Event::Text(text) => typed(panel, &text),
            Event::Copy | Event::Cut => {
                copy(ui, panel);
                Ok(())
            }
            Event::Paste(text) => pasted(panel, &text),
            _ => Ok(()),
        };
        done = done.and(answer);
    }
    return done;
}

fn signed(number: u64) -> i64
{
    return i64::try_from(number).unwrap_or(i64::MAX);
}

fn key_pressed(panel: &mut BytesPanelState, key: Key, modifiers: Modifiers, shown: u64) -> Result<(), AppError>
{
    let is_marking = modifiers.shift;
    let line = signed(COLUMNS);
    let page = signed(shown.saturating_sub(1).saturating_mul(COLUMNS));
    let column = signed(panel.cursor.checked_rem(COLUMNS).unwrap_or(0));
    match key
    {
        Key::ArrowLeft => panel.step(-1, is_marking),
        Key::ArrowRight => panel.step(1, is_marking),
        Key::ArrowUp => panel.step(line.saturating_neg(), is_marking),
        Key::ArrowDown => panel.step(line, is_marking),
        Key::PageUp => panel.step(page.saturating_neg(), is_marking),
        Key::PageDown => panel.step(page, is_marking),
        Key::Home if modifiers.command => panel.step(i64::MIN, is_marking),
        Key::End if modifiers.command => panel.step(i64::MAX, is_marking),
        Key::Home => panel.step(column.saturating_neg(), is_marking),
        Key::End => panel.step(line.saturating_sub(1).saturating_sub(column), is_marking),
        Key::Tab => panel.into = if panel.into == TypedInto::Hex { TypedInto::Text } else { TypedInto::Hex },
        Key::Insert => panel.is_inserting = !panel.is_inserting,
        Key::Delete => return panel.remove_marked(),
        Key::Backspace if panel.is_inserting && panel.cursor > 0 => {
            panel.step(-1, false);
            return panel.remove_marked();
        }
        Key::Z if modifiers.command && modifiers.shift => panel.redo(),
        Key::Z if modifiers.command => panel.undo(),
        Key::Y if modifiers.command => panel.redo(),
        Key::F if modifiers.command => panel.wants_search = true,
        Key::A if modifiers.command => {
            panel.anchor = 0;
            panel.step(i64::MAX, true);
        }
        Key::F3 if modifiers.shift => panel.go_to_found(false),
        Key::F3 => panel.go_to_found(true),
        _ => {}
    }
    return Ok(());
}

fn typed(panel: &mut BytesPanelState, text: &str) -> Result<(), AppError>
{
    for letter in text.chars()
    {
        match (panel.into, letter.to_digit(16))
        {
            (TypedInto::Hex, Some(digit)) => panel.type_digit(u8::try_from(digit).unwrap_or(0))?,
            (TypedInto::Hex, None) => {}
            (TypedInto::Text, _) => {
                for byte in as_bytes(panel, &letter.to_string())?
                {
                    panel.type_byte(byte)?;
                }
            }
        }
    }
    return Ok(());
}

/// What is typed or pasted into the text half, in the letters of the game when there is a table of them.
fn as_bytes(panel: &BytesPanelState, text: &str) -> Result<Vec<u8>, AppError>
{
    return panel.table.as_ref().map_or_else(|| return Ok(text.as_bytes().to_vec()), |(_, table)| return table.encode(text).map_err(AppError::Usage));
}

fn copy(ui: &egui::Ui, panel: &BytesPanelState)
{
    let marked = panel.marked();
    let length = marked.end.saturating_sub(marked.start).min(MOST_COPIED);
    let bytes = panel.open.as_ref().map(|open| return open.file.document.bytes_up_to(marked.start, usize::try_from(length).unwrap_or(0)));
    let bytes = bytes.unwrap_or_default();
    let text = match (panel.into, &panel.table)
    {
        (TypedInto::Hex, _) => hex(&bytes),
        (_, Some((_, table))) => table.decode(&bytes),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    };
    ui.ctx().copy_text(text);
}

/// In the hex half a text is taken for bytes in hex, when it is.
fn pasted(panel: &mut BytesPanelState, text: &str) -> Result<(), AppError>
{
    let bytes = if panel.into == TypedInto::Hex
    {
        ValueKind::Bytes.encode(text.trim()).map_err(|why| return AppError::Usage(format!("that is not bytes in hex: {why}")))?
    }
    else
    {
        as_bytes(panel, text)?
    };
    return panel.put(&bytes);
}
