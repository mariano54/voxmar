// The air between the eye and what it sees: clear-air haze that thins with height, ground
// fog (valley fog, dawn mist, sea fog) filling the land below a height and thinning above
// it, the weather's fog, and the low cloud, a layer at a height in the world. Haze, fog and
// ground fog beyond the volumetric pass's reach are integrated analytically along the view
// ray here, so they cost a few exponentials per pixel and never band or shimmer; nearer,
// ground fog takes its uneven, drifting shape in the volumetric pass (volumetric.wgsl),
// which also draws the clouds. The terrain, the sky and that pass share these functions and
// one uniform (render/atmosphere.rs).

#define_import_path voxmar::atmosphere

#import voxmar::clouds::{cloud_body, cloud_detail, cloud_threshold, value_noise, value_noise3}
#import voxmar::water::{absorption, scattering}

struct Atmosphere {
    // Shadows. x: filter taps (0: no shadows, 1: one bilinear tap), y: penumbra width per
    // block between caster and receiver, z: normal offset in shadow texels, w: widest
    // penumbra, in blocks.
    shadow: vec4<f32>,
    // Surfaces. x: how steeply sky light falls off into shade (an exponent), y: ambient
    // occlusion strength, z: how brightly leaves and plants glow when the sun is behind
    // them, w: how brightly glowing blocks glow by themselves.
    surface: vec4<f32>,
    // Clear-air haze. rgb: its colour, lit by the sky (the horizon's colour), w: how much
    // light it takes out per block at its base.
    haze: vec4<f32>,
    // x: the height haze is densest at, y: the height over which it thins by e, z and w:
    // where the distant terrain's edge starts and finishes fading into the sky.
    haze_shape: vec4<f32>,
    // Sunlight scattered by the air. rgb: its colour around the sun (as the sky's glow), w:
    // how far the volumetric light pass reaches, in blocks (0 when it is off, and the haze
    // then scatters all of it).
    glow: vec4<f32>,
    // Fog. rgb: its colour, lit by the sky and the sun, w: how much light the weather's fog
    // (mist, whiteout, rain, dust) takes out per block at its base.
    fog: vec4<f32>,
    // x: the height the weather's fog is thick below (around the eye, whose weather it
    // is), y: the height over which it thins by e above that, z: sea level, below which
    // the volumetric pass draws no ground fog (water and caves lie there), w: how strongly
    // that pass darkens the light where things stand close together (`contact_shade`).
    fog_shape: vec4<f32>,
    // Ground fog. x: light taken out per block inside it, y: the height of its top, z: the
    // height over which it thins by e above that, w: how far the volumetric pass draws it
    // (it is analytic beyond), 0 for nowhere.
    mist: vec4<f32>,
    // Volumetric light. x: strength, y: ray steps, z: sunlight scattered evenly in every
    // direction, besides the glow around the sun, w: how much more of the clear air
    // scatters it than dims (shafts show in clear weather too).
    rays: vec4<f32>,
    // The low cloud (clouds.wgsl). xy: the noise coordinates over the eye, z: how much of
    // the sky it covers, w: how heaped it is.
    clouds: vec4<f32>,
    // x, y: the heights of its base and top, z: seconds it has been forming for, w: how
    // stormy it is (dark bases).
    cloud_shape: vec4<f32>,
    // x: how dark its shadows on the land are, y: a lightning flash in it, z: steps through
    // it in the volumetric pass (0: no clouds drawn), w: how far it is drawn, in blocks.
    cloud_look: vec4<f32>,
    // The cloud map (render/cloud_map.rs). xy: its corner from the eye (x, z), z: the
    // blocks it spans, w: 1 while it is drawn.
    cloud_map: vec4<f32>,
    // The cloud shade map (render/cloud_map.rs), likewise.
    cloud_shade: vec4<f32>,
    // The ground. x: how wet rain has left it, y: frost on it, z: snow lying around, w:
    // how much sunlight it bounces onto walls and undersides.
    ground: vec4<f32>,
    // Under water (see `under_water`). rgb: the colour of the water the eye is in, w: the
    // height of its surface.
    water: vec4<f32>,
    // rgb: sun and sky light falling on that surface, w: 1 while the eye is under water.
    water_light: vec4<f32>,
    // x, y: how strongly water absorbs and scatters light (the pack's).
    water_scales: vec4<f32>,
    // Dusk and dawn (see `dusk_tint`). xy: the way to the sun across the land, z: how
    // strongly its side of the sky is warmer than the other.
    dusk: vec4<f32>,
    // Lightning inside the low cloud: xyz where (world space), w how bright, 0..1.
    cloud_flash: vec4<f32>,
    // A rainbow (see `rainbow`): xyz the direction to the sun, w how strong (above 0.75 a
    // double one), 0 for none.
    bow: vec4<f32>,
    // A light held in the player's hand (a firebrand): xyz where it is, w its light level
    // over 15 (0: none held). It lights what is near as a block giving that light would,
    // one level less a block, without waiting for the light to spread (`held_light`).
    held: vec4<f32>,
    // rgb: sunlight still reaching the low cloud from under the horizon at dusk and dawn.
    afterglow: vec4<f32>,
    // The colours of the light of the lamps around (render/lamps.rs). xyz: the corner of the
    // box they are kept for, w: its cells' side in blocks, 0 with none to colour.
    lamps: vec4<f32>,
    // Lightning lighting the land: xyz the way to it, w how brightly, 0..1.
    strike: vec4<f32>,
};

