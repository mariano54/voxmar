// Shared terrain lighting: warm sun or moon with soft cascaded shadows, cool sky light that
// falls off steeply into shade, ambient occlusion, block light, leaves glowing against
// the sun, water ripples, and the air between the eye and the surface. The sun, sky light
// and shadows come from the view bind group (directional and ambient light) and the
// atmosphere uniform, so day and night never touch material assets.

#define_import_path voxmar::lighting

#import bevy_pbr::mesh_view_bindings::{view, lights, globals}
#import voxmar::atmosphere::{Atmosphere, Aerial, aerial, cloud_across, cloud_light, cloud_seen, dusk_glow, dusk_tint, lamp_shade, far_color, water_glow}
#import voxmar::clouds::value_noise
#ifdef CLOUD_MAP
#import voxmar::atmosphere::cloud_map_sampler
#endif
#import voxmar::shadows::soft_shadow

// Bound with every terrain material (terrain.rs, binding 6 of group 2).
@group(2) @binding(6) var<uniform> atmosphere: Atmosphere;
#ifdef CLOUD_MAP
// The colours of the light of the lamps around (render/lamps.rs), and the clamping sampler the
// cloud maps bind.
@group(2) @binding(18) var lamp_colours: texture_3d<f32>;
// And where the lamp that lights a place stands from it, and its level over 15.
@group(2) @binding(19) var lamp_places: texture_3d<f32>;
#endif

// Per face index: the six cube faces, then a plant's two diagonal quads, which are lit
// as if facing up so both sides and every blade of a tuft read alike.
const NORMALS = array<vec3<f32>, 8>(
    vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0),
    vec3(0.0, 1.0, 0.0), vec3(0.0, -1.0, 0.0),
    vec3(0.0, 0.0, 1.0), vec3(0.0, 0.0, -1.0),
    vec3(0.0, 1.0, 0.0), vec3(0.0, 1.0, 0.0),
);
// Minecraft-style directional shading for ambient light.
const FACE_SHADE = array<f32, 8>(0.62, 0.62, 1.0, 0.5, 0.8, 0.8, 0.85, 0.85);
const BLOCK_LIGHT_COLOR = vec3(1.0, 0.74, 0.44);
const BLOCK_LIGHT_FAR = vec3(1.0, 0.5, 0.2);
// Share of the sunlight on open ground that it scatters back up, on average over grass,
// sand, rock and leaves.
const GROUND_ALBEDO: f32 = 0.3;

// Brightness rises slowly at low light levels, like Minecraft's light table.
fn light_curve(level: f32) -> f32 {
    return level / (2.5 - 1.5 * level);
}

// The hue of block light by its level: a flame's gold by it, deepening through orange to a dull
// ember at the edge of the dark (render/mod.rs `SceneLight` is the same).
fn flame_hue(level: f32) -> vec3<f32> {
    return mix(BLOCK_LIGHT_FAR, BLOCK_LIGHT_COLOR, smoothstep(0.2, 0.95, level));
}

// The lamp that lights a place (render/lamps.rs): where it stands from there and its level (0
// for none), and the hue of its light where that is no flame's, times how much of it is not.
struct Lamp {
    to: vec3<f32>,
    level: f32,
    hue: vec4<f32>,
};

fn lamp_at(world: vec3<f32>) -> Lamp {
#ifdef CLOUD_MAP
    if atmosphere.lamps.w > 0.0 {
        let at = (world - atmosphere.lamps.xyz) / (atmosphere.lamps.w * vec3<f32>(textureDimensions(lamp_colours)));
        if all(at > vec3(0.0)) && all(at < vec3(1.0)) {
            let place = textureSampleLevel(lamp_places, cloud_map_sampler, at, 0.0);
            return Lamp(place.xyz, place.w, textureSampleLevel(lamp_colours, cloud_map_sampler, at, 0.0));
        }
    }
#endif
    return Lamp(vec3(0.0), 0.0, vec4(0.0));
}

