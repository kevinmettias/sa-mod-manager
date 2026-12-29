// Puts the finished picture where it is shown.

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;

struct Sheet {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn sheet(@builtin(vertex_index) number: u32) -> Sheet {
    let at = vec2<f32>(f32((number << 1u) & 2u), f32(number & 2u));
    return Sheet(vec4<f32>(at * 2.0 - 1.0, 0.0, 1.0), vec2<f32>(at.x, 1.0 - at.y));
}

@fragment
fn show(sheet: Sheet) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(picture, picture_sampler, sheet.at, 0.0).rgb, 1.0);
}
