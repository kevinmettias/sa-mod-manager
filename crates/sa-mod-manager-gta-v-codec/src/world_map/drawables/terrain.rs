//! Four terrain samplers share the first UV set. The green and blue
//! channels of COLOR1 select the pair, then the texture within the pair.

use super::{DrawableMesh, GEOMETRY_CORNER_DATA, GEOMETRY_STRIDE, VertexLayout, number, read_u16_le_at, system_offset};
use super::super::pixels::{PixelFormat, decode_block};
use sa_mod_manager_world_scene::{PackedTexture, PixelForm};

const SAMPLERS: [u32; 4] = [3_464_205_966, 3_632_507_550, 851_042_057, 1_024_521_143];

#[derive(Default)]
pub(super) struct Layers
{
    colors: [Option<String>; 4],
    mask: Option<String>,
}

impl Layers
{
    pub(super) fn bind(&mut self, parameter: u32, name: &str)
    {
        if parameter == 3_228_957_110
        {
            self.mask = Some(name.to_ascii_lowercase());
        }
        if let Some((_, layer)) = SAMPLERS.iter().zip(&mut self.colors).find(|(hash, _)| return **hash == parameter)
        {
            *layer = Some(name.to_string());
        }
    }

    pub(super) fn surfaces(&self, bytes: &[u8], geometry: usize, mesh: &DrawableMesh, masks: &[PackedTexture], used: &mut Vec<String>) -> Option<Vec<DrawableMesh>>
    {
        if mesh.render_bucket != 0 || self.colors.iter().any(Option::is_none)
        {
            return None;
        }
        let stride = usize::from(read_u16_le_at(bytes, geometry.checked_add(GEOMETRY_STRIDE)?)?);
        let layout = VertexLayout::read(bytes, geometry, stride)?;
        let color = layout.blend?;
        let data = system_offset(bytes, geometry.checked_add(GEOMETRY_CORNER_DATA)?)?;
        let vertices = bytes.get(data..data.checked_add(mesh.corners.len().checked_mul(stride)?)?)?;
        let control = self.mask.as_deref().zip(layout.mask_uv)
            .filter(|_| return mesh.corners.iter().any(|corner| return corner.alpha < 255));
        let sampler = control.and_then(|(name, offset)| {
            if !used.iter().any(|known| return known == name)
            {
                used.push(name.to_string());
            }
            let texture = masks.iter().find(|texture| return texture.name.eq_ignore_ascii_case(name))?;
            return Some((texture, offset));
        });
        let mut weights = Vec::with_capacity(mesh.corners.len());
        for vertex in vertices.chunks_exact(stride)
        {
            let [_, g, b, _] = *vertex.get(color..)?.first_chunk::<4>()?;
            weights.push(shares(g, b));
        }
        // The world index is built before any masks are needed. Keep its
        // layer numbers even when the mask brings a dormant layer into use.
        let order = ordered(&weights);
        if let Some((texture, offset)) = sampler
        {
            for ((vertex, corner), weight) in vertices.chunks_exact(stride).zip(&mesh.corners).zip(&mut weights)
            {
                if corner.alpha == 255
                {
                    continue;
                }
                let uv = [number(vertex, offset)?, number(vertex, offset.checked_add(4)?)?];
                if let Some(mask) = sample(texture, uv)
                {
                    let [_, g, b, _] = *vertex.get(color..)?.first_chunk::<4>()?;
                    *weight = combined([g, b], mask, corner.alpha);
                }
            }
        }
        return self.split(mesh, &weights, order, control.is_some());
    }