// At full dusk or dawn, how much more red, green and blue the side of the sky towards the
// sun has, and the side away from it less: a warm, bright glow under the low sun, the
// cool, dimmer sky opposite under the earth's shadow.
const DUSK_CONTRAST = vec3(0.45, 0.12, -0.25);

// The tint the sky's light takes looking along `direction` at dusk and dawn, as a factor
// (1 at other times): its horizontal part says how far it looks towards the sun, so the
// zenith, and a top face, take neither side. A shorter `direction` takes less of it.
fn dusk_tint(a: Atmosphere, direction: vec3<f32>) -> vec3<f32> {
    return max(vec3(1.0) + DUSK_CONTRAST * (dot(direction.xz, a.dusk.xy) * a.dusk.z), vec3(0.0));
}

// The light the low sun, or the sun just gone, lays along the sky looking along `direction`: an
// ember band on the horizon on its side and a rose veil over it, fading round to the other.
fn dusk_glow(a: Atmosphere, direction: vec3<f32>) -> vec3<f32> {
    let strength = max(a.afterglow.r, max(a.afterglow.g, a.afterglow.b));
    if strength <= 0.0 {
        return vec3(0.0);
    }
    let toward = 0.5 + 0.5 * dot(direction.xz / max(length(direction.xz), 1e-3), a.dusk.xy);
    let y = max(direction.y, 0.0);
    let low = y / 0.11;
    let high = (y - 0.2) / 0.17;
    let ember = exp(-low * low) * toward * toward * toward * toward * 0.75;
    let rose = exp(-high * high) * (0.1 + 0.9 * toward * toward) * 0.11;
    return a.afterglow.rgb * ember + vec3(0.95, 0.4, 0.52) * strength * rose;
}

const BLOCK_LIGHT_COLOR = vec3(1.0, 0.74, 0.44);
const BLOCK_LIGHT_FAR = vec3(1.0, 0.5, 0.2);

// The hue of block light by its level: a flame's gold by it, deepening through orange to a dull
// ember at the edge of the dark (render/mod.rs `SceneLight` is the same).
fn flame_hue(level: f32) -> vec3<f32> {
    return mix(BLOCK_LIGHT_FAR, BLOCK_LIGHT_COLOR, smoothstep(0.2, 0.95, level));
}

// Lightning's light on a face turned `normal`, in the open: hard and blue-white from the bolt's
// side, so for an instant every trunk and wall stands out from its own dark.
fn strike_light(strike: vec4<f32>, normal: vec3<f32>, foliage: bool, sky: f32) -> vec3<f32> {
    let facing = dot(normal, strike.xyz);
    return STRIKE_LIGHT * strike.w * select(max(facing, 0.0), 0.7, foliage) * smoothstep(0.3, 0.9, sky);
}

const STRIKE_LIGHT: vec3<f32> = vec3<f32>(2.1, 2.4, 3.1);

// The light no place goes below.
const LEAST_LIGHT: vec3<f32> = vec3<f32>(0.010, 0.010, 0.014);

// The light a face has besides the day's and the lamps': lightning's, and, under the ground,
// where no sky reaches, the little by which the eye makes out what is near: tops from walls, a
// pillar from the wall behind it, fading into the dark within a couple of dozen blocks. One
// branch for both, which a day's every pixel passes by (it is 0.05 ms of a frame at 1080p).
fn dim_light(strike: vec4<f32>, eye: vec3<f32>, world: vec3<f32>, normal: vec3<f32>, foliage: bool, sky: f32) -> vec3<f32> {
    if sky > CAVE_SKY && strike.w <= 0.0 {
        return vec3(0.0);
    }
    var light = vec3(0.0);
    if sky < CAVE_SKY {
        let turned = 0.62 + 0.38 * normal.y + 0.16 * abs(normal.x);
        light = CAVE_LIGHT * turned * exp(-distance(world, eye) / 26.0) * (1.0 - sky / CAVE_SKY);
    }
    if strike.w > 0.0 {
        light += strike_light(strike, normal, foliage, sky);
    }
    return light;
}

const CAVE_SKY: f32 = 0.3;
const CAVE_LIGHT = vec3(0.072, 0.08, 0.108);