// The light of the lamps around on a face at `world` with block light `level`: theirs as the
// light engine spread it, shaded from where they stand and in their colour (the teal of a
// glowcap grove, a crystal's violet), or the light held in the hand where that is more.
fn lamp_light(level: f32, world: vec3<f32>, normal: vec3<f32>, soft: bool) -> vec3<f32> {
    var light = vec3(0.0);
    if level > 0.0 {
        let lamp = lamp_at(world);
        light = (flame_hue(level) * (1.0 - lamp.hue.a) + lamp.hue.rgb) * lamp_shade(level, lamp.to, lamp.level, normal, soft);
    }
    let held = atmosphere.held;
    if held.w > 0.0 {
        let to_held = held.xyz - world;
        let left = held.w - length(to_held) / 15.0;
        if left > 0.0 {
            light = max(light, flame_hue(left) * lamp_shade(left, to_held, held.w, normal, soft));
        }
    }
    return light;
}

// What a polished thing at `world` mirrors of the lamp that lights it, to add to its colour by
// how much it shines.
fn lamp_glint(world: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, level: f32) -> vec3<f32> {
    let lamp = lamp_at(world);
    if level <= 0.0 || lamp.level <= 0.0 {
        return vec3(0.0);
    }
    let seen = max(dot(reflect(-to_eye, normal), normalize(lamp.to + vec3(0.0, 1e-3, 0.0))), 0.0);
    return (flame_hue(level) * (1.0 - lamp.hue.a) + lamp.hue.rgb) * level * level * (0.12 * seen + 0.9 * pow(seen, 24.0));
}

// How much lighter or darker the grass is at `xz`, in patches from a couple of blocks to a few
// dozen across, as a real meadow's is; the ground and the blades on it alike.
fn grass_patch(xz: vec2<f32>) -> f32 {
    return 0.8 + 0.25 * value_noise(xz / 17.0) + 0.15 * value_noise(xz / 3.7 + 5.1);
}

// How squarely the light falls on leaves and blades turned `cosine` to it: they wrap it round,
// thin and lying every way as they are, so the side away from it is dim, not black.
fn foliage_facing(cosine: f32) -> f32 {
    return 0.32 + select(0.32, 0.68, cosine > 0.0) * cosine;
}

// The colour sunlight takes passing through a leaf: a warmer, more vivid green.
const THROUGH_LEAF = vec3(1.15, 1.2, 0.45);
// How much of it still comes through a whole crown.
const THROUGH_CROWN: f32 = 0.3;

fn sun_direction() -> vec3<f32> {
    return lights.directional_lights[0].direction_to_light;
}

fn sun_color() -> vec3<f32> {
    return lights.directional_lights[0].color.rgb;
}

// Fraction of direct sun reaching `world` on a face with `normal`, from the cascaded
// shadow maps (see shadows.wgsl): with soft edges as wide as the caster is far, or, not
// `soft`, the maps' own edges, a quarter of the cost.
fn sun_shadow(world: vec3<f32>, normal: vec3<f32>, soft: bool) -> f32 {
    return soft_shadow(atmosphere, world, normal, soft);
}

// Lit colour of a voxel face. `sky` and `block` are 0..1 light levels, `ao` the occlusion
// factor, `foliage` lights leaves and plants as thin and translucent, and `soft` picks
// soft-edged shadows (see `sun_shadow`).
fn shade(
    albedo: vec3<f32>,
    world: vec3<f32>,
    face: u32,
    sky: f32,
    block: f32,
    ao: f32,
    foliage: bool,
    soft: bool,
) -> vec3<f32> {
    return shade_normal(albedo, world, NORMALS[face], FACE_SHADE[face], sky, block, ao, foliage, soft);
}

