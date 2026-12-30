// The air in front of each pixel, drawn over the lit image before bloom: the low cloud, a
// layer in the world that passes over, around or below the eye; ground fog nearby, uneven
// and drifting, thinning upwards (beyond, atmosphere.wgsl's smooth fog takes over); and
// sunlight scattered by haze, fog and ground fog where the sun reaches them, marched through
// the cascaded shadow maps, so shafts fall through gaps in canopies and past ridges.
//
// Three passes: `march` at half resolution (a quarter of the pixels; all of this is soft)
// writes the light the air adds and how much of what lies behind shows through;
// `accumulate` blends that into the frames before it, found where the same air was then,
// so the march's grain averages away over a few frames; and `composite` blends it over the
// image, from the nearby rays that ended about as far away as the pixel's own surface, so
// nothing bleeds across the edge of a trunk or a ridge. Steps start at noise that changes
// every frame, so the march has fine grain rather than bands, and the grain averages out.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals, lights, directional_shadow_textures, directional_shadow_textures_comparison_sampler}
#import bevy_pbr::utils::interleaved_gradient_noise
#import voxmar::atmosphere::{Atmosphere, air_along, cloud_density, cloud_density_h, cloud_lift_range, cloud_light, rainbow, sun_glow, weather_fog_density}
#import voxmar::clouds::{pcg, unit, value_noise, value_noise3}

#ifdef MULTISAMPLED
@group(2) @binding(0) var depth_texture: texture_depth_multisampled_2d;
#else
@group(2) @binding(0) var depth_texture: texture_depth_2d;
#endif
// `march`: the atmosphere. `accumulate` and `composite`: the half-resolution light and
// transmittance (this frame's march, and accumulated), and per ray in r the view depth it
// ended at and in g how far away its light comes from (`march`'s second target).
#ifdef MARCH
@group(2) @binding(1) var<uniform> atmosphere: Atmosphere;
#else
@group(2) @binding(1) var march_texture: texture_2d<f32>;
@group(2) @binding(2) var ray_depths: texture_2d<f32>;
#endif
#ifdef ACCUMULATE
// What `accumulate` wrote last frame, and the depths its rays ended at.
@group(2) @binding(3) var history: texture_2d<f32>;
@group(2) @binding(4) var history_depths: texture_2d<f32>;
@group(2) @binding(5) var history_sampler: sampler;
struct Previous {
    // Last frame's clip_from_world, where the history was drawn from.
    clip_from_world: mat4x4<f32>,
    // x: how much of this frame's march goes in (1 discards the history).
    blend: vec4<f32>,
};
@group(2) @binding(6) var<uniform> previous: Previous;
#endif

// Rays to the sky stop here (far beyond anything drawn).
const SKY: f32 = 65504.0;
const LUMINANCE = vec3(0.2126, 0.7152, 0.0722);

// How far in front of the eye what full-resolution `pixel` shows lies (the view depth of
// Bevy's infinite reverse-z projection), as cheap as a load and a divide.
fn depth_at(pixel: vec2<i32>) -> f32 {
    let depth = textureLoad(depth_texture, pixel, 0);
    return select(view.clip_from_view[3][2] / depth, SKY, depth <= 0.0);
}

#ifdef MARCH
struct Surface {
    direction: vec3<f32>,
    distance: f32,
    view_depth: f32,
};

// The direction from the eye to what full-resolution `pixel` shows, its distance, and its
// linear view depth — all from a single depth load.
fn surface(pixel: vec2<i32>) -> Surface {
    let depth = textureLoad(depth_texture, pixel, 0);
    let uv = (vec2<f32>(pixel) + 0.5) / view.viewport.zw;
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let far = view.world_from_clip * vec4(ndc, max(depth, 1e-7), 1.0);
    let offset = far.xyz / far.w - view.world_position;
    let len = length(offset);
    let is_sky = depth <= 0.0;
    return Surface(
        offset / max(len, 1e-6),
        select(len, SKY, is_sky),
        select(view.clip_from_view[3][2] / depth, SKY, is_sky),
    );
}