// How brightly block light of `level` (0..1) lies on a face with `normal`, from a lamp
// `to_lamp` away (blocks) that gives `lamp_level` (0..1; 0 where none is known): the light the
// engine spread, on faces by their turn to the flame, and close by the bright pool of the flame
// itself. Where the level is much less than the way straight to the lamp would leave, the light
// came round corners, and where the lamps about are on several sides their mean stands nearer
// than any of them: there it falls evenly. `soft` is for leaves, blades and the like, that
// take light from every side.
fn lamp_shade(level: f32, to_lamp: vec3<f32>, lamp_level: f32, normal: vec3<f32>, soft: bool) -> f32 {
    let spread = level / (2.5 - 1.5 * level) * mix(0.5, 1.25, level) * 1.4;
    if lamp_level <= 0.0 || level <= 0.0 {
        return spread * 0.8;
    }
    let away = max(length(to_lamp), 0.05);
    // Blocks the light has come, a level a block, and as many as it would straight.
    let come = max((lamp_level - level) * 15.0, 0.0);
    let straight = abs(to_lamp.x) + abs(to_lamp.y) + abs(to_lamp.z);
    let sure = smoothstep(0.35, 0.8, (straight + 1.0) / (come + 1.0));
    let cosine = dot(normal, to_lamp) / away;
    let turned = select(0.3 + select(0.12, 1.05, cosine > 0.0) * cosine, 0.85, soft);
    let near = max(away, 0.55 * come);
    let pool = LAMP_POOL * select(saturate(cosine * 1.1 + 0.12), 0.6, soft) / (1.0 + 0.8 * near * near);
    // Gone with the light itself, or the dark past its last block began at a line.
    return spread * mix(0.8, turned, sure) + pool * sure * smoothstep(0.4, 0.9, lamp_level) * smoothstep(0.0, 0.3, level);
}

// How much brighter than the spread light the pool right by a flame is.
const LAMP_POOL: f32 = 1.5;

// Mean density between heights `y0` and `y0 + dy` of air that is densest below `base`
// and thins by e every `height` above it.
fn layer_mean(y0: f32, dy: f32, base: f32, height: f32) -> f32 {
    let start = max(y0 - base, 0.0) / height;
    let end = max(y0 + dy - base, 0.0) / height;
    let rise = end - start;
    return select((exp(-start) - exp(-end)) / rise, exp(-0.5 * (start + end)), abs(rise) < 1e-3);
}

// Light taken out by clear-air haze between heights `y0` and `y0 + dy` over `distance`
// blocks. Density falls off exponentially above the haze base, so valleys and lowlands
// fade sooner than peaks.
fn haze_depth(a: Atmosphere, y0: f32, dy: f32, distance: f32) -> f32 {
    return a.haze.w * distance * layer_mean(y0, dy, a.haze_shape.x, a.haze_shape.y);
}

// Light taken out by the weather's fog likewise: it fills the air around and below the
// eye and thins above, so looking up through mist shows a pale sky, not a white one.
fn weather_fog_depth(a: Atmosphere, y0: f32, dy: f32, distance: f32) -> f32 {
    if a.fog.w <= 0.0 {
        return 0.0;
    }
    let depth = a.fog.w * distance * layer_mean(y0, dy, a.fog_shape.x, a.fog_shape.y);
    // Falling rain hides what is far as fog does, but what is near stands clear and dark in it:
    // it was one grey wash over trees twenty blocks off.
    return mix(depth, depth * depth / (depth + 0.5), saturate(a.cloud_shape.w * 1.5));
}

fn weather_fog_density(a: Atmosphere, y: f32) -> f32 {
    return a.fog.w * exp(-max(y - a.fog_shape.x, 0.0) / a.fog_shape.y);
}

// Light taken out by ground fog between heights `y0` and `y0 + dy` over `distance` blocks:
// it is densest below its top and thins by e every `mist.z` blocks above, so it lies in
// valleys and hollows but has no hard top and reaches thinly up the slopes.
fn mist_depth(a: Atmosphere, y0: f32, dy: f32, distance: f32) -> f32 {
    if a.mist.x <= 0.0 {
        return 0.0;
    }
    return a.mist.x * distance * layer_mean(y0, dy, a.mist.y, a.mist.z);
}

// Ground fog's light taken out along `direction` from `eye` between `near` and `far`.
fn mist_between(a: Atmosphere, eye: vec3<f32>, direction: vec3<f32>, near: f32, far: f32) -> f32 {
    let length = max(far - near, 0.0);
    return mist_depth(a, eye.y + direction.y * near, direction.y * length, length);
}

