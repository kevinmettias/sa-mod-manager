//! Memory and fuel one sandboxed operation may use.

use wasmtime::{ResourceLimiter, StoreLimits, StoreLimitsBuilder};

const MEBIBYTE: usize = 1024 * 1024;

/// Largest module linear memory for an operation that answers in JSON, and the
/// largest JSON answer or file range any operation may move.
pub(crate) const MAX_MEMORY_BYTES: usize = 64 * MEBIBYTE;
/// Largest RGBA image a module may answer with: 8192x8192. The largest map
/// known today, a 6144x6144 texture, takes 144 MB.
pub(crate) const MAX_IMAGE_BYTES: usize = 256 * MEBIBYTE;
/// Largest module linear memory for `map_image`: the largest image plus the
/// 64 MB every operation gets, doubled because the packed source texture and
/// the module's own working data are in memory while the pixels are written.
const MAX_IMAGE_MEMORY_BYTES: usize = MAX_IMAGE_BYTES + 2 * MAX_MEMORY_BYTES;
/// Largest side of a map icon. A game draws them in 16 to 128 pixels; one that
/// keeps them as shapes gives them larger.
pub(crate) const MAX_ICON_SIDE: u32 = 512;
/// The most map icons a module may answer with. The game with the most has
/// about a thousand.
pub(crate) const MAX_ICONS: usize = 2048;
/// The pixels of all the map icons of an answer together.
pub(crate) const MAX_ICONS_BYTES: usize = 64 * MEBIBYTE;
/// Largest module linear memory for `map_icons`: the icons, and the packed
/// textures they come from.
const MAX_ICONS_MEMORY_BYTES: usize = MAX_ICONS_BYTES + MAX_MEMORY_BYTES;
/// Largest module linear memory for one part of `map_drawing`, and for what the world is
/// made of: the files a part of the world is kept in, of up to 40 MB, and the shapes made
/// of them.
const MAX_DRAWING_MEMORY_BYTES: usize = 2 * MAX_MEMORY_BYTES;
/// Fuel granted to one module invocation. About one instruction takes one, and the most that
/// any shipped module takes is 2.2 billion, to find the places of a game in its scripts.
const SANDBOX_FUEL: u64 = 10_000_000_000;
/// Fuel granted to an operation that reads a whole map texture. The largest one of a game,
/// 6144x6144 points in DXT1, takes about 2.5 billion, so larger ones and slower pixel
/// formats fit too.
const IMAGE_FUEL: u64 = 20_000_000_000;

/// What one operation may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OperationLimits
{
    pub(crate) memory_bytes: usize,
    pub(crate) fuel: u64,
}

impl OperationLimits
{
    /// Only the operations that read or return whole textures get more than the
    /// standard limits.
    pub(crate) fn for_operation(operation: &str) -> Self
    {
        return match operation
        {
            "map_image" => Self {
                memory_bytes: MAX_IMAGE_MEMORY_BYTES,
                fuel: IMAGE_FUEL,
            },
            "map_icons" => Self {
                memory_bytes: MAX_ICONS_MEMORY_BYTES,
                fuel: IMAGE_FUEL,
            },
            "map_drawing" => Self {
                memory_bytes: MAX_DRAWING_MEMORY_BYTES,
                fuel: IMAGE_FUEL,
            },
            // A shape whose geometries each wear their own texture carries several surfaces,
            // and a GTA V drawable's material tables are read with it on every request.
            "world_shapes" => Self {
                memory_bytes: 48 * MAX_DRAWING_MEMORY_BYTES,
                fuel: 100_000_000_000_000,
            },
            // A world whose archives have no readable index (GTA V) is scanned block by block,
            // which takes many times the instructions of a world read from lists; a texture
            // read decompresses a whole dictionary for each texture a geometry of it wears.
            "world" => Self {
                memory_bytes: 48 * MAX_DRAWING_MEMORY_BYTES,
                fuel: 16_000_000_000_000,
            },
            "world_textures" => Self {
                memory_bytes: 48 * MAX_DRAWING_MEMORY_BYTES,
                fuel: 200_000_000_000_000,
            },
            "source_identity" => Self {
                memory_bytes: MAX_MEMORY_BYTES,
                fuel: IMAGE_FUEL,
            },
            _ => Self {
                memory_bytes: MAX_MEMORY_BYTES,
                fuel: SANDBOX_FUEL,
            },
        };
    }
}

/// Bytes as whole megabytes, rounded up, for messages.
pub(crate) fn megabytes(bytes: usize) -> usize
{
    return bytes.div_ceil(MEBIBYTE);
}

/// Store limits that remember the memory request they refused, so a module that
/// dies on a failed allocation can be reported as out of memory.
pub(crate) struct SandboxLimiter
{
    limits: StoreLimits,
    refused_memory_bytes: Option<usize>,
}

impl SandboxLimiter
{
    pub(crate) fn new(limits: OperationLimits) -> Self
    {
        return Self {
            limits: StoreLimitsBuilder::new()
                .memory_size(limits.memory_bytes)
                .table_elements(10_000)
                .instances(1)
                .tables(4)
                .memories(1)
                .build(),
            refused_memory_bytes: None,
        };
    }

    /// The last memory size the module asked for and did not get.
    pub(crate) fn refused_memory_bytes(&self) -> Option<usize>
    {
        return self.refused_memory_bytes;
    }
}

impl ResourceLimiter for SandboxLimiter
{
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool>
    {
        let allowed = self.limits.memory_growing(current, desired, maximum)?;
        self.refused_memory_bytes = if allowed { None } else { Some(desired) };
        return Ok(allowed);
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool>
    {
        return self.limits.table_growing(current, desired, maximum);
    }

    fn instances(&self) -> usize
    {
        return self.limits.instances();
    }

    fn tables(&self) -> usize
    {
        return self.limits.tables();
    }

    fn memories(&self) -> usize
    {
        return self.limits.memories();
    }
}