// Light below which sunlight scattered by clear air is not worth marching: a faint veil.
const FAINT: f32 = 0.015;
// Ground fog: how far its top swells and sinks, over what distances, the size of its billows
// (two octaves), how much slower than the clouds it drifts, and steps through it.
const MIST_SWELL: f32 = 6.0;
const MIST_SWELL_SCALE: f32 = 70.0;
const MIST_BILLOWS = vec2(18.0, 6.0);
const MIST_DRIFT: f32 = 0.3;
const MIST_STEPS: u32 = 14u;
// Cloud: light taken out per block at full density (about 20 blocks of visibility inside
// it, so its edges are crisp), the longest stretch of it marched (seen edge-on near the horizon; beyond, it is
// solid or fades into haze anyway), and where its billows fade out with distance.
const CLOUD_EXTINCTION: f32 = 0.2;
const CLOUD_SPAN: f32 = 1500.0;
const CLOUD_BILLOWS = vec2(1400.0, 3200.0);
// The longest step through cloud worth taking, in blocks, until the steps run out.
const CLOUD_STEP: f32 = 12.0;
// Lightning inside the low cloud: how far its glow reaches (e-folding, blocks) and its
// colour and brightness at the flash.
const FLASH_REACH: f32 = 180.0;
const FLASH_LIGHT = vec3(1.2, 1.3, 1.6);
// Where cloud towards the sun is looked up (blocks along the way), and how much of the
// light it takes out relative to the view (light passing through cloud is mostly
// scattered onwards, not lost).
const SUN_LOOKS = vec2(12.0, 48.0);
const SUN_SHADE: f32 = 0.42;
// How much more sky light cloud takes than shaded ground does, and sunlight off the land.
const CLOUD_AMBIENT: f32 = 1.35;
const CLOUD_BOUNCE: f32 = 0.16;
// How much of the sun comes down through thin cloud to its underside.
const SUN_THROUGH: f32 = 0.42;

// What a stretch of air adds to the view, and how much of what lies behind it shows.
struct Air {
    light: vec3<f32>,
    through: f32,
    // How far away, along the ray, its light mostly comes from.
    source: f32,
};

// Whether the sun reaches `world`, from the cascade covering `depth` (distance along the
// view): one bilinear comparison, which the many steps blur together.
fn sunlit(world: vec3<f32>, depth: f32) -> f32 {
    let light = &lights.directional_lights[0];
    let count = (*light).num_cascades;
    var index = 0u;
    while index < count && depth >= (*light).cascades[index].far_bound {
        index++;
    }
    if index >= count {
        return 1.0;
    }
    let clip = (*light).cascades[index].clip_from_world * vec4(world, 1.0);
    if any(abs(clip.xy) > vec2(1.0)) || clip.z < 0.0 || clip.z > 1.0 {
        return 1.0;
    }
    let uv = clip.xy * vec2(0.5, -0.5) + 0.5;
    let layer = i32((*light).depth_texture_base_index + index);
    return textureSampleCompareLevel(directional_shadow_textures, directional_shadow_textures_comparison_sampler, uv, layer, clip.z);
}

// How dense ground fog is at `p`, relative to `mist.x`: its top swells and sinks across the
// land and its body billows, all drifting slowly with the wind, so from inside it thickens
// and thins as it passes and from above it lies as an uneven sea.
fn mist_at(a: Atmosphere, p: vec3<f32>, drift: vec2<f32>) -> f32 {
    if p.y < a.fog_shape.z {
        return 0.0;
    }
    let q = p + vec3(drift.x, 0.0, drift.y);
    let top = a.mist.y + (value_noise(q.xz / MIST_SWELL_SCALE) - 0.5) * 2.0 * MIST_SWELL;
    let profile = exp(-max(p.y - top, 0.0) / a.mist.z);
    if profile < 0.01 {
        return 0.0;
    }
    let billows = value_noise3(q / MIST_BILLOWS.x) * 0.7 + value_noise3(q / MIST_BILLOWS.y + 17.0) * 0.3;
    return profile * smoothstep(0.2, 0.75, billows) * 1.8;
}