    fn split(&self, mesh: &DrawableMesh, weights: &[[u32; 4]], order: [usize; 4], keep_slots: bool) -> Option<Vec<DrawableMesh>>
    {
        // Start with the most common layer so a missing overlay cannot
        // expose an unrelated base. Alpha compositing needs each weight
        // divided by the accumulated weight up to and including that layer.
        let mut surfaces = Vec::new();
        let mut sums = vec![0_u32; weights.len()];
        for layer in order
        {
            let name = self.colors.get(layer)?.as_ref()?;
            let base = surfaces.is_empty();
            let opacity: Vec<u8> = weights.iter().zip(&mut sums).map(|(row, sum)| {
                let part = row.get(layer).copied().unwrap_or_default();
                *sum = sum.saturating_add(part);
                // A fully opaque layer still has to run after the depth pass.
                return if base { 255 } else { part.saturating_mul(255).saturating_add(*sum / 2).checked_div(*sum).unwrap_or(0).min(254) as u8 };
            }).collect();
            let mut corners = Vec::new();
            let mut triangles = Vec::new();
            let mut assigned = vec![None; weights.len()];
            for face in &mesh.triangles
            {
                if !face.iter().any(|&i| return opacity.get(usize::from(i)).is_some_and(|a| return *a > 0))
                {
                    continue;
                }
                let mut mapped = [0; 3];
                for (target, index) in mapped.iter_mut().zip(face)
                {
                    let index = usize::from(*index);
                    let entry = assigned.get_mut(index)?;
                    if entry.is_none()
                    {
                        let mut corner = *mesh.corners.get(index)?;
                        corner.alpha = *opacity.get(index)?;
                        *entry = Some(u16::try_from(corners.len()).ok()?);
                        corners.push(corner);
                    }
                    *target = (*entry)?;
                }
                triangles.push(mapped);
            }
            if keep_slots || !triangles.is_empty()
            {
                surfaces.push(DrawableMesh {
                    terrain: true, corners, triangles, diffuse: Some(name.clone()), textures: vec![name.clone()],
                    render_bucket: if base { 0 } else { 2 },
                });
            }
        }
        return Some(surfaces);
    }
}

fn ordered(weights: &[[u32; 4]]) -> [usize; 4]
{
    let mut order = [0, 1, 2, 3];
    order.sort_by_cached_key(|&index| return std::cmp::Reverse(weights.iter().filter_map(|row| return row.get(index)).map(|part| return u64::from(*part)).sum::<u64>()));
    return order;
}

fn combined(color: [u8; 2], mask: [u8; 2], alpha: u8) -> [u32; 4]
{
    let mix = |a: u8, b: u8| {
        let of = |part: u8, share: u8| return u32::from(part).saturating_mul(u32::from(share));
        // The share of the other one is what is left of 255, which are all bits of the byte turned round.
        return (of(a, alpha).saturating_add(of(b, !alpha)).saturating_add(127) / 255) as u8;
    };
    return shares(mix(color[0], mask[0]), mix(color[1], mask[1]));
}

/// Only decode the blocks touched by the secondary UVs. Coordinates
/// repeat on both sides of zero. Sample about pixel centres.
fn sample(texture: &PackedTexture, [u, v]: [f32; 2]) -> Option<[u8; 2]>
{
    if !u.is_finite() || !v.is_finite()
    {
        return None;
    }
    let format = match texture.form
    {
        PixelForm::Dxt1 => PixelFormat::Bc1,
        PixelForm::Dxt5 => PixelFormat::Bc3,
        _ => return None,
    };
    let axis = |coordinate: f32, size: u32| {
        let size = i32::try_from(size).ok().filter(|size| return (1..=4096).contains(size))?;
        // cast: allow a position within a texture of at most 4096 pixels
        let position = coordinate.rem_euclid(1.0) * size as f32 - 0.5;
        let whole = position.floor();
        // cast: allow the lowest index is -1 and the highest 4095
        let at = whole as i32;
        return Some((at.rem_euclid(size) as usize, at.saturating_add(1).rem_euclid(size) as usize, position - whole));
    };
    let (x, right, dx) = axis(u, texture.width)?;
    let (y, down, dy) = axis(v, texture.height)?;
    let wide = usize::try_from(texture.width).ok()?.div_ceil(4);
    let data = texture.sizes.first()?;
    let mut last = usize::MAX;
    let mut pixels = [[0; 4]; 16];
    let mut point = |x: usize, y: usize| {
        let offset = (y / 4).saturating_mul(wide).saturating_add(x / 4).saturating_mul(format.block_bytes());
        if last != offset
        {
            pixels = decode_block(data.get(offset..)?, format)?;
            last = offset;
        }
        let [_, green, blue, _] = *pixels.get((y % 4) << 2 | (x % 4))?;
        return Some([green, blue]);
    };
    let (a, b, c, d) = (point(x, y)?, point(right, y)?, point(x, down)?, point(right, down)?);
    let between = |one: [f32; 2], other: [f32; 2], share: f32| return [one[0] * (1.0 - share) + other[0] * share, one[1] * (1.0 - share) + other[1] * share];
    let row = |left: [u8; 2], right: [u8; 2]| return between(left.map(f32::from), right.map(f32::from), dx);
    // cast: allow a convex combination of bytes
    return Some(between(row(a, b), row(c, d), dy).map(|part| return part.round() as u8));
}

