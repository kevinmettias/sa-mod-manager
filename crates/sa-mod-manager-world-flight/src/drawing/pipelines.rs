//! The ways the graphics card draws: the sky, what is solid, has holes or is thin, the
//! shadows, the water, and at last the finished picture.

use crate::mesh::CORNER_BYTES;

/// Every point of the picture is looked at so many times, for smooth edges.
pub(super) const SAMPLES: u32 = 4;
pub(super) const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(super) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(super) const SHADOW_DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

pub(super) struct Pipelines
{
    pub(super) sky: wgpu::RenderPipeline,
    pub(super) solid: wgpu::RenderPipeline,
    /// The same for a view in which something has to be seen through it. It takes more time.
    pub(super) opened: wgpu::RenderPipeline,
    pub(super) holed: wgpu::RenderPipeline,
    pub(super) layer: wgpu::RenderPipeline,
    pub(super) thin: wgpu::RenderPipeline,
    /// For the close and for the wide shadow, of what is solid and of what has holes.
    pub(super) shadows: [[wgpu::RenderPipeline; 2]; 2],
    pub(super) water: wgpu::RenderPipeline,
    pub(super) show: wgpu::RenderPipeline,
    pub(super) view_layout: wgpu::BindGroupLayout,
    /// The shadows and the paint on the ground, and for the water the depth of what lies under
    /// it as well.
    pub(super) light_layout: wgpu::BindGroupLayout,
    pub(super) water_layout: wgpu::BindGroupLayout,
    pub(super) show_layout: wgpu::BindGroupLayout,
}

/// What differs between the ways to draw something of the world.
struct Way<'a>
{
    name: &'a str,
    layout: &'a wgpu::PipelineLayout,
    vertex: &'a str,
    fragment: Option<&'a str>,
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
    depth: wgpu::DepthStencilState,
    blend: Option<wgpu::BlendState>,
    is_covered_in_part: bool,
    is_shadow: bool,
}

fn layout(device: &wgpu::Device, name: &str, entries: &[(wgpu::ShaderStages, wgpu::BindingType)]) -> wgpu::BindGroupLayout
{
    let entries: Vec<_> = (0..).zip(entries).map(|(binding, (visibility, ty))| return wgpu::BindGroupLayoutEntry { binding, visibility: *visibility, ty: *ty, count: None }).collect();
    return device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(name), entries: &entries });
}

fn picture_of(sample_type: wgpu::TextureSampleType, view_dimension: wgpu::TextureViewDimension, multisampled: bool) -> wgpu::BindingType
{
    return wgpu::BindingType::Texture { sample_type, view_dimension, multisampled };
}

fn buffer_of(ty: wgpu::BufferBindingType) -> wgpu::BindingType
{
    return wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
}