// The air between the eye and `distance` along `direction`, near enough to march: ground
// fog, which dims and lights the view, and sunlight scattered by haze, fog and ground fog
// where the shadow maps say the sun reaches.
fn near_air(a: Atmosphere, eye: vec3<f32>, direction: vec3<f32>, distance: f32, jitter: f32) -> Air {
    var out = Air(vec3(0.0), 1.0, 0.0);
    let light = &lights.directional_lights[0];
    let shadows = lights.n_directional_lights > 0u && ((*light).flags & 1u) != 0u;
    let shafts = a.rays.x > 0.0 && shadows;
    let reach = min(distance, max(select(0.0, a.glow.w, shafts), a.mist.w));
    if reach <= 0.0 {
        return out;
    }
    let to_sun = (*light).direction_to_light;
    let sun = (*light).color.rgb;
    let phase = sun_glow(dot(direction, to_sun)) + a.rays.z;
    var strength = 0.0;
    if shafts {
        // Skip sunlight that would add only a faint veil even if all of the air were lit at
        // its densest (in clear air by day, the view away from the sun); it fades in above
        // that, so no edge shows where it starts being marched.
        let densest = a.haze.w * a.rays.w + a.mist.x + a.fog.w;
        let most = phase * densest * min(reach, a.glow.w) * a.rays.x * max(sun.r, max(sun.g, sun.b));
        strength = a.rays.x * smoothstep(FAINT, 2.0 * FAINT, most);
    }
    if strength <= 0.0 && a.mist.w <= 0.0 {
        return out;
    }
    let steps = select(u32(max(a.rays.y, 1.0)), max(u32(a.rays.y), MIST_STEPS), a.mist.w > 0.0);
    let inv_steps = 1.0 / f32(steps);
    let inv_reach = 1.0 / max(reach, 1e-3);
    let inv_haze_scale = 1.0 / a.haze_shape.y;
    let neg_forward_z = -(view.view_from_world * vec4(direction, 0.0)).z;
    // Cloud shade changes slowly along the ray: take it at both ends (only when shafts run).
    let cloud_near = select(1.0, cloud_light(a, eye, eye, to_sun), strength > 0.0);
    let cloud_far = select(1.0, cloud_light(a, eye, eye + direction * reach, to_sun), strength > 0.0);
    // How far the wind has carried the clouds (their noise coordinates are over the eye).
    let drift = (a.clouds.xy * 256.0 - eye.xz) * MIST_DRIFT;
    var sun_scattered = 0.0;
    var sky_scattered = 0.0;
    var through = 1.0;
    var previous = 0.0;
    for (var i = 1u; i <= steps; i++) {
        // Steps grow with the square of their index: fine near the eye, coarse far off.
        let t = f32(i) * inv_steps;
        let end = reach * t * t;
        let at = mix(previous, end, jitter);
        let span = end - previous;
        previous = end;
        let p = eye + direction * at;
        var mist = 0.0;
        if a.mist.w > 0.0 && at < a.mist.w {
            mist = a.mist.x * mist_at(a, p, drift);
        }
        var lit = 1.0;
        var scatter = mist;
        if strength > 0.0 && at < a.glow.w {
            let haze = a.haze.w * exp(-max(p.y - a.haze_shape.x, 0.0) * inv_haze_scale);
            scatter += (haze * a.rays.w + weather_fog_density(a, p.y)) * strength;
            lit = sunlit(p, neg_forward_z * at) * mix(cloud_near, cloud_far, at * inv_reach);
        } else if mist > 0.0 && shadows {
            // Ground fog glows towards the sun only where the sun reaches it, with or
            // without light shafts.
            lit = sunlit(p, neg_forward_z * at);
        }
        sun_scattered += scatter * through * lit * span;
        sky_scattered += mist * through * span;
        through *= exp(-mist * span);
    }
    out.light = sun * phase * sun_scattered + a.fog.rgb * sky_scattered;
    out.through = through;
    return out;
}