fn shares(green: u8, blue: u8) -> [u32; 4]
{
    let of = |one: u8, other: u8| return u32::from(one).saturating_mul(u32::from(other));
    return [of(!green, !blue), of(!green, blue), of(green, !blue), of(green, blue)];
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use super::super::DrawableCorner;

    #[test]
    fn a_wrapping_mask_blends_at_texel_centres_and_respects_vertex_alpha()
    {
        let mut texture = PackedTexture {
            name: "control".to_string(), width: 8, height: 4,
            form: PixelForm::Dxt1, is_open: false,
            sizes: vec![vec![224, 7, 0, 0, 0, 0, 0, 0, 31, 0, 0, 0, 0, 0, 0, 0]],
        };
        assert_eq!(sample(&texture, [0.0625, 0.125]), Some([255, 0]));
        assert_eq!(sample(&texture, [-0.0625, 1.125]), Some([0, 255]));
        assert_eq!(sample(&texture, [0.0, 0.0]), Some([128, 128]));
        assert_eq!(combined([1, 2], [3, 4], 255), shares(1, 2));
        assert_eq!(combined([1, 2], [3, 4], 0), shares(3, 4));
        assert_eq!(combined([0, 255], [255, 0], 127), shares(128, 127));
        texture.sizes.clear();
        assert!(sample(&texture, [0.5, 0.0]).is_none());
    }

    #[test]
    fn ground_stays_solid_while_rock_fades_over_it()
    {
        let layers = Layers { colors: ["grass", "rock", "sand", "dust"].map(|name| return Some(name.to_string())), mask: None };
        let corner = DrawableCorner { ambient: 255, place: [0.0; 3], normal: [0.0, 0.0, 1.0], texture: [2.0, 3.0], alpha: 0 };
        let mesh = DrawableMesh { terrain: false, corners: vec![corner; 4], triangles: vec![[0, 1, 2], [1, 2, 3]], diffuse: None, textures: Vec::new(), render_bucket: 0 };
        let weights = [shares(0, 128), shares(0, 0), shares(0, 0), shares(0, 0)];
        let split = layers.split(&mesh, &weights, ordered(&weights), false).expect("split");
        let indexed = layers.split(&mesh, &weights, ordered(&weights), true).expect("masked");
        assert_eq!(indexed.len(), 4);
        assert!(indexed[3].triangles.is_empty());
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].triangles.len(), 2);
        assert!(split[0].corners.iter().all(|c| return c.alpha == 255));
        assert_eq!(split[1].diffuse.as_deref(), Some("rock"));
        assert_eq!(split[1].triangles, [[0, 1, 2]]);
        assert_eq!(split[1].corners[0].alpha, 128);
        assert_eq!(split[1].corners[0].texture, corner.texture);
        assert_eq!(shares(255, 0), [0, 0, 65025, 0]);
        assert_eq!(shares(255, 255), [0, 0, 0, 65025]);
    }
}