// All the light taken out along `offset` from `eye`: haze, ground fog (beyond the
// volumetric pass's reach) and the weather's fog.
fn optical_depth_dir(a: Atmosphere, eye: vec3<f32>, offset: vec3<f32>, distance: f32, direction: vec3<f32>) -> vec3<f32> {
    let mist = mist_between(a, eye, direction, min(a.mist.w, distance), distance);
    return vec3(haze_depth(a, eye.y, offset.y, distance), mist, weather_fog_depth(a, eye.y, offset.y, distance));
}

fn optical_depth(a: Atmosphere, eye: vec3<f32>, offset: vec3<f32>) -> vec3<f32> {
    let distance = length(offset);
    let direction = offset / max(distance, 1e-4);
    return optical_depth_dir(a, eye, offset, distance, direction);
}

// How strongly the air glows looking `cos_sun` away from the sun: the sky's halo, which
// distant haze shares so terrain fades into the sky around the sun exactly.
fn sun_glow(cos_sun: f32) -> f32 {
    let c = max(cos_sun, 0.0);
    if c <= 0.0 {
        return 0.0;
    }
    let c2 = c * c;
    let c6 = c2 * c2 * c2;
    let c12 = c6 * c6;
    let c24 = c12 * c12;
    let c48 = c24 * c24;
    return c48 * 0.35 + c6 * 0.1;
}

// The colour of distant haze looking along `direction`: the horizon, glowing around the
// sun as the sky does.
fn haze_color(a: Atmosphere, direction: vec3<f32>, to_sun: vec3<f32>) -> vec3<f32> {
    return a.haze.rgb * dusk_tint(a, direction) + dusk_glow(a, direction) + a.glow.rgb * sun_glow(dot(direction, to_sun));
}

struct Aerial {
    // How much of what lies behind shows through, per channel.
    transmittance: vec3<f32>,
    // Light the air adds on the way to the eye.
    light: vec3<f32>,
};

// How much fog hides the view looking along `direction` from `eye` to the far edge of the
// distant terrain: the weather's fog and ground fog, but not the clear-air haze, which the
// horizon's colour already is.
fn edge_fog(a: Atmosphere, eye: vec3<f32>, direction: vec3<f32>) -> f32 {
    let reach = a.haze_shape.w;
    let mist = mist_between(a, eye, direction, min(a.mist.w, reach), reach);
    return 1.0 - exp(-(mist + weather_fog_depth(a, eye.y, direction.y * reach, reach)));
}

// What lies beyond everything looking along `direction`: the horizon's haze glowing
// around the sun, behind whatever fog fills the view. Distant terrain fades into it and
// the sky shows it, so they meet seamlessly.
fn far_color(a: Atmosphere, eye: vec3<f32>, direction: vec3<f32>, to_sun: vec3<f32>) -> vec3<f32> {
    return mix(haze_color(a, direction, to_sun), a.fog.rgb, edge_fog(a, eye, direction));
}

// The air between `eye` and what lies `offset` from it, for what the volumetric pass
// draws over: sky light scattered by each medium takes its colour; ground fog within the
// pass's reach, and sunlight scattered within its reach, are left to that pass, which
// shapes the one and knows where shadows fall for the other. The far edge of the distant
// terrain fades completely into what lies beyond.
// `color` at `world` seen from `eye` through the air, `to_sun` the direction towards the sun
// (or moon): the terrain's `apply_fog` for a material, which reads the atmosphere from the
// shared buffer (atmosphere.rs, `SharedAtmosphere`) rather than the terrain's bind group.
fn fogged(a: Atmosphere, eye: vec3<f32>, world: vec3<f32>, to_sun: vec3<f32>, color: vec3<f32>) -> vec3<f32> {
    let air = aerial(a, eye, world - eye, to_sun);
    return color * air.transmittance + air.light;
}

fn aerial(a: Atmosphere, eye: vec3<f32>, offset: vec3<f32>, to_sun: vec3<f32>) -> Aerial {
    if a.water_light.w > 0.0 {
        return under_water(a, eye, offset);
    }
    let distance = max(length(offset), 1e-4);
    let direction = offset / distance;
    var out = air_along_dir(a, eye, offset, distance, direction, to_sun);
    let edge = smoothstep(a.haze_shape.z, a.haze_shape.w, distance);
    if edge > 0.0 {
        out.transmittance *= 1.0 - edge;
        out.light = mix(out.light, far_color(a, eye, direction, to_sun), edge);
    }
    return out;
}

// `aerial` without the far edge: the air in front of what lies beyond the terrain (the
// clouds).
fn air_along(a: Atmosphere, eye: vec3<f32>, offset: vec3<f32>, to_sun: vec3<f32>) -> Aerial {
    let distance = max(length(offset), 1e-4);
    let direction = offset / distance;
    return air_along_dir(a, eye, offset, distance, direction, to_sun);
}