// The low cloud along `direction` from `eye`, up to `distance`: lit by the sun from above
// (bright tops, grey bases, silver edges towards the sun) and by the sky, darker in storms,
// and seen through the haze between it and the eye.
fn cloud_layer(a: Atmosphere, eye: vec3<f32>, direction: vec3<f32>, distance: f32, jitter: f32) -> Air {
    var out = Air(vec3(0.0), 1.0, 0.0);
    let least = u32(a.cloud_look.z);
    if least == 0u {
        return out;
    }
    // The layer's slab, as far as its clouds are raised or sunk (`cloud_lift`).
    let base = a.cloud_shape.x - cloud_lift_range(a);
    let top = a.cloud_shape.y + cloud_lift_range(a);
    // The stretch of the ray inside the layer.
    var start = 0.0;
    var end = min(distance, a.cloud_look.w);
    if abs(direction.y) > 1e-4 {
        let to_base = (base - eye.y) / direction.y;
        let to_top = (top - eye.y) / direction.y;
        start = max(start, min(to_base, to_top));
        end = min(end, max(to_base, to_top));
    } else if eye.y < base || eye.y > top {
        return out;
    }
    if end <= start {
        return out;
    }
    let light = &lights.directional_lights[0];
    let to_sun = (*light).direction_to_light;
    let sun = (*light).color.rgb;
    // Clouds take sunlight whiter than the land does.
    let sunlight = mix(sun, vec3(dot(sun, LUMINANCE)), 0.5) * 1.2;
    let sky = lights.ambient_color.rgb;
    // Cloud scatters light forwards: edges towards the sun glow silver.
    let cos_sun = max(dot(direction, to_sun), 0.0);
    let cos2 = cos_sun * cos_sun;
    let phase = 0.9 + 1.6 * (cos2 * cos2 * cos2);
    let storm = a.cloud_shape.w;
    let flash = vec3(0.75, 0.8, 1.0) * a.cloud_look.y;
    let span = min(end - start, CLOUD_SPAN);
    // Long crossings (the layer seen at a slant) take more steps, so no step is much longer
    // than the billows.
    let steps = clamp(u32(span / CLOUD_STEP), least, 2u * least);
    let inv_steps = 1.0 / f32(steps);
    // From inside the layer, steps grow with the square of their index, fine near the eye
    // where the cloud passes by; from outside, they are even.
    let quadratic = start <= 0.0;
    let sun_lit_base = sunlight * phase;
    // Cloud is lit by the whole sky and by the bright land under it, not by the thin light
    // that reaches the ground's shade: its undersides are a soft blue grey, never black.
    let sky_base = (sky * CLOUD_AMBIENT + sun * CLOUD_BOUNCE * max(to_sun.y, 0.0)) * (1.0 - 0.72 * storm);
    // The sun just gone still reaches the cloud from under the horizon, on its side most.
    let toward = 0.5 + 0.5 * dot(direction.xz / max(length(direction.xz), 1e-3), a.dusk.xy);
    let from_under = a.afterglow.rgb * (0.12 + 0.55 * toward * toward);
    var color = vec3(0.0);
    var through = 1.0;
    var weighted = 0.0;
    var previous = start;
    for (var i = 1u; i <= steps; i++) {
        let t = f32(i) * inv_steps;
        let next = start + span * select(t, t * t, quadratic);
        let at = mix(previous, next, jitter);
        let step = next - previous;
        previous = next;
        let p = eye + direction * at;
        // Far off it thins into the sky rather than ending at a line.
        let far = 1.0 - smoothstep(0.5 * a.cloud_look.w, a.cloud_look.w, at);
        let billows = 1.0 - smoothstep(CLOUD_BILLOWS.x, CLOUD_BILLOWS.y, at);
        let dh = cloud_density_h(a, p, eye, billows);
        let density = dh.x * far;
        if density > 0.0 {
            let alpha = 1.0 - exp(-density * CLOUD_EXTINCTION * step);
            let h = saturate(dh.y);
            // How much cloud lies towards the sun, from two looks along the way: sunlit
            // faces and tops are bright, the far side and the cores shaded, and near the eye
            // each billow shades the next.
            let shade = cloud_density(a, p + to_sun * SUN_LOOKS.x, eye, billows) * SUN_LOOKS.x
                + cloud_density(a, p + to_sun * SUN_LOOKS.y, eye, 0.0) * (SUN_LOOKS.y - SUN_LOOKS.x);
            // Light scattered many times inside reaches deep into it, more softly.
            let depth = shade * CLOUD_EXTINCTION * SUN_SHADE;
            let sunlit = (0.62 * exp(-depth) + 0.38 * exp(-0.2 * depth)) * (1.0 - 0.6 * storm * (1.0 - h));
            let lit = sun_lit_base * sunlit;
            // Sky light, less of it low down, where the cloud above hides the sky.
            // Its heads and creases show underneath too, all there is to see of a storm's.
            let relief = mix(1.25 + 0.5 * storm, 0.72 - 0.12 * storm, smoothstep(0.35, 1.25, dh.z));
            let ambient = sky_base * relief * mix(0.72, 1.1, h) + from_under * mix(1.0, 0.35, h) * (1.0 - 0.5 * density);
            // Lightning inside the cloud lights it from within, a few hundred blocks round.
            // And sunlight come down through the cloud, more where it is thinner, so an underside
            // is modelled in soft greys from its bright rim to its heart rather than one flat tone.
            var inner = sunlight * max(to_sun.y, 0.0) * SUN_THROUGH * exp(-2.6 * max(dh.z, 0.0)) * (1.0 - storm);
            if a.cloud_flash.w > 0.0 {
                let to_flash = p - a.cloud_flash.xyz;
                inner += FLASH_LIGHT * a.cloud_flash.w * exp(-dot(to_flash, to_flash) / (FLASH_REACH * FLASH_REACH));
            }
            color += through * alpha * (lit + ambient + flash + inner);
            weighted += through * alpha * at;
            through *= 1.0 - alpha;
            if through < 0.02 {
                break;
            }
        }
    }
    if through > 0.999 {
        return out;
    }
    // The haze between the eye and the cloud, where most of it lies.
    let air = air_along(a, eye, direction * (weighted / (1.0 - through)), to_sun);
    out.light = color * air.transmittance + air.light * (1.0 - through);
    out.through = through;
    out.source = weighted / (1.0 - through);
    return out;
}

