// The tiles of the map drawn in one pass: a quad for every tile, placed on the
// screen by the camera in the uniform, and the colours of the map as the window
// shows them. The colour work matches egui's own shader, so a tile on its own
// pipeline looks as it did when the window drew it as an image.

struct Draw {
    // xy: the part of the screen drawn into, in pixels.
    viewport: vec4<f32>,
    // xy: from pixels of the level to pixels of the viewport.
    pic_scale: vec4<f32>,
    // xy: where the level's corner lies in the viewport, in pixels.
    pic_offset: vec4<f32>,
    // rgb: what black becomes in the grading.
    tone: vec4<f32>,
    grade_color: f32,
    grade_contrast: f32,
    // The opacity of the painter that asked for the tiles.
    opacity: f32,
    // 0: the picture as it is; 1: the grading is applied.
    is_graded: f32,
};

@group(0) @binding(0) var<uniform> r_draw: Draw;
// The tile layers, in two textures of 32 layers each: the second is only used once the
// first is full.
@group(0) @binding(1) var r_tiles_first: texture_2d_array<f32>;
@group(0) @binding(2) var r_tiles_second: texture_2d_array<f32>;
@group(0) @binding(3) var r_sampler: sampler;

/// How many layers one texture holds, the same as LAYERS_PER_TEXTURE.
const LAYERS_IN_ONE: f32 = 32.0;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: f32,
    @location(2) alpha: f32,
};

@vertex
fn vs_main(
    @location(0) at: vec2<f32>,
    @location(1) rect: vec4<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) layer: f32,
    @location(4) alpha: f32,
) -> VertexOut {
    let place = mix(rect.xy, rect.zw, at);
    let local = place * r_draw.pic_scale.xy + r_draw.pic_offset.xy;
    var out: VertexOut;
    out.position = vec4<f32>(
        local.x / r_draw.viewport.x * 2.0 - 1.0,
        1.0 - local.y / r_draw.viewport.y * 2.0,
        0.0,
        1.0,
    );
    out.uv = mix(uv.xy, uv.zw, at);
    out.layer = layer;
    out.alpha = alpha * r_draw.opacity;
    return out;
}

// 0-1 linear from 0-1 sRGB gamma.
fn linear_from_gamma_rgb(srgb: vec3<f32>) -> vec3<f32> {
    let cutoff = srgb < vec3<f32>(0.04045);
    let lower = srgb / vec3<f32>(12.92);
    let higher = pow((srgb + vec3<f32>(0.055)) / vec3<f32>(1.055), vec3<f32>(2.4));
    return select(higher, lower, cutoff);
}

// 0-1 sRGB gamma from 0-1 linear.
fn gamma_from_linear_rgb(rgb: vec3<f32>) -> vec3<f32> {
    let cutoff = rgb < vec3<f32>(0.0031308);
    let lower = rgb * vec3<f32>(12.92);
    let higher = vec3<f32>(1.055) * pow(rgb, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(higher, lower, cutoff);
}

// The same interleaved gradient noise that egui dithers its own shapes with.
fn interleaved_gradient_noise(n: vec2<f32>) -> f32 {
    let f = 0.06711056 * n.x + 0.00583715 * n.y;
    return fract(52.9829189 * fract(f));
}

fn dither_interleaved(rgb: vec3<f32>, levels: f32, frag_coord: vec4<f32>) -> vec3<f32> {
    var noise = interleaved_gradient_noise(frag_coord.xy);
    noise = (noise - 0.5) * 0.95;
    return rgb + noise / (levels - 1.0);
}

// The tile's colour on the screen, in gamma-encoded space as egui works in it.
fn shade(sampled_linear: vec4<f32>, alpha: f32, position: vec4<f32>) -> vec4<f32> {
    let tex_gamma = vec4<f32>(gamma_from_linear_rgb(sampled_linear.rgb), sampled_linear.a);
    var rgb = tex_gamma.rgb;
    if r_draw.is_graded > 0.5 {
        // The same formula as MapLook::graded, on the channels 0 to 255.
        let channels = tex_gamma.rgb * 255.0;
        let grey = dot(channels, vec3<f32>(0.2126, 0.7152, 0.0722));
        let dull = vec3<f32>(grey) + (channels - vec3<f32>(grey)) * r_draw.grade_color;
        let graded = r_draw.tone.rgb * tex_gamma.a + dull * r_draw.grade_contrast;
        rgb = clamp(round(graded), vec3<f32>(0.0), vec3<f32>(255.0)) / 255.0;
    }
    var out_gamma = vec4<f32>(rgb, tex_gamma.a) * alpha;
    out_gamma = vec4<f32>(dither_interleaved(out_gamma.rgb, 256.0, position), out_gamma.a);
    return out_gamma;
}

fn sample_tile(in: VertexOut) -> vec4<f32> {
    let layer = in.layer + 0.5;
    // The tile textures have one level, so the level is given rather than worked out: that
    // lets the layer choose its texture.
    if layer >= LAYERS_IN_ONE {
        return textureSampleLevel(r_tiles_second, r_sampler, in.uv, i32(layer - LAYERS_IN_ONE), 0.0);
    }
    return textureSampleLevel(r_tiles_first, r_sampler, in.uv, i32(layer), 0.0);
}

@fragment
fn fs_gamma_framebuffer(in: VertexOut) -> @location(0) vec4<f32> {
    return shade(sample_tile(in), in.alpha, in.position);
}

@fragment
fn fs_linear_framebuffer(in: VertexOut) -> @location(0) vec4<f32> {
    let gamma_out = shade(sample_tile(in), in.alpha, in.position);
    return vec4<f32>(linear_from_gamma_rgb(gamma_out.rgb), gamma_out.a);
}
