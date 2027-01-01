// The world in sunlight. The light is that of the satellite view, so that both look alike.

struct View {
    matrix: mat4x4<f32>,
    // Two parts of the world as the sun sees them, a small one and a large one.
    sun: array<mat4x4<f32>, 2>,
    eye: vec4<f32>,
    // How far the picture opens to the side and upwards stands in the last number.
    right: vec4<f32>,
    up: vec4<f32>,
    // The way to the middle of the picture, one step deep. The last number is the closest
    // distance that is drawn.
    forward: vec4<f32>,
    toward_sun: vec4<f32>,
    // The colour of the air at the horizon, and how far one sees in it.
    air: vec4<f32>,
    // How large a point of each shadow is, in metres.
    shadow_points: vec4<f32>,
    // Where the upper left corner of the paint on the ground lies, and how far it reaches.
    paint: vec4<f32>,
    // A place that has to be seen, and how far around it what hides it is cut open; nought for
    // none.
    opened: vec4<f32>,
    // The colour of the sun's direct light and of the light of the whole sky.
    sunlight: vec4<f32>,
    skylight: vec4<f32>,
};

// The rows of a matrix without its last one.
struct Thing {
    first: vec4<f32>,
    second: vec4<f32>,
    third: vec4<f32>,
};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> things: array<Thing>;
@group(1) @binding(0) var skins: texture_2d_array<f32>;
@group(1) @binding(1) var skin_sampler: sampler;
@group(2) @binding(0) var shadows: texture_depth_2d_array;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;
@group(2) @binding(2) var paint: texture_2d<f32>;
@group(2) @binding(3) var paint_sampler: sampler;
@group(2) @binding(4) var depths: texture_depth_multisampled_2d;

const BEHIND: u32 = 0x80000000u;
const DISTRICT: u32 = 0x40000000u;
const DEEP = vec3<f32>(0.067, 0.180, 0.259);
const ZENITH = vec3<f32>(0.25, 0.45, 0.72);
// Under a house that is cut open.
const FLOOR = vec3<f32>(0.105, 0.115, 0.135);

struct Corner {
    @location(0) place: vec3<f32>,
    @location(1) on_texture: vec2<f32>,
    // With the light that is painted on it.
    @location(2) color: vec4<f32>,
    @location(4) upright: vec4<f32>,
    @location(5) layer: u32,
    @location(6) thing: u32,
};

struct Point {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec3<f32>,
    @location(1) on_texture: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) upright: vec3<f32>,
    @location(4) @interpolate(flat) layer: u32,
};

fn in_world(thing: Thing, place: vec4<f32>) -> vec3<f32> {
    return vec3<f32>(dot(thing.first, place), dot(thing.second, place), dot(thing.third, place));
}

@vertex
fn stand(corner: Corner) -> Point {
    let thing = things[corner.thing & ~(BEHIND | DISTRICT)];
    let place = in_world(thing, vec4<f32>(corner.place, 1.0));
    var point: Point;
    point.position = view.matrix * vec4<f32>(place, 1.0);
    if (corner.thing & BEHIND) != 0u {
        // A simple version gives way to all that stands within a few metres of it.
        let away = max(point.position.w, view.forward.w);
        // A coarse district covers many detailed meshes. Give the terrain
        // more room to rise behind it, without moving dry land under the sea.
        let land = max(place.z - 1.0, 0.0);
        let gap = select(3.0, clamp(land, 3.0, 35.0), (corner.thing & DISTRICT) != 0u);
        point.position.z = point.position.z * away / (away + gap);
    }
    point.place = place;
    point.on_texture = corner.on_texture;
    point.color = corner.color;
    // What is made larger one way leans less that way.
    let scale = thing.first.xyz * thing.first.xyz + thing.second.xyz * thing.second.xyz + thing.third.xyz * thing.third.xyz;
    let upright = in_world(thing, vec4<f32>(corner.upright.xyz / scale, 0.0));
    point.upright = upright * length(corner.upright.xyz) / max(length(upright), 1e-6);
    point.layer = corner.layer;
    return point;
}