// How much light the ground and walls close around a point take from it (1 none): the shade
// that gathers under and beside whatever stands on something, a creature, a tuft, a barrel,
// which the terrain's own corner shading knows nothing of. From the depth on screen, after
// McGuire's Scalable Ambient Obscurance (2012): points on a spiral around it, and how far each
// stands out over its surface within `CONTACT_REACH` blocks. It rides in the air's
// transmittance, so it is smoothed and laid over the image as the air is, at no pass of its
// own.
const CONTACT_REACH: f32 = 0.9;
const CONTACT_TAPS: u32 = 8u;
const CONTACT_FADE = vec2(40.0, 72.0);
const CONTACT_MOST: f32 = 0.62;

fn point_at(pixel: vec2<i32>) -> vec3<f32> {
    let at = clamp(pixel, vec2(0), vec2<i32>(view.viewport.zw) - 1);
    let depth = textureLoad(depth_texture, at, 0);
    let uv = (vec2<f32>(at) + 0.5) / view.viewport.zw;
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    // The view's own space: Bevy's infinite reverse z.
    let far = view.clip_from_view[3][2] / max(depth, 1e-7);
    return vec3(ndc.x / view.clip_from_view[0][0], ndc.y / view.clip_from_view[1][1], -1.0) * far;
}