// Lit colour of any surface with a normal and an ambient shading factor, its shadows
// `soft` or not (see `sun_shadow`).
fn shade_normal(
    albedo: vec3<f32>,
    world: vec3<f32>,
    normal: vec3<f32>,
    ambient_shade: f32,
    sky: f32,
    block: f32,
    ao: f32,
    foliage: bool,
    soft: bool,
) -> vec3<f32> {
    let to_sun = sun_direction();
    var facing = dot(normal, to_sun);
    if foliage {
        facing = foliage_facing(facing);
    }
    // Sunlight only reaches places open to the sky (never into caves, whatever the shadow
    // maps missed); the shadow maps add the exact shapes, and passing clouds their shade.
    let open = smoothstep(0.35, 0.75, sky);
    var cloud = 1.0;
    var cloud_known = false;
    var sunlit = 0.0;
    if facing > 0.0 && open > 0.0 {
        sunlit = open * sun_shadow(world, normal, soft);
        if sunlit > 0.0 {
            cloud = cloud_light(atmosphere, view.world_position, world, to_sun);
            cloud_known = true;
            sunlit *= cloud;
        }
    }
    let sun_col = sun_color();
    let direct = sun_col * facing * sunlit;
    // Sky light falls off steeply with the sky light level, so forest floors, overhangs and
    // the inside of crowns are much darker than open ground; occlusion grounds corners.
    let occlusion = select(pow(ao, atmosphere.surface.y), 1.0, ao >= 0.999);
    let sky_factor = select(select(pow(sky, atmosphere.surface.x), 1.0, sky >= 0.999), 0.0, sky <= 0.001);
    // At dusk and dawn, faces turned towards the sun take the warmer sky on its side, those
    // turned away the cooler one.
    let ambient = lights.ambient_color.rgb * dusk_tint(atmosphere, normal * 0.5) * sky_factor * ambient_shade * occlusion;
    var torch = vec3(0.0);
    if block > 0.0 || atmosphere.held.w > 0.0 {
        torch = lamp_light(block, world, normal, foliage) * ao * mix(ao, 1.0, 0.5);
    }
    let floor = least_light(world, normal, sky) * ao;
    // Sunlight bounced off the sunlit ground around: a wall sees half ground, an underside
    // all of it. Without it the shaded side of a one-block step was lit by the sky alone,
    // several times darker than the sunlit ground beside it, and the corners of terraced
    // beaches and grass ledges stood out as dark teeth.
    let bounce = sun_col * max(to_sun.y, 0.0) * GROUND_ALBEDO * 0.5 * (1.0 - normal.y) * open * ao
        * atmosphere.ground.w;
    var light = ambient + bounce + direct * mix(1.0, ao, 0.3) + torch + floor + strike_light(normal, foliage, sky) * ao;
    if foliage && open > 0.0 && atmosphere.surface.z > 0.0 {
        // Sunlight through leaves and blades, brightest looking towards the sun. A leaf in
        // the shade of the crown it belongs to still glows where only a leaf or so lies
        // between it and the sun, as Complementary's leaves do: its shadow is looked up a
        // block and a quarter towards the sun, past the leaves in front of it, so the rim
        // and underside of a crown glow green against the light and its heart stays dark.
        var glow = sunlit;
        if sunlit < 0.5 {
            let through = 0.6 * open * sun_shadow(world + to_sun * 1.25, to_sun, false);
            if through > glow {
                if !cloud_known {
                    cloud = cloud_light(atmosphere, view.world_position, world, to_sun);
                }
                glow = through * cloud;
            } else if glow <= 0.0 {
                // Its heart keeps a little of the sun beyond the whole crown.
                glow = THROUGH_CROWN * open * sun_shadow(world + to_sun * 5.0, to_sun, false);
            }
        }
        if glow > 0.0 {
            let to_eye = normalize(view.world_position - world);
            let cos_t = max(dot(-to_eye, to_sun), 0.0);
            let t2 = cos_t * cos_t;
            light += sun_col * THROUGH_LEAF * glow * atmosphere.surface.z * (0.15 + t2 * t2);
        }
    }
    return albedo * light;
}

// Lightning's light on a face turned `normal`, in the open: hard and blue-white from the bolt's
// side, so for an instant every trunk and wall stands out from its own dark.
fn strike_light(normal: vec3<f32>, foliage: bool, sky: f32) -> vec3<f32> {
    let strike = atmosphere.strike;
    if strike.w <= 0.0 {
        return vec3(0.0);
    }
    let facing = dot(normal, strike.xyz);
    return STRIKE_LIGHT * strike.w * select(max(facing, 0.0), 0.7, foliage) * smoothstep(0.3, 0.9, sky);
}

const STRIKE_LIGHT = vec3(2.1, 2.4, 3.1);