fn sun_in(which: i32, place: vec3<f32>, upright: vec3<f32>) -> vec2<f32> {
    let size = view.shadow_points[which];
    let at = view.sun[which] * vec4<f32>(place + upright * size * 1.8 + view.toward_sun.xyz * size, 1.0);
    let edge = max(abs(at.x), abs(at.y));
    if edge >= 1.0 || at.z <= 0.0 || at.z >= 1.0 {
        return vec2<f32>(1.0, 0.0);
    }
    let middle = vec2<f32>(at.x * 0.5 + 0.5, 0.5 - at.y * 0.5);
    let point = 1.0 / vec2<f32>(textureDimensions(shadows));
    var lit = 0.0;
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            lit += textureSampleCompareLevel(shadows, shadow_sampler, middle + vec2<f32>(f32(column), f32(row)) * point, which, at.z);
        }
    }
    return vec2<f32>(lit / 9.0, 1.0 - smoothstep(0.86, 1.0, edge));
}

// How much of the sun reaches a place.
fn sun_at(place: vec3<f32>, upright: vec3<f32>) -> f32 {
    let close = sun_in(0, place, upright);
    if close.y >= 1.0 {
        return close.x;
    }
    let wide = sun_in(1, place, upright);
    return mix(mix(1.0, wide.x, wide.y), close.x, close.y);
}

fn air_color(way: vec3<f32>) -> vec3<f32> {
    let height = clamp(way.z, 0.0, 1.0);
    let glow = pow(max(dot(way, view.toward_sun.xyz), 0.0), 24.0);
    return mix(view.air.rgb, ZENITH, pow(height, 0.55)) + vec3<f32>(0.30, 0.24, 0.14) * glow;
}

fn through_air(color: vec3<f32>, place: vec3<f32>) -> vec3<f32> {
    let way = place - view.eye.xyz;
    let far = length(way) / view.air.w;
    return mix(color, view.air.rgb, 1.0 - exp(-far * far));
}

fn shown(color: vec3<f32>) -> vec3<f32> {
    return pow(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.84)) * 1.05;
}

// The way a surface looks at a point: smoothly bent, or flat where its corners do not say.
fn upright_at(point: Point) -> vec3<f32> {
    let flat = cross(dpdx(point.place), dpdy(point.place));
    if dot(point.upright, point.upright) < 0.2 {
        return normalize(flat + vec3<f32>(0.0, 0.0, 1e-12));
    }
    return point.upright;
}

// A surface with the paint of the ground on it: all of it on a street or a roof, and only a
// breath of it on a wall. What is light or dark below stays so.
fn painted(color: vec3<f32>, place: vec3<f32>, upright: vec3<f32>) -> vec3<f32> {
    let at = vec2<f32>(place.x - view.paint.x, view.paint.y - place.y) / view.paint.zw;
    if any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0)) {
        return color;
    }
    let laid = textureSampleLevel(paint, paint_sampler, at, 0.0) * mix(0.3, 1.0, abs(upright.z));
    let bright = dot(color, vec3<f32>(0.3, 0.6, 0.1));
    return color * (1.0 - laid.a) + laid.rgb * (0.35 + 1.0 * bright);
}

fn lit(color: vec3<f32>, place: vec3<f32>, slope: vec3<f32>) -> vec3<f32> {
    // Both sides of a surface can be seen, and the one that is seen is lit.
    let to_eye = view.eye.xyz - place;
    var upright = normalize(slope);
    if dot(upright, to_eye) < 0.0 {
        upright = -upright;
    }
    let sun = max(dot(upright, view.toward_sun.xyz), 0.0);
    var reaches = 0.0;
    if sun > 0.0 {
        reaches = sun_at(place, upright);
    }
    let sky = mix(0.66, 1.0, upright.z * 0.5 + 0.5);
    return painted(shown(color * (view.skylight.rgb * sky + view.sunlight.rgb * sun * reaches)), place, upright);
}

@fragment
fn solid(point: Point) -> @location(0) vec4<f32> {
    let skin = textureSample(skins, skin_sampler, point.on_texture, point.layer);
    return vec4<f32>(through_air(lit(skin.rgb * point.color.rgb, point.place, upright_at(point)), point.place), 1.0);
}