fn air_along_dir(a: Atmosphere, eye: vec3<f32>, offset: vec3<f32>, distance: f32, direction: vec3<f32>, to_sun: vec3<f32>) -> Aerial {
    let depth = optical_depth_dir(a, eye, offset, distance, direction);
    let total = depth.x + depth.y + depth.z;
    let through = exp(-total);
    let sky_lit = ((a.haze.rgb * dusk_tint(a, direction) + dusk_glow(a, direction) * 0.55) * depth.x + a.fog.rgb * (depth.y + depth.z)) / max(total, 1e-6);
    // Scattered sunlight from beyond the volumetric pass's reach.
    var sunlit = 1.0 - through;
    if a.glow.w > 0.0 {
        // Within the pass's reach it lights all of the air itself; beyond, only the air past it.
        sunlit = 0.0;
        if distance > a.glow.w {
            let near = optical_depth_dir(a, eye, direction * a.glow.w, a.glow.w, direction);
            sunlit = exp(-(near.x + near.y + near.z)) - through;
        }
    }
    var out: Aerial;
    out.transmittance = vec3(through);
    out.light = sky_lit * (1.0 - through);
    if sunlit > 0.0 {
        out.light += a.glow.rgb * sun_glow(dot(direction, to_sun)) * sunlit;
    }
    return out;
}

// How much brighter water seen from inside it glows than light scattered once in it would
// make it: light scattered again and again, which a single scattering leaves out.
const UNDER_WATER_SCATTERING: f32 = 3.0;

// Light the water the eye is in scatters towards the eye along `distance` blocks of a ray
// that heads `direction_y` upwards from `depth` blocks below its surface. Light comes down
// from the surface, fading as the water takes it, so the ray, rising or sinking into
// brighter or darker water, gathers (single scattering, integrated exactly)
//   light · e^(-k·depth) · s / (k·g) · (1 - e^(-k·distance·g)), with g = 1 - direction_y,
// k the water's extinction and s its scattering.
fn water_glow(a: Atmosphere, depth: f32, direction_y: f32, distance: f32) -> vec3<f32> {
    let scattered = scattering(a.water.rgb, a.water_scales.y);
    let extinction = absorption(a.water.rgb, a.water_scales.x) + scattered;
    let g = max(1.0 - direction_y, 1e-3);
    let gathered = scattered / (extinction * g) * (1.0 - exp(-extinction * distance * g));
    return a.water_light.rgb * exp(-extinction * depth) * gathered * UNDER_WATER_SCATTERING;
}

// Under water, the water between `eye` and what lies `offset` from it, which takes the
// air's place: the view closes in as the water absorbs red first and blue last (see
// voxmar::water), and fills with the light it scatters (`water_glow`). What lies below the
// surface was lit through the water above it too. What lies above it is seen through the
// water only as far as the surface, whose own shading (water_surface.wgsl) adds nothing
// more.
fn under_water(a: Atmosphere, eye: vec3<f32>, offset: vec3<f32>) -> Aerial {
    let extinction = absorption(a.water.rgb, a.water_scales.x) + scattering(a.water.rgb, a.water_scales.y);
    let surface = a.water.w;
    let distance = max(length(offset), 1e-4);
    var wet = distance;
    var down = surface - (eye.y + offset.y);
    if down < 0.0 {
        wet *= saturate((surface - eye.y) / max(offset.y, 1e-4));
        down = 0.0;
    }
    var out: Aerial;
    out.transmittance = exp(-extinction * (wet + down));
    out.light = water_glow(a, max(surface - eye.y, 0.0), offset.y / distance, wet);
    return out;
}

// A colour of the spectrum, red (0) through yellow and green to violet (1), soft as a
// rainbow's are (each colour spread over its neighbours).
fn spectrum(t: f32) -> vec3<f32> {
    let h = saturate(t) * 0.8;
    let rgb = saturate(abs(fract(vec3(h, h + 2.0 / 3.0, h + 1.0 / 3.0)) * 6.0 - 3.0) - 1.0);
    return mix(vec3(dot(rgb, vec3(0.3, 0.5, 0.2))), rgb, 0.75);
}

// A band from `inner` to `outer` degrees with edges a degree soft, 0..1.
fn band(angle: f32, inner: f32, outer: f32) -> f32 {
    return smoothstep(inner - 0.6, inner + 0.4, angle) * (1.0 - smoothstep(outer - 0.4, outer + 0.6, angle));
}

// A rainbow, in the rain between the eye and what lies beyond (the volumetric pass draws
// it over the clouds and the far land): opposite the sun, the primary bow red outside at
// 42° to violet at 40.5°, and with a double rainbow (strength over 0.75) the secondary bow
// from 50° to 53.5°, its colours reversed and fainter. Light to add along `dir`.
fn rainbow(a: Atmosphere, dir: vec3<f32>) -> vec3<f32> {
    let angle = degrees(acos(clamp(dot(dir, -a.bow.xyz), -1.0, 1.0)));
    if a.bow.w <= 0.0 || angle > 56.0 {
        return vec3(0.0);
    }
    var light = spectrum((42.0 - angle) / 1.5) * band(angle, 40.5, 42.0) * 0.45 * a.bow.w;
    if a.bow.w > 0.75 {
        let double = smoothstep(0.75, 0.9, a.bow.w);
        light += spectrum((angle - 50.0) / 3.5) * band(angle, 50.0, 53.5) * 0.14 * a.bow.w * double;
    }
    return light;
}