fn contact(pixel: vec2<i32>, view_depth: f32, strength: f32, turn: f32) -> f32 {
    let fade = 1.0 - smoothstep(CONTACT_FADE.x, CONTACT_FADE.y, view_depth);
    if strength <= 0.0 || fade <= 0.0 || view_depth < 0.6 {
        return 1.0;
    }
    let here = point_at(pixel);
    // The surface's normal, from the nearer neighbour each way, so an edge does not bend it.
    let right = point_at(pixel + vec2(1, 0)) - here;
    let left = here - point_at(pixel - vec2(1, 0));
    let down = point_at(pixel + vec2(0, 1)) - here;
    let up = here - point_at(pixel - vec2(0, 1));
    let across = select(left, right, abs(right.z) < abs(left.z));
    let along = select(up, down, abs(down.z) < abs(up.z));
    let normal = normalize(cross(along, across));
    let reach = clamp(CONTACT_REACH * view.clip_from_view[1][1] * 0.5 * view.viewport.w / view_depth, 4.0, 90.0);
    var closed = 0.0;
    for (var k = 0u; k < CONTACT_TAPS; k++) {
        let out = (f32(k) + 0.5) / f32(CONTACT_TAPS);
        let angle = (f32(k) * 2.39996 + turn * 6.2831853);
        let there = point_at(pixel + vec2<i32>(vec2(cos(angle), sin(angle)) * reach * out)) - here;
        let square = dot(there, there);
        let near = max(CONTACT_REACH * CONTACT_REACH - square, 0.0);
        closed += near * near * near * max((dot(there, normal) - 0.03 - 0.002 * view_depth) / (square + 0.02), 0.0);
    }
    let r2 = CONTACT_REACH * CONTACT_REACH;
    let shade = 1.0 - exp(-closed * 2.2 / (r2 * r2 * r2 * f32(CONTACT_TAPS)) * CONTACT_REACH);
    return 1.0 - min(shade * strength, 1.0) * CONTACT_MOST * fade;
}

struct Marched {
    @location(0) air: vec4<f32>,
    // The view depth the ray ended at, for the composite, and how far away its light comes
    // from, for finding it again next frame.
    @location(1) depth: vec2<f32>,
}

@fragment
fn march(in: FullscreenVertexOutput) -> Marched {
    let a = atmosphere;
    // The full-resolution pixel this half-resolution one stands for.
    let ray = surface(vec2<i32>(in.position.xy) * 2);
    let eye = view.world_position;
    // Where each ray's steps start, new every frame so the accumulation averages the grain
    // away. Near the eye, interleaved gradient noise; through the cloud, whose steps are
    // long and whose layers line up, white noise, as the gradient's diagonal pattern shows
    // there as streaks.
    let pixel = vec2<u32>(in.position.xy);
    let frame = globals.frame_count;
    let near = near_air(a, eye, ray.direction, ray.distance, interleaved_gradient_noise(in.position.xy, frame % 64u));
    // The cloud lies behind the air near the eye (or, around the eye inside it, mingles with
    // it, which this treats alike).
    let cloud = cloud_layer(a, eye, ray.direction, ray.distance, unit(pcg(pixel.x + pcg(pixel.y ^ 0x5bd1e995u) + pcg(frame))));
    var light = near.light + near.through * cloud.light;
    // A rainbow in the rain in front of whatever lies well beyond the eye, above the
    // horizon, where the sun shines on the rain (judged at the eye).
    if a.bow.w > 0.0 {
        let beyond = smoothstep(80.0, 250.0, ray.distance) * smoothstep(-0.04, 0.02, ray.direction.y);
        light += rainbow(a, ray.direction) * beyond * cloud_light(a, eye, eye, a.bow.xyz);
    }
    // Rays through cloud are found again next frame where the cloud was; the rest where
    // they ended (the sky's, far away, only by the turn of the view).
    let source = select(min(ray.distance, SKY), cloud.source, cloud.through < 0.97);
    let shade = contact(vec2<i32>(in.position.xy) * 2, ray.view_depth, a.fog_shape.w, interleaved_gradient_noise(in.position.xy + 31.0, frame % 64u));
    return Marched(vec4(light, near.through * cloud.through * shade), vec2(ray.view_depth, source));
}