// Whether something stands between the eye and the place that has to be seen. What is cut open
// widens toward that place, and its edge is ragged, so that a house still looks like one.
fn is_in_the_way(place: vec3<f32>, on_screen: vec2<f32>) -> bool {
    let look = view.opened.xyz - view.eye.xyz;
    let share = dot(place - view.eye.xyz, look) / dot(look, look);
    // The street and what stands beside the place stay.
    if view.opened.w <= 0.0 || share <= 0.0 || share >= 0.94 || place.z < view.opened.z + 2.5 {
        return false;
    }
    let aside = length(place - view.eye.xyz - look * share) / (view.opened.w * share);
    let grain = fract(52.9829189 * fract(dot(floor(on_screen), vec2<f32>(0.06711056, 0.00583715))));
    return grain > smoothstep(0.8, 1.0, aside);
}

struct Opened {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Many a house of a game has no ground under it, and where it is cut open the sky or the sea
// would be seen. So what is cut out lies down as a dark floor, a little below the street:
// where there is a street or a yard, that hides it.
@fragment
fn opened(point: Point) -> Opened {
    let skin = textureSample(skins, skin_sampler, point.on_texture, point.layer);
    if !is_in_the_way(point.place, point.position.xy) {
        let color = through_air(lit(skin.rgb * point.color.rgb, point.place, upright_at(point)), point.place);
        return Opened(vec4<f32>(color, 1.0), point.position.z);
    }
    let way = point.place - view.eye.xyz;
    if way.z > -0.001 {
        discard;
    }
    let street = view.opened.z - 1.4;
    let near = view.eye.xyz + way * ((street - view.eye.z) / way.z);
    // The street may go downhill from there.
    let lower = street - min(length(near.xy - view.opened.xy) * 0.15, 6.0);
    let place = view.eye.xyz + way * ((lower - view.eye.z) / way.z);
    let seen = view.matrix * vec4<f32>(place, 1.0);
    return Opened(vec4<f32>(FLOOR, 1.0), seen.z / seen.w);
}

@fragment
fn holed(point: Point) -> @location(0) vec4<f32> {
    let skin = textureSample(skins, skin_sampler, point.on_texture, point.layer);
    // The edge of a leaf is one point wide at every distance.
    let cover = clamp((skin.a - 0.5) / max(fwidth(skin.a), 0.0001) + 0.5, 0.0, 1.0);
    if cover < 0.05 || is_in_the_way(point.place, point.position.xy) {
        discard;
    }
    // Leaves are painted on a few flat sheets that look anywhere. Light comes through a tree
    // from above, so they get it as if they lay.
    let upright = normalize(point.upright * 0.35 + vec3<f32>(0.0, 0.0, 1.0));
    return vec4<f32>(through_air(lit(skin.rgb * point.color.rgb, point.place, upright), point.place), cover);
}

@fragment
fn layer(point: Point) -> @location(0) vec4<f32> {
    // The opaque base owns the depth. The diffuse texture can store
    // non-opacity data in alpha, so coverage comes from the vertices.
    let skin = textureSample(skins, skin_sampler, point.on_texture, point.layer);
    if is_in_the_way(point.place, point.position.xy) {
        discard;
    }
    let color = lit(skin.rgb * point.color.rgb, point.place, upright_at(point));
    return vec4<f32>(through_air(color, point.place), point.color.a);
}

@fragment
fn thin(point: Point) -> @location(0) vec4<f32> {
    let skin = textureSample(skins, skin_sampler, point.on_texture, point.layer);
    let upright = upright_at(point);
    let cover = skin.a * point.color.a;
    if cover < 0.02 || is_in_the_way(point.place, point.position.xy) {
        discard;
    }
    return vec4<f32>(through_air(lit(skin.rgb * point.color.rgb, point.place, upright), point.place), cover);
}

struct Thrown {
    @builtin(position) position: vec4<f32>,
    @location(0) on_texture: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
};

fn thrown(corner: Corner, which: i32) -> Thrown {
    let place = in_world(things[corner.thing & ~(BEHIND | DISTRICT)], vec4<f32>(corner.place, 1.0));
    return Thrown(view.sun[which] * vec4<f32>(place, 1.0), corner.on_texture, corner.layer);
}

@vertex
fn throw_close(corner: Corner) -> Thrown {
    return thrown(corner, 0);
}

@vertex
fn throw_wide(corner: Corner) -> Thrown {
    return thrown(corner, 1);
}

@fragment
fn throw_holed(point: Thrown) {
    if textureSample(skins, skin_sampler, point.on_texture, point.layer).a < 0.5 {
        discard;
    }
}

struct Surface {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec3<f32>,
};

@vertex
fn lie(@location(0) place: vec3<f32>) -> Surface {
    return Surface(view.matrix * vec4<f32>(place, 1.0), place);
}

fn chance(at: vec2<f32>) -> f32 {
    let mixed = fract(vec3<f32>(at.xyx) * 0.1031);
    let turned = mixed + dot(mixed, mixed.yzx + 33.33);
    return fract((turned.x + turned.y) * turned.z);
}

// Hills and hollows without any pattern, between 0 and 1.
fn swell(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let within = fract(at);
    let part = within * within * (3.0 - 2.0 * within);
    let lower = mix(chance(cell), chance(cell + vec2<f32>(1.0, 0.0)), part.x);
    let upper = mix(chance(cell + vec2<f32>(0.0, 1.0)), chance(cell + vec2<f32>(1.0, 1.0)), part.x);
    return mix(lower, upper, part.y);
}

fn surface_height(at: vec2<f32>) -> f32 {
    let across = vec2<f32>(at.x * 0.8 - at.y * 0.6, at.x * 0.6 + at.y * 0.8);
    return swell(at * 0.09) * 2.2 + swell(across * 0.23) * 0.9 + swell(at * 0.61) * 0.30 + swell(across * 1.7) * 0.10;
}

// How the water slopes at a place.
fn waves(at: vec2<f32>) -> vec2<f32> {
    let step = 0.35;
    let here = surface_height(at);
    return vec2<f32>(surface_height(at + vec2<f32>(step, 0.0)) - here, surface_height(at + vec2<f32>(0.0, step)) - here) / step * 0.16;
}

@fragment
fn water(surface: Surface) -> @location(0) vec4<f32> {
    let way = surface.place - view.eye.xyz;
    let far = length(way);
    let toward = way / far;
    // Far away the waves are too small to be seen.
    let slope = waves(surface.place.xy) * exp(-far / 700.0);
    let upright = normalize(vec3<f32>(-slope, 1.0));
    let sun = sun_at(surface.place, vec3<f32>(0.0, 0.0, 1.0));
    let back = reflect(toward, upright);
    let shine = 0.03 + 0.97 * pow(1.0 - max(dot(-toward, upright), 0.0), 5.0);
    let glint = pow(max(dot(back, view.toward_sun.xyz), 0.0), 220.0) * sun;
    // How deep it is there, along the look and from that straight down.
    let depth = textureLoad(depths, vec2<i32>(surface.position.xy), 0);
    let ground = view.forward.w / max(depth, 0.000001);
    let own = view.forward.w / surface.position.z;
    let deep = (ground - own) / own * abs(way.z);
    let clear = exp(-max(deep, 0.0) / 2.7);
    let body = shown(DEEP * (0.72 + 0.28 * sun) * (1.0 + 0.9 * exp(-deep / 4.0)));
    let color = mix(body, air_color(vec3<f32>(back.xy, abs(back.z))), min(shine, 0.75)) + vec3<f32>(1.0, 0.92, 0.75) * glint * 0.45;
    // A film of water over the ground is not seen.
    let cover = max(1.0 - clear * 0.92, min(shine, 0.75)) * smoothstep(0.0, 0.45, deep);
    return vec4<f32>(through_air(color, surface.place), cover);
}

struct Sheet {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
};

// One triangle that covers everything.
@vertex
fn sheet(@builtin(vertex_index) number: u32) -> Sheet {
    let at = vec2<f32>(f32((number << 1u) & 2u), f32(number & 2u));
    return Sheet(vec4<f32>(at * 2.0 - 1.0, 0.0, 1.0), vec2<f32>(at.x, 1.0 - at.y));
}

@fragment
fn sky(sheet: Sheet) -> @location(0) vec4<f32> {
    let aside = (sheet.at.x * 2.0 - 1.0) * view.right.w;
    let above = (1.0 - sheet.at.y * 2.0) * view.up.w;
    let way = normalize(view.forward.xyz + view.right.xyz * aside + view.up.xyz * above);
    return vec4<f32>(air_color(way), 1.0);
}