// The light no place goes below. Under the ground, where no sky reaches, the eye makes out a
// little more of what is near: tops from walls, a pillar from the wall behind it, fading into
// the dark within a couple of dozen blocks.
fn least_light(world: vec3<f32>, normal: vec3<f32>, sky: f32) -> vec3<f32> {
    let least = vec3(0.010, 0.010, 0.014);
    if sky > 0.3 {
        return least;
    }
    let away = distance(world, view.world_position);
    let turned = 0.62 + 0.38 * normal.y + 0.16 * abs(normal.x);
    return least + CAVE_LIGHT * turned * exp(-away / 26.0) * (1.0 - sky / 0.3);
}

const CAVE_LIGHT = vec3(0.072, 0.08, 0.108);

// Per-fragment lighting terms shared across multiple faces at the same world position
// (distant terrain steps/crowns, water surface + glint), so cloud shadows, sky falloff
// and shadow-range checks run once per pixel instead of up to eight times.
struct SurfaceLight {
    to_sun: vec3<f32>,
    sun_col: vec3<f32>,
    ambient_sky: vec3<f32>,
    open: f32,
    cloud: f32,
    shadow_up: f32,
    foliage_back: f32,
    in_shadows: bool,
};

fn surface_light(world: vec3<f32>, sky: f32, soft: bool) -> SurfaceLight {
    let to_sun = sun_direction();
    let sun_col = sun_color();
    let open = smoothstep(0.35, 0.75, sky);
    let sky_factor = select(select(pow(sky, atmosphere.surface.x), 1.0, sky >= 0.999), 0.0, sky <= 0.001);
    let ambient_sky = lights.ambient_color.rgb * sky_factor;
    var cloud = 1.0;
    var shadow_up = 1.0;
    var in_shadows = false;
    if open > 0.0 {
        cloud = cloud_light(atmosphere, view.world_position, world, to_sun);
        let light = &lights.directional_lights[0];
        if atmosphere.shadow.x > 0.0 && lights.n_directional_lights > 0u && ((*light).flags & 1u) != 0u {
            let count = (*light).num_cascades;
            let depth = -(view.view_from_world * vec4(world, 1.0)).z;
            if count > 0u && depth < (*light).cascades[count - 1u].far_bound {
                in_shadows = true;
                if to_sun.y > 0.0 {
                    shadow_up = sun_shadow(world, vec3(0.0, 1.0, 0.0), soft);
                }
            }
        }
    }
    var foliage_back = 0.0;
    if open > 0.0 && atmosphere.surface.z > 0.0 {
        let to_eye = normalize(view.world_position - world);
        let cos_t = max(dot(-to_eye, to_sun), 0.0);
        let t2 = cos_t * cos_t;
        foliage_back = atmosphere.surface.z * (0.15 + t2 * t2);
    }
    return SurfaceLight(to_sun, sun_col, ambient_sky, open, cloud, shadow_up, foliage_back, in_shadows);
}

fn shade_surface(
    s: SurfaceLight,
    world: vec3<f32>,
    normal: vec3<f32>,
    ambient_shade: f32,
    ao: f32,
    foliage: bool,
    is_up: bool,
) -> vec3<f32> {
    var facing = dot(normal, s.to_sun);
    if foliage {
        facing = foliage_facing(facing);
    }
    var sunlit = 0.0;
    if facing > 0.0 && s.open > 0.0 {
        let sh = select(select(1.0, sun_shadow(world, normal, false), s.in_shadows), s.shadow_up, is_up);
        sunlit = s.open * sh * s.cloud;
    }
    let direct = s.sun_col * facing * sunlit;
    let occlusion = select(pow(ao, atmosphere.surface.y), 1.0, ao >= 0.999);
    let ambient = s.ambient_sky * dusk_tint(atmosphere, normal * 0.5) * ambient_shade * occlusion;
    let floor = vec3(0.010, 0.010, 0.014) * ao;
    let bounce = s.sun_col * max(s.to_sun.y, 0.0) * GROUND_ALBEDO * 0.5 * (1.0 - normal.y) * s.open * ao * atmosphere.ground.w;
    var light = ambient + bounce + direct * mix(1.0, ao, 0.3) + floor + strike_light(normal, foliage, 1.0) * s.open;
    if foliage && s.foliage_back > 0.0 {
        var glow = sunlit;
        if sunlit < 0.5 {
            let sh = select(1.0, sun_shadow(world + s.to_sun * 1.25, s.to_sun, false), s.in_shadows);
            glow = max(glow, 0.6 * s.open * sh * s.cloud);
        }
        light += s.sun_col * THROUGH_LEAF * glow * s.foliage_back;
    }
    return light;
}