// Blocks per unit of the low cloud's noise coordinates (render::CLOUD_UNIT), and the
// scale of its body and of the billows at its edges in those units.
const CLOUD_UNIT: f32 = 256.0;
const LAYER_SCALE: f32 = 1.75;
const CLOUD_DETAIL: f32 = 7.0;
// Size of the 3D puffs of the low cloud near the eye, in blocks.
const BILLOW_SIZE: f32 = 22.0;
// The low cloud does not lie at one height: its clouds float higher or lower in drifts
// about CLOUD_UNIT / LIFT_SCALE blocks across, by up to LIFT_SHARE of the layer's depth
// either way (a little for flat layers, a lot for heaped cloud), so they meet the hills at
// different heights.
const LIFT_SCALE: f32 = 0.35;
const LIFT_SHARE: f32 = 0.6;

// How far the low cloud's layer is raised (or, below 0, sunk) at `offset` (x, z) from the
// eye, in blocks, within `cloud_lift_range` either way.
fn cloud_lift(a: Atmosphere, offset: vec2<f32>) -> f32 {
    let at = (a.clouds.xy + offset / CLOUD_UNIT) * LIFT_SCALE + vec2(31.7, -12.3);
    return (value_noise(at) - 0.5) * 2.0 * cloud_lift_range(a);
}

// The most the low cloud's layer is raised or sunk anywhere, in blocks: its clouds lie
// between its base less this and its top plus this.
fn cloud_lift_range(a: Atmosphere) -> f32 {
    // A raining sky hangs at one height, or its lowest clouds would lie on the hills.
    return min(LIFT_SHARE * (a.cloud_shape.y - a.cloud_shape.x), mix(110.0, 22.0, saturate(a.cloud_shape.w * 3.0)));
}

// Height through the low cloud's layer (0 at its base, 1 at its top) of `p`, where the
// layer is raised by `lift` (`cloud_lift`).
fn cloud_height(a: Atmosphere, p: vec3<f32>, lift: f32) -> f32 {
    return (p.y - lift - a.cloud_shape.x) / (a.cloud_shape.y - a.cloud_shape.x);
}

// The low cloud's 2D body (clouds.wgsl) at `offset` (x, z) from the eye, before the
// layer's profile shapes it.
fn cloud_body_at(a: Atmosphere, offset: vec2<f32>) -> f32 {
    return cloud_body((a.clouds.xy + offset / CLOUD_UNIT) * LAYER_SCALE, a.cloud_shape.z);
}

#ifdef CLOUD_MAP
@group(2) @binding(8) var cloud_map: texture_2d<f32>;
@group(2) @binding(9) var cloud_map_sampler: sampler;
@group(2) @binding(10) var cloud_shade_map: texture_2d<f32>;
#endif

// `cloud_body_at`, from the cloud map where it reaches and the pipeline binds it.
fn cloud_field(a: Atmosphere, offset: vec2<f32>) -> f32 {
#ifdef CLOUD_MAP
    let uv = (offset - a.cloud_map.xy) / a.cloud_map.z;
    if a.cloud_map.w > 0.0 && all(uv > vec2(0.0)) && all(uv < vec2(1.0)) {
        return textureSampleLevel(cloud_map, cloud_map_sampler, uv, 0.0).r;
    }
#endif
    return cloud_body_at(a, offset);
}

// The low cloud's 2D shape at `offset` (x, z) from the eye and height `h` through its
// layer (0 at the base, 1 at the top), before billows: above 0 there is cloud. Its 2D
// noise sets where cloud is and how thick; within the layer flat cloud fills it from a
// little above the base nearly to the top, while heaped cloud rises in domes over a flat
// base, its thickest cores tallest.
fn cloud_core(a: Atmosphere, offset: vec2<f32>, h: f32) -> f32 {
    return cloud_core_of(a, cloud_field(a, offset), offset, h);
}

