// How creatures and people are lit, whatever draws them: by the sun with its shadows, the
// sky and the light of blocks, as the ground they stand on is (render/lighting.wgsl), but
// for the light levels, which come with the body (it stands in one place) rather than with
// each face. Then the air between, as the terrain's.

#define_import_path voxmar::creature_light

#import bevy_pbr::mesh_view_bindings::{view, lights}
#import voxmar::atmosphere::{Atmosphere, cloud_light, dusk_tint, fogged, flame_hue, lamp_shade, dim_light, LEAST_LIGHT}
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
    // xyz: where the lamp that lights it stands, w: that lamp's level, 0 for none known.
    lamp: vec4<f32>,
    // rgb: the lamp's hue where it is no flame's, times how much of it is not; w: that share.
    lamp_colour: vec4<f32>,
};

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
    // By the lamps about, from where they stand, or the light held in the hand where that is
    // more.
    let block = body.level.y;
    var torch = (flame_hue(block) * (1.0 - body.lamp_colour.w) + body.lamp_colour.rgb) * lamp_shade(block, body.lamp.xyz - world, body.lamp.w, normal, false);
    let held = a.held;
    if held.w > 0.0 {
        let to_held = held.xyz - world;
        let left = held.w - length(to_held) / 15.0;
        if left > 0.0 {
            torch = max(torch, flame_hue(left) * lamp_shade(left, to_held, held.w, normal, false));
        }
    }
    let bounce = sun * max(to_sun.y, 0.0) * GROUND_ALBEDO * 0.5 * (1.0 - normal.y) * open * a.ground.w;
    // Fur against the light: an edge turned from the eye takes a little of the sky.
    let to_eye = normalize(view.world_position - world);
    let edge = pow(1.0 - max(dot(normal, to_eye), 0.0), 3.0);
    let rim = (lights.ambient_color.rgb * 0.5 + sun * sunlit * 0.25) * edge * body.level.w * pow(sky, a.surface.x);
    var color = albedo * (ambient + bounce + sun * facing * sunlit + torch + LEAST_LIGHT + dim_light(a.strike, view.world_position, world, normal, false, sky) + rim);
    color = mix(color, texel, body.level.z);
    // Its form and its coat show through a blow's flash.
    let form = 0.22 + 1.1 * sqrt(dot(texel, vec3(0.3, 0.6, 0.1))) * ambient_shade;
    color = mix(color, body.flash.rgb * form, body.flash.w);
    return fogged(a, view.world_position, world, to_sun, color);
}