// How much darker soaked ground is than dry (it reads darker and a little glossier, never
// paler).
const WET_DARKENING: f32 = 0.38;
// How much brighter than the soaked ground its gloss may make it, at most.
const WET_GLOSS: f32 = 1.15;

const SNOW: vec3<f32> = vec3<f32>(0.86, 0.9, 0.96);

// The middle of the ground's texel at `xz`.
fn texel_centre(xz: vec2<f32>) -> vec2<f32> {
    return (floor(xz * 16.0) + 0.5) / 16.0;
}

// How thick the snow lying around covers a surface there (0 or nearly all): in drifts on level
// tops, their edges ragged along the texels, thinning drift by drift as the cover falls and
// never all at once; on slopes, as a crown's clumps are, less the steeper they are.
fn snow_on(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let at = texel_centre(world.xz);
    let drifts = value_noise(at * 0.37 + 3.1) * 0.62 + value_noise(at * 1.9) * 0.26 + value_noise(at * 9.7) * 0.12;
    let lies = atmosphere.ground.z * 1.15 * smoothstep(0.15, 0.85, normal.y);
    return smoothstep(1.0 - lies, 1.02 - lies, drifts) * 0.94;
}

// A surface after the weather: darker where rain has wet it, darker still in puddles on
// open level ground (which rise and dry with the wetness), whitened by frost, and dusted
// with snow on top once enough lies around (the server turns grass snowy itself). Returns
// the albedo, and in w how wet it is (1 in a puddle), for `wet_sheen`.
fn weathered(albedo: vec3<f32>, world: vec3<f32>, normal: vec3<f32>, sky: f32) -> vec4<f32> {
    let wetness = atmosphere.ground.x;
    let frost = atmosphere.ground.y;
    let snow = atmosphere.ground.z;
    if wetness <= 0.0 && frost <= 0.0 && snow <= 0.0 {
        return vec4(albedo, 0.0);
    }
    // Rain and frost settle where the sky is open, most on top faces.
    let exposed = smoothstep(0.8, 1.0, sky);
    var wet = wetness * exposed * saturate(0.35 + 0.65 * normal.y);
    if normal.y > 0.9 && wetness > 0.0 {
        // Their edges run along the ground's texels.
        let at = texel_centre(world.xz);
        let patches = value_noise(at * 0.21) * 0.6 + value_noise(at * 0.53 + 7.3) * 0.32 + value_noise(at * 2.9) * 0.08;
        let level = 0.75 - 0.3 * wetness;
        wet = max(wet, smoothstep(level, level + 0.02, patches) * smoothstep(0.3, 0.6, wetness) * exposed);
    }
    // Wet ground is darker, as soaked soil, sand and stone are (the saturation lift here
    // goes back into the gloss `wet_sheen` lays in the ground's own colour).
    var color = albedo * (1.0 - WET_DARKENING * min(wet, 1.0));
    let grey = dot(color, vec3(0.2126, 0.7152, 0.0722));
    color = max(mix(vec3(grey), color, 1.0 + 0.3 * min(wet, 1.0)), vec3(0.0));
    if frost > 0.0 {
        let rime = frost * exposed * saturate(normal.y * 0.8 + 0.2) * smoothstep(0.35, 0.6, value_noise(world.xz * 1.7 + world.y));
        color = mix(color, vec3(0.78, 0.84, 0.9), rime * 0.6);
    }
    if snow > 0.0 {
        color = mix(color, SNOW, snow_on(world, normal) * exposed);
        wet *= 1.0 - snow;
    }
    return vec4(color, wet);
}

