// People (people.rs): one body in a pixel skin all of them share. A texel of it is a colour
// of the palette and a shade of that; which colours those are is this person's own, a set
// for what is theirs and one for each thing worn that brings its own metal or cloth.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::main_pass_post_lighting_processing,
    mesh_view_bindings::view,
}
#import voxmar::atmosphere::Atmosphere
#import voxmar::creature_light::{BodyLight, lit_body}

const SLOTS: u32 = 32u;
const ROWS: u32 = 8u;

struct Colours {
    rows: array<vec4<f32>, 256>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var slots: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var slots_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> body: BodyLight;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<storage, read> atmosphere: Atmosphere;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<uniform> colours: Colours;

fn linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

// A texel's colour, linear, and how it shines. Its shadows turn a little cool and its lights
// a little warm, as the models' painter mixes them (tools/models/kit/skin.py `ramp`).
fn texel(at: vec2<i32>, row: u32) -> vec4<f32> {
    let t = textureLoad(slots, at, 0);
    let slot = u32(t.r * 255.0 + 0.5);
    let shade = t.g * 255.0 / 128.0;
    let base = colours.rows[min(row, ROWS - 1u) * SLOTS + min(slot, SLOTS - 1u)];
    let dark = clamp(1.0 - shade, 0.0, 1.0);
    let light = clamp(shade - 1.0, 0.0, 1.0);
    let mixed = (base.rgb * shade + light * 0.10) * (1.0 + dark * vec3(-0.10, -0.03, 0.14) + light * vec3(0.06, 0.0, -0.12));
    return vec4(linear(clamp(mixed, vec3(0.0), vec3(1.0))), base.a);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let size = vec2<f32>(textureDimensions(slots));
    let row = u32(in.uv_b.x + 0.5);
    let at = in.uv * size;
    // Far off, where a pixel covers more than a texel, four of those under it rather than
    // whichever one it lands on, so a crowd across a square does not crawl.
    let across = max(length(dpdx(at)), length(dpdy(at)));
    let far = clamp((across - 0.9) * 2.0, 0.0, 1.0);
    var skin = texel(vec2<i32>(floor(at)), row);
    if far > 0.0 {
        let dx = dpdx(at) * 0.25;
        let dy = dpdy(at) * 0.25;
        let four = (texel(vec2<i32>(floor(at + dx + dy)), row) + texel(vec2<i32>(floor(at + dx - dy)), row) + texel(vec2<i32>(floor(at - dx + dy)), row) + texel(vec2<i32>(floor(at - dx - dy)), row)) * 0.25;
        skin = mix(skin, four, far);
    }
    // The face's own normal: the mesh is flat, each face with corners of its own. (Worked out
    // from how the position changes over the screen it is too coarse a number a thousand
    // blocks from the origin, and speckles.)
    let normal = normalize(in.world_normal);
    var color = skin.rgb;
    if skin.a > 0.0 && skin.a <= 1.0 {
        // Metal: each face takes what it is turned to, the sky or the dark ground, so plates
        // flash one after another as they move.
        let seen = reflect(normalize(in.world_position.xyz - view.world_position), normal);
        let sky = smoothstep(-0.15, 0.75, seen.y);
        let band = smoothstep(0.55, 0.72, seen.y) * (1.0 - smoothstep(0.86, 0.97, seen.y));
        color = mix(color, color * (0.62 + 0.62 * sky) + band * 0.10, skin.a);
    }
    // What shines by itself does so whatever the light, and through a blow's flash less.
    let glows = clamp(skin.a - 1.0, 0.0, 1.0);
    var worn = body;
    worn.level.z = max(worn.level.z, glows);
    color *= 1.0 + glows * 1.2;
    let lit = vec4<f32>(lit_body(atmosphere, worn, color, in.world_position.xyz, normal), 1.0);
    pbr_input.material.base_color = lit;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, lit);
    return out;
}
