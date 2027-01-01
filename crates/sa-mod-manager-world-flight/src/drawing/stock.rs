//! What lies on the graphics card: the pages with textures, and the corners and triangles of
//! the bodies, those that came together in a block.

use std::collections::HashMap;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use super::halls::{Halls, Room};
use super::orders::{KindOfPart, Kinds};
use crate::loading::{Loading, Ready};
use crate::mesh::{CORNER_BYTES, Part};
use crate::packed::{Packed, PackedBody, Version};
use crate::shelf_of_pages::{Page, Slot};
use crate::simpler::LEVELS;
use crate::textures::Prepared;

/// Bodies that came together: first all their corners and then their triangles. It goes with
/// the last of them.
struct Block
{
    room: Room,
    bodies: usize,
}

/// Where a body lies.
pub(super) struct Stored
{
    block: u64,
    /// The number of its first corner in the hall it lies in.
    pub(super) corner: i32,
    /// It itself, and then its simpler versions.
    pub(super) versions: [Version<KindOfPart>; LEVELS],
}

struct StoredPage
{
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

pub(super) struct Stock
{
    /// Without a page there was no room for it.
    pages: HashMap<u32, Option<StoredPage>>,
    /// What the parts of the bodies are drawn with.
    pub(super) kinds: Kinds,
    halls: Halls,
    /// What the halls are on the graphics card.
    buffers: HashMap<u32, wgpu::Buffer>,
    blocks: HashMap<u64, Block>,
    /// The number of the next block.
    next: u64,
    /// By the numbers of the bodies.
    bodies: Vec<Option<Stored>>,
    pub(super) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The card had no room for something, which is left out.
    pub(super) is_full: bool,
}

/// The block of a body that has no triangle.
const NO_BLOCK: u64 = u64::MAX;

/// The card and the way to it.
#[derive(Clone, Copy)]
pub(super) struct Card<'a>
{
    pub(super) device: &'a wgpu::Device,
    pub(super) queue: &'a wgpu::Queue,
}

/// What is made on the graphics card, or nothing when that has no room for it. Without this a
/// full card would end the program.
fn made<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Option<T>
{
    // A texture without room is told as one that was asked for in a wrong way.
    let kinds = [wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation];
    for kind in kinds
    {
        device.push_error_scope(kind);
    }
    let made = make();
    let failures = kinds.map(|_| {
        let mut failure = pin!(device.pop_error_scope());
        // It is known at once here; only in a browser one has to wait for it.
        return matches!(failure.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(Some(_)));
    });
    return (!failures.contains(&true)).then_some(made);
}

impl Stock
{
    pub(super) fn new(device: &wgpu::Device) -> Self
    {
        let entry = |binding: u32, ty: wgpu::BindingType| return wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let skins = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skins"),
            entries: &[entry(0, skins), entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("skins"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..wgpu::SamplerDescriptor::default()
        });
        return Self { pages: HashMap::new(), kinds: Kinds::default(), halls: Halls::default(), buffers: HashMap::new(), blocks: HashMap::new(), next: 0, bodies: Vec::new(), layout, sampler, is_full: false };
    }