// The sky mirrored by a wet surface, most at a glancing angle and in puddles. A puddle's
// surface ripples (and rings where rain falls on it), so what it mirrors moves from pixel
// to pixel and breaks up; it mirrors the clouds as well as the sky. A flat mirror of the
// sky's colour alone made every puddle one even tint, the same at every point
// (Mariano's playtest, 2026-10-06).
fn wet_sheen(color: vec3<f32>, world: vec3<f32>, normal: vec3<f32>, wet: f32, sky: f32, block: f32) -> vec3<f32> {
    if wet <= 0.0 {
        return color;
    }
    let to_eye = normalize(view.world_position - world);
    let puddle = smoothstep(0.6, 1.0, wet);
    var surface = normal;
    if puddle > 0.0 && normal.y > 0.9 {
        // How hard it rains (the storm term of the cloud layer: falling rain, more in storms).
        let rain = saturate(atmosphere.cloud_shape.w * 2.0);
        surface = normalize(mix(normal, water_normal(world * 2.5), puddle) + vec3(raindrop_rings(world.xz, rain), 0.0).xzy * puddle);
    }
    let f1 = 1.0 - max(dot(surface, to_eye), 0.0);
    let f2 = f1 * f1;
    // A puddle mirrors more than water does by the book, as the sea does (water.wgsl), so it
    // reads as one from a standing height.
    let fresnel = mix(0.02 + 0.98 * f2 * f2 * f1, 0.07 + 0.93 * f2 * f1, puddle);
    let mirrored = reflect(-to_eye, surface);
    var reflection = far_color(atmosphere, view.world_position, mirrored, sun_direction());
    if puddle > 0.0 {
        let cloud = reflected_cloud(world, mirrored);
        reflection = reflection * (1.0 - cloud.a) + cloud.rgb;
    }
    // Soaked ground mirrors the sky's brightness in its own colour, a gloss; a puddle, thin
    // water over the ground, half in the sky's colour. Sky blue mixed into red sand turned
    // it pink.
    let luminance = vec3(0.2126, 0.7152, 0.0722);
    let in_own_colour = dot(reflection, luminance) * color / max(dot(color, luminance), 1e-4);
    reflection = mix(in_own_colour, reflection, 0.5 * puddle);
    let sheened = mix(color, reflection * smoothstep(0.5, 0.9, sky), fresnel * mix(0.35 * wet, 0.9, puddle));
    // Never pale: a glancing sheen of bright sky over sand or gravel read as frost. What it
    // mirrors still shows, as a gloss a little brighter than the soaked ground, which keeps
    // its colour.
    let soaked = dot(color, vec3(0.2126, 0.7152, 0.0722)) * WET_GLOSS;
    let bright = dot(sheened, vec3(0.2126, 0.7152, 0.0722));
    let kept = sheened * mix(min(1.0, soaked / max(bright, 1e-4)), 1.0, puddle);
    return kept + wet_glints(world, surface, to_eye, wet, puddle, sky, block);
}

// The highlights on wet ground: lamps, lightning and what sun there is caught in the film of
// water, broken up over the block textures' texels, whole in a puddle.
fn wet_glints(world: vec3<f32>, surface: vec3<f32>, to_eye: vec3<f32>, wet: f32, puddle: f32, sky: f32, block: f32) -> vec3<f32> {
    let texel = floor(world * 16.0 + surface * 0.5);
    let h = fract(sin(dot(texel, vec3(127.1, 311.7, 74.7))) * vec3(43758.5453, 22578.1459, 19642.3490)) - 0.5;
    let rough = normalize(surface + h * mix(0.35, 0.03, puddle));
    var glints = lamp_glint(world, rough, to_eye, block) * 1.3;
    let mirrored = reflect(-to_eye, rough);
    let open = smoothstep(0.5, 0.95, sky);
    if open > 0.0 {
        glints += sun_color() * pow(max(dot(mirrored, sun_direction()), 0.0), 60.0) * 0.9 * open;
        if atmosphere.strike.w > 0.0 {
            glints += STRIKE_LIGHT * atmosphere.strike.w * pow(max(dot(mirrored, atmosphere.strike.xyz), 0.0), 10.0) * 0.5 * open;
        }
    }
    return glints * min(wet, 1.0) * mix(0.45, 1.0, puddle);
}

