// Held models (see models.rs): a draw each, its vertices fetched from one buffer between two
// of the model's poses, its skin a ramp and a shade a texel, coloured by a palette.

#import bevy_pbr::mesh_view_bindings::{view, lights}
#import voxmar::lighting::{lamp_light, shade_normal, apply_fog, sun_direction, sun_color, sun_shadow}
#import voxmar::view_model::view_clip

struct Vertex {
    at: vec3<f32>,
    // sixteenths of a texel, x in the low half
    texel: u32,
    normal: vec3<f32>,
    pad: u32,
};

struct Model {
    rows: array<vec4<f32>, 3>,
    first: vec2<u32>,
    blend: f32,
    flash: f32,
    colours: u32,
    // block light:4 | sky light:4 | in the view:1
    flags: u32,
    pad: vec2<u32>,
};

@group(2) @binding(0) var skins: texture_2d<f32>;
@group(2) @binding(1) var<storage, read> vertices: array<Vertex>;
@group(2) @binding(2) var<storage, read> models: array<Model>;
// Ramps of eight colours, sixteen a palette.
@group(2) @binding(3) var<storage, read> palettes: array<u32>;

const IN_VIEW: u32 = 1u << 8u;
// What the player holds is always seen a little, in the darkest cave: never a black shape.
const NEVER_BLACK: f32 = 0.04;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texel: vec2<f32>,
    @location(3) @interpolate(flat) instance: u32,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out: VertexOutput;
    let model = models[instance];
    let a = vertices[model.first.x + index];
    let b = vertices[model.first.y + index];
    let at = vec4(mix(a.at, b.at, model.blend), 1.0);
    let n = mix(a.normal, b.normal, model.blend);
    let placed = vec3(dot(model.rows[0], at), dot(model.rows[1], at), dot(model.rows[2], at));
    let turned = vec3(dot(model.rows[0].xyz, n), dot(model.rows[1].xyz, n), dot(model.rows[2].xyz, n));
    if (model.flags & IN_VIEW) != 0u {
        let axes = mat3x3<f32>(view.world_from_view[0].xyz, view.world_from_view[1].xyz, view.world_from_view[2].xyz);
        out.world_position = view.world_position + axes * placed;
        out.normal = axes * turned;
        out.clip_position = view_clip(placed);
    } else {
        out.world_position = placed;
        out.normal = turned;
        out.clip_position = view.clip_from_world * vec4(placed, 1.0);
    }
    out.texel = vec2(f32(a.texel & 0xFFFFu), f32(a.texel >> 16u)) / 16.0;
    out.instance = instance;
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

// The colour of a texel in a palette, linear, and its shine.
fn painted(texel: vec2<i32>, colours: u32) -> vec4<f32> {
    let entry = textureLoad(skins, texel, 0);
    let at = u32(entry.r * 255.0 + 0.5) / 16u * 8u + u32(entry.g * 255.0 + 0.5) / 32u;
    let c = unpack4x8unorm(palettes[colours * 128u + at]);
    return vec4(srgb_to_linear(c.rgb), c.a);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let model = models[in.instance];
    let to_eye = normalize(view.world_position - in.world_position);
    let normal = normalize(in.normal);
    if dot(normal, to_eye) <= 0.0 {
        discard;
    }
    // Texels stay square and whole, their edges eased over a pixel so they do not crawl.
    let wide = max(fwidth(in.texel), vec2(1e-4));
    let corner = in.texel - 0.5;
    let base = floor(corner);
    let part = clamp((corner - base - 0.5) / min(wide, vec2(1.0)) + 0.5, vec2(0.0), vec2(1.0));
    let t = vec2<i32>(base);
    let paint = mix(
        mix(painted(t, model.colours), painted(t + vec2(1, 0), model.colours), part.x),
        mix(painted(t + vec2(0, 1), model.colours), painted(t + vec2(1, 1), model.colours), part.x),
        part.y,
    );
    let block = f32(model.flags & 15u) / 15.0;
    let sky = f32((model.flags >> 4u) & 15u) / 15.0;
    // Lit from above and a little from the eye's upper left, so its facets read in any light.
    let axes = mat3x3<f32>(view.world_from_view[0].xyz, view.world_from_view[1].xyz, view.world_from_view[2].xyz);
    let key = normalize(vec3(0.0, 1.0, 0.0) + axes * vec3(-0.45, 0.25, 0.35));
    let ambient = 0.70 + 0.30 * dot(normal, key);
    let glows = paint.a > 0.9;
    let shine = select(paint.a * 2.0, 0.0, glows);
    var color = shade_normal(paint.rgb, in.world_position, normal, ambient, sky, block, 1.0, false, false);
    if shine > 0.01 {
        // Polished: the sky in it, brighter toward grazing, and the sun's glint.
        let mirrored = reflect(-to_eye, normal);
        let grazing = pow(1.0 - max(dot(normal, to_eye), 0.0), 3.0);
        let seen = lights.ambient_color.rgb * pow(sky, 1.5) * smoothstep(-0.35, 0.75, mirrored.y);
        color += seen * shine * (0.16 + 0.5 * grazing) * (0.35 + paint.rgb);
        let open = smoothstep(0.35, 0.75, sky);
        let glint = pow(max(dot(mirrored, sun_direction()), 0.0), 24.0);
        if open > 0.0 && glint > 0.01 {
            color += sun_color() * open * glint * shine * 0.55 * sun_shadow(in.world_position, normal, false) * (0.3 + paint.rgb);
        }
        // A flame or lamp near by catches on it too.
        color += lamp_light(block, in.world_position) * block * shine * 0.09 * smoothstep(-0.2, 0.9, dot(mirrored, key));
    }
    if glows {
        // Its colour kept, as a glowing block's is (voxel.wgsl, `GLOW_PEAK`): brighter still,
        // the display transform rolls a flame's orange to salmon.
        color = max(color, paint.rgb * 2.6);
        color *= min(1.0, 1.15 / max(color.r, max(color.g, color.b)));
    }
    if (model.flags & IN_VIEW) != 0u {
        color += paint.rgb * NEVER_BLACK * (0.6 + 0.4 * ambient);
    }
    color += vec3(1.0, 0.93, 0.72) * model.flash * (0.35 + paint.rgb) * 1.6;
    return vec4(apply_fog(color, in.world_position), 1.0);
}
