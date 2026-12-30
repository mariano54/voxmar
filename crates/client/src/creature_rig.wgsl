// Modelled creatures (creature_rig.rs): a low-poly body in a pixel skin, its faces shaded
// flat, each by its own normal, so its planes read.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::main_pass_post_lighting_processing,
}
#import voxmar::atmosphere::Atmosphere
#import voxmar::creature_light::{BodyLight, lit_body}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var skin: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var skin_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> body: BodyLight;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<storage, read> atmosphere: Atmosphere;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let texel = textureSampleLevel(skin, skin_sampler, in.uv, 0.0).rgb;
    // The face's own normal: the mesh is flat, each face with corners of its own. (Worked out
    // from how the position changes over the screen it is too coarse a number a thousand
    // blocks from the origin, and speckles.)
    let normal = normalize(in.world_normal);
    let color = vec4<f32>(lit_body(atmosphere, body, texel, in.world_position.xyz, normal), 1.0);
    pbr_input.material.base_color = color;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, color);
    return out;
}