// The slope rings that falling rain spreads over a puddle at `xz`, `rain` 0..1: on a grid of
// cells half a block across, each a drop's ring at its own moment, widening and fading.
fn raindrop_rings(xz: vec2<f32>, rain: f32) -> vec2<f32> {
    if rain <= 0.0 {
        return vec2(0.0);
    }
    let cell = floor(xz * 2.0);
    let within = fract(xz * 2.0) - 0.5;
    let h = fract(sin(dot(cell, vec2(127.1, 311.7))) * 43758.5453);
    let t = fract(globals.time * (0.6 + 0.8 * h) + h * 7.0);
    let offset = vec2(fract(h * 13.0), fract(h * 29.0)) * 0.4 - 0.2;
    let d = within - offset;
    let r = length(d);
    let ring = sin((r - t * 0.45) * 40.0) * smoothstep(0.08, 0.0, abs(r - t * 0.45)) * (1.0 - t);
    return select(vec2(0.0), d / max(r, 1e-3) * ring * 0.45 * rain, h < rain);
}

// Light a glowing block gives off by itself (`glow` 0..1, from its light level): its bright
// texels, as the lit part of a lantern or the cracks of magma, glow brightly enough to
// bloom at full strength; its dark texels do not glow.
fn self_glow(albedo: vec3<f32>, texel: vec3<f32>, glow: f32) -> vec3<f32> {
    let bright = smoothstep(0.2, 0.6, dot(texel, vec3(0.2126, 0.7152, 0.0722)));
    return albedo * glow * bright * atmosphere.surface.w;
}

// Small animated ripples for the water surface normal. Their slopes have a variance of
// about 0.0013.
fn water_normal(world: vec3<f32>) -> vec3<f32> {
    let t = globals.time;
    let p = world.xz;
    let dx = sin(p.x * 0.9 + t * 1.3) * 0.5 + sin(p.x * 2.3 - p.y * 1.1 + t * 2.1) * 0.25 + sin(dot(p, vec2(0.6, 1.7)) + t * 0.8) * 0.3;
    let dz = cos(p.y * 1.1 + t * 1.1) * 0.5 + cos(p.y * 2.7 + p.x * 0.7 - t * 1.7) * 0.25 + cos(dot(p, vec2(-1.4, 0.5)) + t * 0.9) * 0.3;
    return normalize(vec3(dx * 0.08, 1.0, dz * 0.08));
}

// The air between the eye and `world`: haze, ground fog and the weather's fog (see
// atmosphere.wgsl), as how much of what lies there shows through and the light the air
// adds on the way.
fn air_between(world: vec3<f32>) -> Aerial {
    return aerial(atmosphere, view.world_position, world - view.world_position, sun_direction());
}

// The low cloud seen from `world` along `direction`, for the sky in reflections, in
// premultiplied colour and opacity.
fn reflected_cloud(world: vec3<f32>, direction: vec3<f32>) -> vec4<f32> {
    return cloud_seen(atmosphere, view.world_position, world, direction, sun_direction(), sun_color(), lights.ambient_color.rgb);
}

// How much of the sun's disc the low cloud leaves in view from `world`. A glint off water
// is the sun itself, mirrored, so it hides behind cloud as the sun does, not just dims as
// the light beneath does.
fn sun_unclouded(world: vec3<f32>) -> f32 {
    return 1.0 - cloud_across(atmosphere, view.world_position, world, sun_direction()).x;
}

// The horizon's colour `horizon` looking along `direction`, warmer towards the low sun
// and cooler away from it (`dusk_tint`).
fn horizon_along(horizon: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    return horizon * dusk_tint(atmosphere, direction) + dusk_glow(atmosphere, direction);
}

// Under water, what the water scatters towards the eye along a ray heading `direction`
// from just under its surface, as far as it goes.
fn glow_below_surface(direction: vec3<f32>) -> vec3<f32> {
    return water_glow(atmosphere, 0.0, direction.y, 1e4);
}

// `color` at `world` seen through the air. Real chunks, distant terrain, water and the
// sky's horizon all fade into the same colours.
fn apply_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let air = air_between(world);
    return color * air.transmittance + air.light;
}
