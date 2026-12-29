//! What lies on the graphics card: the pages with textures, and the corners and triangles of
//! the bodies that came together in a block each.

use std::collections::HashMap;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::loading::{Loading, Ready};
use crate::mesh::{CORNER_BYTES, Mesh, Part};
use crate::shelf_of_pages::{Page, Slot};
use crate::textures::Prepared;

/// Bodies that came together, one after the other. It goes with the last of them.
pub(super) struct Block
{
    pub(super) corners: wgpu::Buffer,
    pub(super) numbers: wgpu::Buffer,
    bodies: usize,
}

/// Where a body lies.
pub(super) struct Stored
{
    pub(super) block: u64,
    /// The number of its first corner in the block.
    pub(super) corner: i32,
    pub(super) parts: Vec<Part>,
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
    blocks: HashMap<u64, Block>,
    /// The number of the next block.
    next: u64,
    pub(super) bodies: HashMap<u32, Stored>,
    pub(super) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The card had no room for something, which is left out.
    pub(super) is_full: bool,
}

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
        return Self { pages: HashMap::new(), blocks: HashMap::new(), next: 0, bodies: HashMap::new(), layout, sampler, is_full: false };
    }

    /// Take what is ready, up to about so many bytes. Returns whether anything came.
    pub(super) fn take(&mut self, card: Card<'_>, loading: &Loading, most: usize) -> bool
    {
        let mut taken = 0_usize;
        let mut is_new = false;
        while taken < most
        {
            let Ok(ready) = loading.ready.try_recv() else
            {
                break;
            };
            is_new = true;
            taken = taken.saturating_add(match ready
            {
                Ready::Texture { slot, page, texture } => self.lay(card, slot, page, &texture),
                Ready::Bodies(bodies) => self.store(card, &bodies),
                Ready::Gone(bodies) =>
                {
                    self.let_go(&bodies);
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

    /// Put some bodies into a block of their own.
    fn store(&mut self, card: Card<'_>, bodies: &[(u32, Mesh)]) -> usize
    {
        let mut corners: Vec<u8> = Vec::with_capacity(bodies.iter().map(|(_, mesh)| return mesh.corners.len()).sum());
        let mut numbers: Vec<u8> = Vec::with_capacity(bodies.iter().map(|(_, mesh)| return mesh.numbers.len().saturating_mul(4)).sum());
        let block = self.next;
        let mut stored: Vec<(u32, Stored)> = Vec::with_capacity(bodies.len());
        for (number, mesh) in bodies.iter().filter(|(_, mesh)| return !mesh.numbers.is_empty())
        {
            let before = u32::try_from(numbers.len() / 4).unwrap_or(u32::MAX);
            let parts = mesh.parts.iter().map(|part| return Part { first: part.first.saturating_add(before), ..*part }).collect();
            let corner = i32::try_from(corners.len().checked_div(CORNER_BYTES).unwrap_or(0)).unwrap_or(i32::MAX);
            corners.extend(&mesh.corners);
            numbers.extend(mesh.numbers.iter().flat_map(|number| return number.to_le_bytes()));
            stored.push((*number, Stored { block, corner, parts }));
        }
        if stored.is_empty()
        {
            return 0;
        }
        let buffer = |label: &str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            let buffer = made(card.device, || return card.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }))?;
            card.queue.write_buffer(&buffer, 0, bytes);
            return Some(buffer);
        };
        let Some((corners_there, numbers_there)) = buffer("corners", &corners, wgpu::BufferUsages::VERTEX).zip(buffer("numbers", &numbers, wgpu::BufferUsages::INDEX)) else
        {
            self.is_full = true;
            return 0;
        };
        self.blocks.insert(block, Block { corners: corners_there, numbers: numbers_there, bodies: stored.len() });
        self.bodies.extend(stored);
        self.next = self.next.saturating_add(1);
        return corners.len().saturating_add(numbers.len());
    }

    fn let_go(&mut self, bodies: &[u32])
    {
        for number in bodies
        {
            let Some(stored) = self.bodies.remove(number) else
            {
                continue;
            };
            let is_empty = self.blocks.get_mut(&stored.block).is_some_and(|block| {
                block.bodies = block.bodies.saturating_sub(1);
                return block.bodies == 0;
            });
            if is_empty
            {
                self.blocks.remove(&stored.block);
            }
        }
    }

    pub(super) fn block(&self, number: u64) -> Option<&Block>
    {
        return self.blocks.get(&number);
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
        let Some((device, _queue)) = card() else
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
