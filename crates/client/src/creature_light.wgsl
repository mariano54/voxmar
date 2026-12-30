// How creatures and people are lit, whatever draws them: by the sun with its shadows, the
// sky and the light of blocks, as the ground they stand on is (render/lighting.wgsl), but
// for the light levels, which come with the body (it stands in one place) rather than with
// each face. Then the air between, as the terrain's.

#define_import_path voxmar::creature_light

#import bevy_pbr::mesh_view_bindings::{view, lights}
#import voxmar::atmosphere::{Atmosphere, cloud_light, dusk_tint, fogged}
#import voxmar::shadows::soft_shadow

// What a body is lit by, and a blow showing on it.
struct BodyLight {
    // x: sky light, y: block light, both 0..1; z: how far it glows by itself; w: how strong
    // the light that rims it against the ground is.
    level: vec4<f32>,
    // rgb: laid over it, w: how much (the white of a blow, the red after).
    flash: vec4<f32>,
    // A tint of its own, so no two of a herd are quite alike.
    tint: vec4<f32>,
};

const BLOCK_LIGHT_COLOR = vec3(1.0, 0.72, 0.42);
const GROUND_ALBEDO: f32 = 0.3;

// `texel` on a face with `normal` at `world`, lit, flashed and seen through the air.
fn lit_body(a: Atmosphere, body: BodyLight, texel: vec3<f32>, world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let light = &lights.directional_lights[0];
    let to_sun = (*light).direction_to_light;
    let sun = (*light).color.rgb;
    let albedo = texel * body.tint.rgb;
    let sky = body.level.x;
    let open = smoothstep(0.35, 0.75, sky);
    let facing = dot(normal, to_sun);
    var sunlit = 0.0;
    if facing > 0.0 && open > 0.0 {
        sunlit = open * soft_shadow(a, world, normal, true);
        if sunlit > 0.0 {
            sunlit *= cloud_light(a, view.world_position, world, to_sun);
        }
    }
    // Lighter from above than from the sides or below, as a block's faces are.
    let ambient_shade = select(mix(0.72, 1.0, normal.y), mix(0.72, 0.5, -normal.y), normal.y < 0.0) - 0.05 * abs(normal.x);
    let ambient = lights.ambient_color.rgb * dusk_tint(a, normal * 0.5) * pow(sky, a.surface.x) * ambient_shade;
    var block = body.level.y;
    let held = a.held;
    if held.w > 0.0 {
        let to_light = held.xyz - world;
        block = max(block, max(held.w - length(to_light) / 15.0, 0.0) * smoothstep(-0.25, 0.25, dot(normal, normalize(to_light + vec3(0.0, 1e-4, 0.0)))));
    }
    let torch = BLOCK_LIGHT_COLOR * (block / (2.5 - 1.5 * block)) * 1.4 * mix(ambient_shade, 1.0, 0.5);
    let bounce = sun * max(to_sun.y, 0.0) * GROUND_ALBEDO * 0.5 * (1.0 - normal.y) * open * a.ground.w;
    // Fur against the light: an edge turned from the eye takes a little of the sky.
    let to_eye = normalize(view.world_position - world);
    let edge = pow(1.0 - max(dot(normal, to_eye), 0.0), 3.0);
    let rim = (lights.ambient_color.rgb * 0.5 + sun * sunlit * 0.25) * edge * body.level.w * pow(sky, a.surface.x);
    var color = albedo * (ambient + bounce + sun * facing * sunlit + torch + vec3(0.010, 0.010, 0.014) + rim);
    color = mix(color, texel, body.level.z);
    // Its form and its coat show through a blow's flash.
    let form = 0.22 + 1.1 * sqrt(dot(texel, vec3(0.3, 0.6, 0.1))) * ambient_shade;
    color = mix(color, body.flash.rgb * form, body.flash.w);
    return fogged(a, view.world_position, world, to_sun, color);
}
