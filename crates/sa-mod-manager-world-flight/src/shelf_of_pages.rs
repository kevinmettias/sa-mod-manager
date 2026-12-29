//! Where each texture lies on the graphics card. Textures of the same kind lie on one page, as
//! its layers, because changing from one page to the next takes time while the world is
//! drawn. The same texture that several places have is there once.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::textures::{Kind, Prepared};

/// A page of a kind has more layers than the one before it, up to so many: of most kinds
/// there are only a few.
const LAYERS: [u32; 4] = [8, 32, 96, 256];
/// A page takes at most so many bytes.
const MOST_BYTES: usize = 24 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot
{
    pub(crate) page: u32,
    pub(crate) layer: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Page
{
    pub(crate) kind: Kind,
    pub(crate) layers: u32,
    used: u32,
}

#[derive(Debug, Default)]
pub(crate) struct ShelfOfPages
{
    pages: Vec<Page>,
    /// How many pages of a kind there are, and the last of them.
    open: HashMap<Kind, (usize, u32)>,
    known: HashMap<(Kind, u64), Slot>,
}

impl ShelfOfPages
{
    /// Where this texture lies, and whether it is new there.
    pub(crate) fn place(&mut self, texture: &Prepared) -> (Slot, bool)
    {
        let mut hasher = DefaultHasher::new();
        texture.sizes.first().hash(&mut hasher);
        let key = (texture.kind, hasher.finish());
        if let Some(slot) = self.known.get(&key)
        {
            return (*slot, false);
        }
        let slot = self.next_slot(texture.kind);
        self.known.insert(key, slot);
        return (slot, true);
    }

    fn next_slot(&mut self, kind: Kind) -> Slot
    {
        let (count, last) = self.open.get(&kind).copied().unwrap_or_default();
        if count > 0
            && let Some(page) = usize::try_from(last).ok().and_then(|last| return self.pages.get_mut(last)).filter(|page| return page.used < page.layers)
        {
            let layer = page.used;
            page.used = page.used.saturating_add(1);
            return Slot { page: last, layer };
        }
        let fitting = u32::try_from(MOST_BYTES.checked_div(kind.weight()).unwrap_or(1)).unwrap_or(u32::MAX).max(1);
        let layers = LAYERS.get(count).or(LAYERS.last()).copied().unwrap_or(1).min(fitting);
        let number = u32::try_from(self.pages.len()).unwrap_or(u32::MAX);
        self.pages.push(Page { kind, layers, used: 1 });
        self.open.insert(kind, (count.saturating_add(1), number));
        return Slot { page: number, layer: 0 };
    }

    pub(crate) fn page(&self, number: u32) -> Option<Page>
    {
        return self.pages.get(usize::try_from(number).ok()?).copied();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::textures::{Clear, Form};

    fn texture(side: u32, color: u8) -> Prepared
    {
        let kind = Kind { form: Form::Dxt1, width: side, height: side };
        return Prepared { kind, sizes: vec![vec![color; 8]], clear: Clear::Nowhere };
    }

    #[test]
    fn the_same_texture_lies_there_once_and_other_kinds_on_other_pages()
    {
        let mut shelf = ShelfOfPages::default();
        let (first, is_new) = shelf.place(&texture(64, 1));
        assert!(is_new);
        assert_eq!(shelf.place(&texture(64, 1)), (first, false));
        assert_eq!(shelf.place(&texture(64, 2)), (Slot { page: first.page, layer: 1 }, true));
        assert_ne!(shelf.place(&texture(128, 1)).0.page, first.page);
    }

    #[test]
    fn a_full_page_is_followed_by_a_larger_one_that_is_not_too_heavy()
    {
        let mut shelf = ShelfOfPages::default();
        for color in 0..9
        {
            shelf.place(&texture(64, color));
        }
        assert_eq!([0, 1].map(|page| return shelf.page(page).map(|page| return page.layers)), [Some(8), Some(32)]);
        let (slot, _) = shelf.place(&texture(4096, 1));
        assert_eq!(shelf.page(slot.page).map(|page| return page.layers), Some(2));
    }
}