// `cloud_core`, for the cloud's 2D body there (`cloud_field`) already looked up.
fn cloud_core_of(a: Atmosphere, body: f32, offset: vec2<f32>, h: f32) -> f32 {
    let cover = a.clouds.z;
    let threshold = cloud_threshold(cover);
    var core = (body - threshold) / (1.0 - threshold);
    // Nothing the detail or billows add could reach cloud here.
    if core < -0.3 {
        return core;
    }
    let heaped = a.clouds.w;
    // 0 a little above the base, 1 at the top and the very bottom.
    let rise = select((h - 0.12) / 0.88, (0.12 - h) / 0.12, h < 0.12);
    let r2 = rise * rise;
    let r6 = r2 * r2 * r2;
    core -= mix(0.8 * r6, r2, heaped) * smoothstep(1.0, 0.85, cover);
    let edge_weight = 1.0 - saturate(core * 3.0);
    if edge_weight <= 0.0 {
        return core;
    }
    let at = a.clouds.xy + offset / CLOUD_UNIT;
    let detail = cloud_detail(at * CLOUD_DETAIL, a.cloud_shape.z) - 0.5;
    return core + (detail - 0.1) * mix(0.3, 0.4, heaped) * edge_weight;
}

// How sharply the low cloud's edge goes from clear to dense: `cloud_core` times this,
// clamped to 0..1, is its density.
fn cloud_edge(a: Atmosphere) -> f32 {
    return mix(5.0, 9.0, a.clouds.w);
}

// Blocks over which the low cloud's underside thickens from clear to its full density.
const CLOUD_BASE_SOFTNESS: f32 = 8.0;

// How dense the low cloud is at `p`, 0..1, its height within the layer and how deep in the cloud
// that is (above 0, heart deepest, its heads and creases showing), for the
// eye at `eye` (see `cloud_core`). `billows` (0..1, for samples near enough to show them)
// lets 3D puffs eat into its edges and tops, so heaped cloud is lumpy rather than smooth.
fn cloud_density_h(a: Atmosphere, p: vec3<f32>, eye: vec3<f32>, billows: f32) -> vec3<f32> {
    let range = cloud_lift_range(a);
    if a.clouds.z < 0.005 || p.y <= a.cloud_shape.x - range || p.y >= a.cloud_shape.y + range {
        return vec3(0.0);
    }
    let offset = p.xz - eye.xz;
    let h = cloud_height(a, p, cloud_lift(a, offset));
    if h <= 0.0 || h >= 1.0 {
        return vec3(0.0);
    }
    var core = cloud_core(a, offset, h);
    var depth = core;
    if billows > 0.0 && core > -0.35 {
        // Heads of cauliflower, big ones made of smaller, carried with the cloud and slowly
        // turning over: noise folded about its middle, which bulges between sharp creases.
        let at = a.clouds.xy + offset / CLOUD_UNIT;
        let q = vec3(at.x * CLOUD_UNIT, p.y * 1.15 + a.cloud_shape.z * 0.05, at.y * CLOUD_UNIT) / BILLOW_SIZE;
        let heads = 1.0 - abs(2.0 * value_noise3(q * 0.42 + 3.3) - 1.0);
        let puffs = 1.0 - abs(2.0 * value_noise3(q + 11.0) - 1.0);
        let knobs = 1.0 - abs(2.0 * value_noise3(q * 2.6 + 23.0) - 1.0);
        let lump = heads * 0.48 + puffs * 0.33 + knobs * 0.19;
        // They swell and eat its edges, tops most, and leave its heart and flat base alone.
        // Where there is hardly any cloud they only eat, or stray crumbs of it litter the sky.
        let swell = (lump - 0.64) * mix(0.55, 1.05, a.clouds.w) * mix(0.45, 1.15, h) * billows * (1.0 - saturate(core * 1.1));
        core += min(swell, max(swell, 0.0) * smoothstep(-0.3, 0.02, core));
        depth = core + (lump - 0.6) * 0.9 * billows;
    }
    // The underside thickens over its last few blocks rather than at once, so flying up
    // into a cloud is a gradual whiteout, not a wall (Mariano's playtest, 2026-10-06).
    let soft_base = smoothstep(0.0, CLOUD_BASE_SOFTNESS / max(a.cloud_shape.y - a.cloud_shape.x, 1.0), h);
    return vec3(saturate(core * cloud_edge(a)) * soft_base, h, depth);
}

fn cloud_density(a: Atmosphere, p: vec3<f32>, eye: vec3<f32>, billows: f32) -> f32 {
    return cloud_density_h(a, p, eye, billows).x;
}

// The low cloud through the middle of its layer at `offset` (x, z) from the eye, where
// shadows and reflections look it up: its density unclamped (0 and below is clear, 1 and
// above dense), for the shade map to keep its edges sharp between texels.
fn cloud_middle_at(a: Atmosphere, offset: vec2<f32>) -> f32 {
    return cloud_middle_of(a, cloud_field(a, offset), offset);
}

// `cloud_middle_at`, for the cloud's 2D body there already looked up.
fn cloud_middle_of(a: Atmosphere, body: f32, offset: vec2<f32>) -> f32 {
    if a.clouds.z < 0.005 {
        return 0.0;
    }
    return cloud_core_of(a, body, offset, 0.5) * cloud_edge(a);
}