#else

// How much a ray that ended `ended` away tells about a surface `distance` away: rays that
// ended much nearer or farther saw other things.
fn alike(ended: f32, distance: f32) -> f32 {
    let diff = abs(ended - distance);
    if diff < 1e-4 {
        return 1.0;
    }
    return exp(-diff / (0.05 * min(distance, ended) + 0.25));
}

#ifdef ACCUMULATE
// This frame's march blended into what the frames before saw of the same air, found where
// it was then by last frame's view, so the grain of each frame's steps averages away. The
// history is kept to the range of this frame's rays around (so nothing that moved leaves a
// trail), and dropped where the ray then ended at another depth (an edge that moved) or
// lay off the screen.
@fragment
fn accumulate(in: FullscreenVertexOutput) -> Accumulated {
    let ray = vec2<i32>(in.position.xy);
    let now = textureLoad(march_texture, ray, 0);
    let depths = textureLoad(ray_depths, ray, 0).rg;
    let blend = previous.blend.x;
    if blend >= 0.999 {
        return Accumulated(now, depths.r);
    }
    // Where this ray's light was last frame.
    let uv = (in.position.xy * 2.0) / view.viewport.zw;
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let far = view.world_from_clip * vec4(ndc, 1e-7, 1.0);
    let direction = normalize(far.xyz / far.w - view.world_position);
    let before = previous.clip_from_world * vec4(view.world_position + direction * depths.g, 1.0);
    let at = vec2(before.x / before.w * 0.5 + 0.5, 0.5 - before.y / before.w * 0.5);
    if before.w <= 0.0 || any(at < vec2(0.0)) || any(at > vec2(1.0)) {
        return Accumulated(now, depths.r);
    }
    let size = vec2<f32>(textureDimensions(history));
    let ended = textureLoad(history_depths, clamp(vec2<i32>(at * size), vec2(0), vec2<i32>(size) - 1), 0).r;
    // exp(-x) < 0.5 <=> x > ln(2) ~= 0.6931472
    if abs(ended - depths.r) > 0.6931472 * (0.05 * min(depths.r, ended) + 0.25) {
        return Accumulated(now, depths.r);
    }
    let last = vec2<i32>(textureDimensions(march_texture)) - 1;
    var low = now;
    var high = now;
    for (var k = 0; k < 9; k++) {
        if k == 4 {
            continue;
        }
        let near = textureLoad(march_texture, clamp(ray + vec2(k % 3, k / 3) - 1, vec2(0), last), 0);
        low = min(low, near);
        high = max(high, near);
    }
    let kept = clamp(textureSampleLevel(history, history_sampler, at, 0.0), low, high);
    return Accumulated(mix(kept, now, blend), depths.r);
}

struct Accumulated {
    @location(0) air: vec4<f32>,
    @location(1) depth: f32,
}
#endif

#ifdef COMPOSITE
// The accumulated rays around the pixel, blended bilinearly among those that ended about as
// far away as its own surface, so nothing bleeds across the edge of a trunk or a ridge.
// Any surface two pixels wide has one of the four rays on it.
@fragment
fn composite(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let distance = depth_at(pixel);
    // Where this pixel's centre falls among the half-resolution rays' centres.
    let at = in.position.xy * 0.5 - 0.5;
    let base = vec2<i32>(floor(at));
    let f = fract(at);
    let last = vec2<i32>(textureDimensions(march_texture)) - 1;
    var air = vec4(0.0);
    var total = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2(k & 1, k >> 1u);
        let ray = clamp(base + o, vec2(0), last);
        let bilinear = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        let weight = bilinear * (alike(textureLoad(ray_depths, ray, 0).r, distance) + 1e-4);
        air += textureLoad(march_texture, ray, 0) * weight;
        total += weight;
    }
    // Blended as light + image × transmittance.
    return air / max(total, 1e-6);
}
#endif

#endif
