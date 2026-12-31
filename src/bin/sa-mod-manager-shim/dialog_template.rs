//! The in-memory `DLGTEMPLATE` the launch prompt is built from.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use super::{WS_POPUP, WS_CAPTION, WS_SYSMENU, DS_MODALFRAME, WS_CHILD, WS_VISIBLE, SS_LEFT, WS_TABSTOP, BS_PUSHBUTTON, BUTTON_NO_MODS, BUTTON_NO_MODS_MAP, BUTTON_NO_MODS_PHONE, BUTTON_MANAGER, BUTTON_LAST, BUTTON_LAST_PHONE};

/// Build an in-memory `DLGTEMPLATE` with one static line and three buttons.
/// This avoids an application manifest for ComCtl32 v6 custom task dialogs.
pub(super) fn dialog_template(title: &str, body: &str, has_profile: bool) -> Vec<u16>
{
    let mut writer = TemplateWriter::default();
    writer.push_u32(
        WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME,
    );
    writer.push_u32(0);
    writer.push_u16(4);
    writer.push_i16(10);
    writer.push_i16(10);
    writer.push_i16(320);
    writer.push_i16(130);
    writer.push_u16(0);
    writer.push_u16(0);
    writer.push_wide_string(title);
    writer.align();

    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | SS_LEFT,
        x: 10,
        y: 10,
        width: 300,
        height: 44,
        id: 1000,
        class: 0x0082,
        text: body,
    });
    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        x: 10,
        y: 64,
        width: 90,
        height: 16,
        id: BUTTON_NO_MODS as u16,
        class: 0x0080,
        text: "No mods",
    });
    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        x: 108,
        y: 64,
        width: 96,
        height: 16,
        id: BUTTON_MANAGER as u16,
        class: 0x0080,
        text: "Open manager",
    });
    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        x: 210,
        y: 64,
        width: 100,
        height: 16,
        id: BUTTON_LAST as u16,
        class: 0x0080,
        text: if has_profile { "Last profile" } else { "No profile" },
    });
    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        x: 10,
        y: 88,
        width: 90,
        height: 16,
        id: BUTTON_NO_MODS_MAP as u16,
        class: 0x0080,
        text: "No mods + map",
    });
    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        x: 108,
        y: 88,
        width: 96,
        height: 16,
        id: BUTTON_LAST_PHONE as u16,
        class: 0x0080,
        text: if has_profile { "Last + phone" } else { "No profile" },
    });
    writer.push_item(TemplateItem {
        style: WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
        x: 210,
        y: 88,
        width: 100,
        height: 16,
        id: BUTTON_NO_MODS_PHONE as u16,
        class: 0x0080,
        text: "No mods + phone",
    });
    return writer.words;
}

pub(super) struct TemplateItem<'a>
{
    pub(super) style: u32,
    pub(super) x: i16,
    pub(super) y: i16,
    pub(super) width: i16,
    pub(super) height: i16,
    pub(super) id: u16,
    pub(super) class: u16,
    pub(super) text: &'a str,
}

#[derive(Default)]
pub(super) struct TemplateWriter
{
    pub(super) words: Vec<u16>,
}

impl TemplateWriter
{
    pub(super) fn push_u16(&mut self, value: u16)
    {
        self.words.push(value);
    }

    pub(super) fn push_i16(&mut self, value: i16)
    {
        self.words.push(value as u16);
    }

    pub(super) fn push_u32(&mut self, value: u32)
    {
        self.words.push((value & 0xffff) as u16);
        self.words.push((value >> 16) as u16);
    }

    pub(super) fn push_wide_string(&mut self, value: &str)
    {
        let mut units: Vec<u16> = OsStr::new(value).encode_wide().collect();
        units.push(0);
        self.words.extend(units);
    }

    pub(super) fn align(&mut self)
    {
        if !self.words.len().is_multiple_of(2)
        {
            self.words.push(0);
        }
    }

    pub(super) fn push_item(&mut self, item: TemplateItem<'_>)
    {
        self.align();
        self.push_u32(item.style);
        self.push_u32(0);
        self.push_i16(item.x);
        self.push_i16(item.y);
        self.push_i16(item.width);
        self.push_i16(item.height);
        self.push_u16(item.id);
        self.push_u16(0xffff);
        self.push_u16(item.class);
        self.push_wide_string(item.text);
        self.push_u16(0);
    }
}
