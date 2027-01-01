//! Where each texture lies on the graphics card. Textures of the same kind lie on one page, as
//! its layers, because changing from one page to the next takes time while the world is
//! drawn. The same texture that several places have is there once, for as long as one of them
//! needs it.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::textures::{Kind, Prepared};

/// A page of a kind has more layers than the one before it, up to so many: of most kinds
/// there are only a few.
const LAYERS: [u32; 4] = [8, 32, 96, 256];
/// A page takes at most so many bytes.
const MOST_BYTES: usize = 24 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
}

impl Page
{
    /// How many bytes it takes, also while some of its layers are empty.
    fn weight(&self) -> usize
    {
        return self.kind.weight().saturating_mul(usize::try_from(self.layers).unwrap_or(usize::MAX));
    }
}

/// A page with its layers that are empty. Those from `fresh` on never had anything.
#[derive(Debug)]
struct Filled
{
    page: Page,
    left: Vec<u32>,
    fresh: u32,
}

impl Filled
{
    fn is_empty(&self) -> bool
    {
        return u32::try_from(self.left.len()).is_ok_and(|left| return left == self.fresh);
    }

    fn next(&mut self) -> Option<u32>
    {
        return self.left.pop().or_else(|| {
            let fresh = self.fresh;
            self.fresh = self.fresh.saturating_add(u32::from(fresh < self.page.layers));
            return (fresh < self.page.layers).then_some(fresh);
        });
    }
}

type Key = (Kind, u64);

#[derive(Debug, Default)]
pub(crate) struct ShelfOfPages
{
    pages: BTreeMap<u32, Filled>,
    /// The number of the next page. None is given twice.
    next: u32,
    /// The pages of each kind.
    of_kind: HashMap<Kind, Vec<u32>>,
    /// Where each texture lies, and how many need it there.
    known: HashMap<Key, (Slot, usize)>,
    keys: HashMap<Slot, Key>,
    bytes: usize,
}

impl ShelfOfPages
{
    /// Where this texture lies, and the page when it is new there. Whoever asked gives it back
    /// with [`Self::give_back`].
    pub(crate) fn place(&mut self, texture: &Prepared) -> (Slot, Option<Page>)
    {
        let mut hasher = DefaultHasher::new();
        texture.sizes.first().hash(&mut hasher);
        let key = (texture.kind, hasher.finish());
        if let Some((slot, users)) = self.known.get_mut(&key)
        {
            *users = users.saturating_add(1);
            return (*slot, None);
        }
        let (slot, page) = self.next_slot(texture.kind);
        self.known.insert(key, (slot, 1));
        self.keys.insert(slot, key);
        return (slot, Some(page));
    }

    fn next_slot(&mut self, kind: Kind) -> (Slot, Page)
    {
        let numbers = self.of_kind.entry(kind).or_default();
        for number in numbers.iter().rev()
        {
            if let Some((layer, page)) = self.pages.get_mut(number).and_then(|filled| return Some((filled.next()?, filled.page)))
            {
                return (Slot { page: *number, layer }, page);
            }
        }
        let fitting = u32::try_from(MOST_BYTES.checked_div(kind.weight()).unwrap_or(1)).unwrap_or(u32::MAX).max(1);
        let layers = LAYERS.get(numbers.len()).or(LAYERS.last()).copied().unwrap_or(1).min(fitting);
        let (number, page) = (self.next, Page { kind, layers });
        self.next = self.next.saturating_add(1);
        numbers.push(number);
        self.bytes = self.bytes.saturating_add(page.weight());
        self.pages.insert(number, Filled { page, left: Vec::new(), fresh: 1 });
        return (Slot { page: number, layer: 0 }, page);
    }

    /// Somebody does not need the texture there any more. Gives the number of its page when
    /// nothing is left on that, and it is gone.
    pub(crate) fn give_back(&mut self, slot: Slot) -> Option<u32>
    {
        let key = *self.keys.get(&slot)?;
        let (_, users) = self.known.get_mut(&key)?;
        *users = users.saturating_sub(1);
        if *users > 0
        {
            return None;
        }
        self.known.remove(&key);
        self.keys.remove(&slot);
        let filled = self.pages.get_mut(&slot.page)?;
        filled.left.push(slot.layer);
        if !filled.is_empty()
        {
            return None;
        }
        let gone = self.pages.remove(&slot.page)?;
        self.bytes = self.bytes.saturating_sub(gone.page.weight());
        if let Some(numbers) = self.of_kind.get_mut(&gone.page.kind)
        {
            numbers.retain(|number| return *number != slot.page);
        }
        return Some(slot.page);
    }

    /// How many bytes all pages take on the graphics card.
    pub(crate) fn bytes(&self) -> usize
    {
        return self.bytes;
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
        let (first, page) = shelf.place(&texture(64, 1));
        assert!(page.is_some());
        let (again, page) = shelf.place(&texture(64, 1));
        assert!(again == first && page.is_none());
        assert_eq!(shelf.place(&texture(64, 2)).0, Slot { page: first.page, layer: 1 });
        assert_ne!(shelf.place(&texture(128, 1)).0.page, first.page);
    }

    #[test]
    fn a_full_page_is_followed_by_a_larger_one_that_is_not_too_heavy()
    {
        let mut shelf = ShelfOfPages::default();
        let layers: Vec<u32> = (0..9).filter_map(|color| return shelf.place(&texture(64, color)).1).map(|page| return page.layers).collect();
        assert_eq!((layers.first(), layers.last()), (Some(&8), Some(&32)));
        assert_eq!(shelf.place(&texture(4096, 1)).1.map(|page| return page.layers), Some(2));
    }

    #[test]
    fn a_texture_goes_when_nobody_needs_it_and_a_page_when_it_is_empty()
    {
        let mut shelf = ShelfOfPages::default();
        let [(one, _), (again, _), (other, _)] = [1, 1, 2].map(|color| return shelf.place(&texture(64, color)));
        let weight = shelf.bytes();
        assert!(weight > 0);
        assert_eq!(shelf.give_back(one), None, "somebody else needs it");
        assert!(shelf.place(&texture(64, 1)).1.is_none() && shelf.give_back(one).is_none());
        assert_eq!(shelf.give_back(again), None, "the other one is still there");
        let (third, page) = shelf.place(&texture(64, 3));
        assert!(third == one && page.is_some(), "it takes the empty place");
        assert_eq!((shelf.give_back(third), shelf.give_back(other)), (None, Some(one.page)));
        assert_eq!(shelf.bytes(), 0);
        assert_eq!(shelf.place(&texture(64, 1)).0, Slot { page: one.page + 1, layer: 0 }, "its number is not used again");
        assert_eq!(shelf.give_back(other), None, "it is not there any more");
    }
}