impl Pipelines
{
    /// `shown_as` is the form of the picture that the finished one is put into.
    pub(super) fn new(device: &wgpu::Device, skins: &wgpu::BindGroupLayout, shown_as: wgpu::TextureFormat) -> Self
    {
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let view_layout = layout(device, "view", &[
            (both, buffer_of(wgpu::BufferBindingType::Uniform)),
            (wgpu::ShaderStages::VERTEX, buffer_of(wgpu::BufferBindingType::Storage { read_only: true })),
        ]);
        let shadows = (fragment, picture_of(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2Array, false));
        let compared = (fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison));
        let paint = (fragment, picture_of(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2, false));
        let smooth = (fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let light_layout = layout(device, "light", &[shadows, compared, paint, smooth]);
        let under_water = (fragment, picture_of(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2, true));
        let water_layout = layout(device, "light on water", &[shadows, compared, paint, smooth, under_water]);
        let show_layout = layout(device, "show", &[
            (fragment, picture_of(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2, false)),
            (fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ]);
        let world = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("world"), source: wgpu::ShaderSource::Wgsl(include_str!("world.wgsl").into()) });
        let laid_out = |groups: &[&wgpu::BindGroupLayout]| return device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("world"), bind_group_layouts: groups, push_constant_ranges: &[] });
        let (in_light, in_shadow) = (laid_out(&[&view_layout, skins, &light_layout]), laid_out(&[&view_layout, skins]));
        let (on_water, in_air) = (laid_out(&[&view_layout, skins, &water_layout]), laid_out(&[&view_layout]));

        let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4, 4 => Snorm8x4, 5 => Uint32];
        let thing = wgpu::vertex_attr_array![6 => Uint32];
        let place = wgpu::vertex_attr_array![0 => Float32x3];
        let stride = |bytes: usize| return u64::try_from(bytes).unwrap_or(u64::MAX);
        let of_things = [
            wgpu::VertexBufferLayout { array_stride: stride(CORNER_BYTES), step_mode: wgpu::VertexStepMode::Vertex, attributes: &corner },
            wgpu::VertexBufferLayout { array_stride: 4, step_mode: wgpu::VertexStepMode::Instance, attributes: &thing },
        ];
        let of_water = [wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &place }];
        let depth = |compare: wgpu::CompareFunction, is_kept: bool| {
            return wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: is_kept, depth_compare: compare, stencil: wgpu::StencilState::default(), bias: wgpu::DepthBiasState::default() };
        };
        let of_shadow = wgpu::DepthStencilState { format: SHADOW_DEPTH, ..depth(wgpu::CompareFunction::Less, true) };
        let over = Some(wgpu::BlendState::ALPHA_BLENDING);
        let way = |name, vertex, fragment, depth| {
            return Way { name, layout: &in_light, vertex, fragment: Some(fragment), buffers: &of_things, depth, blend: None, is_covered_in_part: false, is_shadow: false };
        };
        let shadow = |vertex, fragment| {
            return made(device, &world, &Way { name: "shadow", layout: &in_shadow, vertex, fragment, buffers: &of_things, depth: of_shadow.clone(), blend: None, is_covered_in_part: false, is_shadow: true });
        };
        let nearer = || return depth(wgpu::CompareFunction::Greater, true);
        return Self {
            sky: made(device, &world, &Way { buffers: &[], layout: &in_air, ..way("sky", "sheet", "sky", depth(wgpu::CompareFunction::Always, false)) }),
            solid: made(device, &world, &way("solid", "stand", "solid", nearer())),
            opened: made(device, &world, &way("opened", "stand", "opened", nearer())),
            holed: made(device, &world, &Way { is_covered_in_part: true, ..way("holed", "stand", "holed", nearer()) }),
            layer: made(device, &world, &Way { blend: over, ..way("layer", "stand", "layer", depth(wgpu::CompareFunction::GreaterEqual, false)) }),
            // Marks on a street lie right on it, so they come a little nearer.
            thin: made(device, &world, &Way { blend: over, ..way("thin", "stand", "thin", wgpu::DepthStencilState { bias: wgpu::DepthBiasState { constant: 24, slope_scale: 1.0, clamp: 0.0 }, ..depth(wgpu::CompareFunction::Greater, false) }) }),
            shadows: ["throw_close", "throw_wide"].map(|vertex| return [shadow(vertex, None), shadow(vertex, Some("throw_holed"))]),
            water: made(device, &world, &Way { buffers: &of_water, layout: &on_water, blend: over, ..way("water", "lie", "water", depth(wgpu::CompareFunction::Greater, false)) }),
            show: showing(device, &show_layout, shown_as),
            view_layout,
            light_layout,
            water_layout,
            show_layout,
        };
    }
}

fn made(device: &wgpu::Device, module: &wgpu::ShaderModule, way: &Way<'_>) -> wgpu::RenderPipeline
{
    let options = wgpu::PipelineCompilationOptions::default;
    let color = [Some(wgpu::ColorTargetState { format: PICTURE, blend: way.blend, write_mask: wgpu::ColorWrites::ALL })];
    let targets: &[Option<wgpu::ColorTargetState>] = if way.is_shadow { &[] } else { &color };
    return device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(way.name),
        layout: Some(way.layout),
        vertex: wgpu::VertexState { module, entry_point: Some(way.vertex), compilation_options: options(), buffers: way.buffers },
        // Both sides of a surface are drawn: a game does not always say which one is outside.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(way.depth.clone()),
        multisample: wgpu::MultisampleState { count: if way.is_shadow { 1 } else { SAMPLES }, mask: !0, alpha_to_coverage_enabled: way.is_covered_in_part },
        fragment: way.fragment.map(|entry| return wgpu::FragmentState { module, entry_point: Some(entry), compilation_options: options(), targets }),
        multiview: None,
        cache: None,
    });
}

fn showing(device: &wgpu::Device, group: &wgpu::BindGroupLayout, format: wgpu::TextureFormat) -> wgpu::RenderPipeline
{
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("show"), source: wgpu::ShaderSource::Wgsl(include_str!("show.wgsl").into()) });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("show"), bind_group_layouts: &[group], push_constant_ranges: &[] });
    let options = wgpu::PipelineCompilationOptions::default;
    return device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("show"),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("sheet"), compilation_options: options(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("show"), compilation_options: options(), targets: &[Some(format.into())] }),
        multiview: None,
        cache: None,
    });
}