// `cloud_middle_at`, from the shade map where it reaches and the pipeline binds it.
fn cloud_middle(a: Atmosphere, offset: vec2<f32>) -> f32 {
#ifdef CLOUD_MAP
    let uv = (offset - a.cloud_shade.xy) / a.cloud_shade.z;
    if a.cloud_shade.w > 0.0 && all(uv > vec2(0.0)) && all(uv < vec2(1.0)) {
        return textureSampleLevel(cloud_shade_map, cloud_map_sampler, uv, 0.0).r;
    }
#endif
    return cloud_middle_at(a, offset);
}

// Fraction of sunlight the low cloud lets through to `world` (with the eye at `eye`), from
// the cloud where the ray towards the sun `to_sun` crosses the middle of the layer.
fn cloud_light(a: Atmosphere, eye: vec3<f32>, world: vec3<f32>, to_sun: vec3<f32>) -> f32 {
    let middle = 0.5 * (a.cloud_shape.x + a.cloud_shape.y);
    if a.cloud_look.x <= 0.0 || a.clouds.z < 0.005 || to_sun.y < 0.02 || world.y >= middle {
        return 1.0;
    }
    let crossing = world.xz + to_sun.xz * ((middle - world.y) / to_sun.y);
    return 1.0 - a.cloud_look.x * smoothstep(0.0, 0.5, cloud_middle(a, crossing - eye.xz));
}

// How opaque the low cloud looks along `direction` (upwards) from `origin`, from one look
// where the ray crosses the middle of the layer (x), and how far away that is (y).
fn cloud_across(a: Atmosphere, eye: vec3<f32>, origin: vec3<f32>, direction: vec3<f32>) -> vec2<f32> {
    let middle = 0.5 * (a.cloud_shape.x + a.cloud_shape.y);
    if a.cloud_look.z <= 0.0 || direction.y <= 0.01 || origin.y >= middle {
        return vec2(0.0);
    }
    let along = (middle - origin.y) / direction.y;
    if along > a.cloud_look.w {
        return vec2(0.0);
    }
    let density = cloud_middle(a, origin.xz + direction.xz * along - eye.xz);
    return vec2(smoothstep(0.0, 0.35, density) * smoothstep(0.01, 0.08, direction.y), along);
}

// The share of a cloud's core over which its mirror image thickens, and how opaque that
// gets at most: waves smear what the sea mirrors.
const MIRRORED_EDGE: f32 = 0.6;
const MIRRORED_CLOUD: f32 = 0.7;

// The low cloud along `direction` (upwards) from `origin` (see `cloud_across`), for the sky
// in reflections: its base, lit by `sun` from above and by `sky`, seen through the air on
// the way, in premultiplied colour and opacity.
fn cloud_seen(a: Atmosphere, eye: vec3<f32>, origin: vec3<f32>, direction: vec3<f32>, to_sun: vec3<f32>, sun: vec3<f32>, sky: vec3<f32>) -> vec4<f32> {
    let middle = 0.5 * (a.cloud_shape.x + a.cloud_shape.y);
    if a.cloud_look.z <= 0.0 || a.clouds.z < 0.005 || direction.y <= 0.01 || origin.y >= middle {
        return vec4(0.0);
    }
    let along = (middle - origin.y) / direction.y;
    if along > a.cloud_look.w {
        return vec4(0.0);
    }
    let density = cloud_middle(a, origin.xz + direction.xz * along - eye.xz);
    if density <= 0.0 {
        return vec4(0.0);
    }
    // A mirrored cloud is the whole layer's depth seen through its base, so its edge
    // thickens slowly rather than at the base's sharp outline (which mirrored as hard pale
    // stains across the sea), and it fades out well before the farthest cloud: far off,
    // where the mirrored ray grazes the layer, every gap closes and the sea filled with
    // flat white patches unlike any cloud overhead.
    // The core before `cloud_edge` sharpens it into the sky's outline, 0..1.
    let core = density / cloud_edge(a);
    let alpha = smoothstep(0.0, MIRRORED_EDGE, core) * smoothstep(0.01, 0.08, direction.y)
        * (1.0 - smoothstep(0.1, 0.5, along / max(a.cloud_look.w, 1.0))) * MIRRORED_CLOUD;
    if alpha <= 0.0 {
        return vec4(0.0);
    }
    // Lit as the sky draws a cloud's sunlit sides and underside together: brighter than the
    // shaded underside alone, which mirrored grey-brown against blue water.
    let white = vec3(dot(sun, vec3(0.2126, 0.7152, 0.0722)));
    let lit = (mix(sun, white, 0.5) * 0.8 + sky * 0.9) * (1.0 - 0.5 * a.cloud_shape.w);
    let air = air_along_dir(a, origin, direction * along, along, direction, to_sun);
    return vec4((lit * air.transmittance + air.light) * alpha, alpha);
}