    /// Take what is ready, up to about so many bytes and for about so long. Returns whether
    /// anything came.
    pub(super) fn take(&mut self, card: Card<'_>, loading: &Loading, (most, long): (usize, Duration)) -> bool
    {
        let begun = Instant::now();
        let mut taken = 0_usize;
        let mut is_new = false;
        while taken < most && begun.elapsed() < long
        {
            let Ok(ready) = loading.ready.try_recv() else
            {
                break;
            };
            is_new = true;
            taken = taken.saturating_add(match ready
            {
                Ready::Texture { slot, page, texture } => self.lay(card, slot, page, &texture),
                Ready::Bodies(packed) => self.store(card, packed),
                Ready::Gone(bodies) =>
                {
                    self.let_go(&bodies);
                    0
                }
                Ready::PageGone(page) =>
                {
                    self.pages.remove(&page);
                    self.is_full = false;
                    0
                }
            });
        }
        return is_new;
    }

    pub(super) fn skins(&self, page: u32) -> Option<&wgpu::BindGroup>
    {
        return self.pages.get(&page)?.as_ref().map(|page| return &page.group);
    }

    fn lay(&mut self, card: Card<'_>, slot: Slot, page: Page, texture: &Prepared) -> usize
    {
        let kind = page.kind;
        let stored = self.pages.entry(slot.page).or_insert_with(|| {
            let texture = made(card.device, || return card.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("page"),
                size: wgpu::Extent3d { width: kind.width, height: kind.height, depth_or_array_layers: page.layers },
                mip_level_count: kind.sizes(),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: kind.format(),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            }))?;
            let view = texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..wgpu::TextureViewDescriptor::default() });
            let group = card.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("page"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            return Some(StoredPage { texture, group });
        });
        let Some(stored) = stored else
        {
            self.is_full = true;
            return 0;
        };
        let block = kind.format().block_dimensions().0;
        for (size, bytes) in (0..kind.sizes()).zip(&texture.sizes)
        {
            // Blocks can reach over the sides of a small size.
            let [width, height] = kind.side_of(size).map(|side| return side.next_multiple_of(block));
            card.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &stored.texture,
                    mip_level: size,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: slot.layer },
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(kind.row_bytes(size)), rows_per_image: None },
                wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            );
        }
        return kind.weight();
    }

    /// Give some bodies a block of their own.
    fn store(&mut self, card: Card<'_>, packed: Packed) -> usize
    {
        let bytes = packed.bytes.len();
        for number in &packed.empty
        {
            // It can be drawn, and nothing of it is missing then.
            self.put(*number, Stored { block: NO_BLOCK, corner: 0, versions: std::array::from_fn(|_| return Version { parts: Vec::new(), in_shadow: Vec::new() }) });
        }
        if packed.bodies.is_empty()
        {
            return 0;
        }
        let Some(room) = self.room_for(card, u64::try_from(bytes).unwrap_or(u64::MAX)) else
        {
            self.is_full = true;
            return 0;
        };
        if let Some(hall) = self.buffers.get(&room.hall)
        {
            card.queue.write_buffer(hall, room.start, &packed.bytes);
        }
        let begin = usize::try_from(room.start).unwrap_or(usize::MAX);
        let first_corner = begin / CORNER_BYTES;
        let first_number = u32::try_from(begin.saturating_add(packed.of_corners) / 4).unwrap_or(u32::MAX);
        let block = self.next;
        self.next = self.next.saturating_add(1);
        self.blocks.insert(block, Block { room, bodies: packed.bodies.len() });
        for PackedBody { number, corner, versions } in packed.bodies
        {
            let versions = versions.map(|Version { parts, in_shadow }| {
                let [parts, in_shadow] = [parts, in_shadow].map(|parts| {
                    let there = parts.into_iter().map(|part| return Part { first: part.first.saturating_add(first_number), ..part });
                    return there.map(|part| return self.kinds.part(&part, room.hall)).collect();
                });
                return Version { parts, in_shadow };
            });
            let corner = i32::try_from(corner.saturating_add(first_corner)).unwrap_or(i32::MAX);
            self.put(number, Stored { block, corner, versions });
        }
        return bytes;
    }

    fn put(&mut self, number: u32, stored: Stored)
    {
        let Ok(at) = usize::try_from(number) else
        {
            return;
        };
        if self.bodies.len() <= at
        {
            self.bodies.resize_with(at.saturating_add(1), || return None);
        }
        if let Some(place) = self.bodies.get_mut(at)
        {
            *place = Some(stored);
        }
    }

    /// A place for a block, in a new hall when none has room.
    fn room_for(&mut self, card: Card<'_>, bytes: u64) -> Option<Room>
    {
        if let Some(room) = self.halls.take(bytes)
        {
            return Some(room);
        }
        let hall = |size: u64| {
            let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST;
            return made(card.device, || return card.device.create_buffer(&wgpu::BufferDescriptor { label: Some("hall"), size, usage, mapped_at_creation: false })).map(|buffer| return (size, buffer));
        };
        // A card that is nearly full may still have room for the block alone.
        let (size, buffer) = hall(Halls::wanted(bytes)).or_else(|| return hall(bytes))?;
        self.buffers.insert(self.halls.open(size), buffer);
        return self.halls.take(bytes);
    }

    fn let_go(&mut self, bodies: &[u32])
    {
        for number in bodies
        {
            let Some(stored) = usize::try_from(*number).ok().and_then(|at| return self.bodies.get_mut(at)?.take()) else
            {
                continue;
            };
            let is_empty = self.blocks.get_mut(&stored.block).is_some_and(|block| {
                block.bodies = block.bodies.saturating_sub(1);
                return block.bodies == 0;
            });
            if is_empty
                && let Some(block) = self.blocks.remove(&stored.block)
                && self.halls.give(block.room)
            {
                self.buffers.remove(&block.room.hall);
                self.kinds.close(block.room.hall);
            }
        }
    }

    /// Where a body lies, when it is there.
    pub(super) fn body(&self, number: u32) -> Option<&Stored>
    {
        return self.bodies.get(usize::try_from(number).ok()?)?.as_ref();
    }

    pub(super) fn hall(&self, number: u32) -> Option<&wgpu::Buffer>
    {
        return self.buffers.get(&number);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::test_card::card;

    #[test]
    fn a_card_without_room_gives_nothing_and_goes_on()
    {
        let Some((device, _queue, _alone)) = card() else
        {
            eprintln!("skipped: this PC has no graphics card that can draw a world");
            return;
        };
        let texture = |side: u32, layers: u32| {
            return made(&device, || return device.create_texture(&wgpu::TextureDescriptor {
                label: Some("page"),
                size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }));
        };
        let most = device.limits().max_texture_dimension_2d.min(16_384);
        assert!(texture(64, 1).is_some());
        assert!(texture(most, 256).is_none(), "a thousand gigabytes at the most");
        assert!(texture(64, 1).is_some(), "it goes on with what has room");
    }
}
