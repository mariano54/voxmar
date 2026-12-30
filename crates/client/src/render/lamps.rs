//! The lamps around: the colour of the light blocks give (`light_color` in blocks.ron) and
//! where it comes from. The light engine spreads one level of light, whatever gave it and from
//! wherever; drawn as that alone, stone by a torch is evenly bright on every side. Around the
//! camera, the lamps the mesher found (`ChunkMesh::lamps`) are splatted into two coarse boxes,
//! a few blocks a cell: one of their light's hue and one of where the lamp that lights each
//! place stands, from the cell's middle, and its level. Blended between cells, that offset is
//! exact for a single lamp, so the shaders (atmosphere.wgsl, `lamp_shade`; lighting.wgsl,
//! `lamp_light`) shade every face by its turn to the flame and brighten the pool about it, a
//! grove of glowcaps lies in teal light, and the engine's level still stops it all at walls.
//! What moves, creatures and people, asks `Lamps::around` where it stands instead.

use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::{Extent3d, TexelCopyBufferLayout, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use half::f16;
use std::sync::Arc;
use voxmar_engine::block::BlockRegistry;
use voxmar_engine::coords::CHUNK_SIZE;

use crate::world::ClientWorld;

/// The boxes' cells along x, y and z, and a cell's side in blocks.
const CELLS: UVec3 = UVec3::new(48, 32, 48);
const CELL: i32 = 3;
/// How far the camera moves before the boxes follow it, in blocks.
const FOLLOW: i32 = 12;
/// Seconds between two makings of them, however often lamps change.
const EVERY: f32 = 0.1;
/// The most lamps splatted, the nearest first.
const MOST: usize = 768;

pub struct LampPlugin;

impl Plugin for LampPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lamps>().init_resource::<Making>().add_plugins(ExtractResourcePlugin::<Lamps>::default()).add_systems(Update, gather);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(Render, upload.in_set(RenderSystems::PrepareResources));
    }
}

/// The lamps around the camera and the boxes made of them; none while there is no lamp near.
#[derive(Resource, ExtractResource, Clone, Default)]
pub struct Lamps(Option<Arc<Boxes>>);

#[derive(Default)]
struct Boxes {
    version: u64,
    corner: IVec3,
    lamps: Vec<Lamp>,
    /// Linear RGB times how much of the light there is coloured, and that share.
    hues: Vec<[u8; 4]>,
    /// Where the lamp stands from the cell's middle, in blocks, and its level over 15.
    places: Vec<[f16; 4]>,
}

impl Lamps {
    /// For `Atmosphere::lamps`.
    pub fn place(&self) -> Vec4 {
        self.0.as_ref().map_or(Vec4::ZERO, |boxes| boxes.corner.as_vec3().extend(CELL as f32))
    }

    /// Where the lamp that lights a body at `at` stands, its level over 15 in w (0 for none),
    /// and the hue of its light, linear, times the share of it that is coloured, and that share:
    /// shaders that bind the boxes look them up for every point instead. In steps too fine to
    /// see, so a body walking about does not have its material written every frame.
    pub fn around(&self, at: Vec3) -> (Vec4, Vec4) {
        let mut sum = Sum::default();
        for lamp in self.0.iter().flat_map(|boxes| &boxes.lamps) {
            sum.add(lamp, at);
        }
        let (hue, place) = sum.mean();
        if place.w <= 0.0 {
            return (Vec4::ZERO, Vec4::ZERO);
        }
        let step = |v: Vec4, steps: f32| (v * steps).round() / steps;
        (step(place + at.extend(0.0), 8.0).truncate().extend(place.w), step(hue, 32.0))
    }
}

/// A lamp: where, its level and its light's colour, none for a flame's.
#[derive(Clone)]
struct Lamp {
    at: Vec3,
    level: f32,
    colour: Option<Vec3>,
}

/// The light several lamps give a place.
#[derive(Clone, Copy, Default)]
struct Sum {
    /// The coloured light, its amount in w, and all of it.
    coloured: Vec4,
    all: f32,
    /// Where they stand from it and their levels, the nearest counting by far the most.
    places: Vec4,
    near: f32,
}

impl Sum {
    fn add(&mut self, lamp: &Lamp, at: Vec3) {
        let offset = lamp.at - at;
        // A cell past where the light ends, so the filter never mixes in a cell of none.
        let light = (lamp.level + CELL as f32 * 1.5 - offset.length()).max(0.0) / 15.0;
        if light <= 0.0 {
            return;
        }
        let weight = light * light * light;
        self.coloured += lamp.colour.map_or(Vec4::ZERO, |colour| colour.extend(1.0)) * weight;
        self.all += weight;
        let weight = weight * weight * weight;
        self.places += offset.extend(lamp.level / 15.0) * weight;
        self.near += weight;
    }

    /// The hue and the place.
    fn mean(&self) -> (Vec4, Vec4) {
        if self.all > 0.0 && self.near > 0.0 { (self.coloured / self.all, self.places / self.near) } else { (Vec4::ZERO, Vec4::ZERO) }
    }
}

/// The boxes being made on another thread, and what the last were made of.
#[derive(Resource, Default)]
struct Making {
    task: Option<Task<Option<Boxes>>>,
    /// The lamps' changes and the camera's place.
    of: Option<(u64, IVec3)>,
    since: f32,
    version: u64,
}

fn gather(time: Res<Time>, world: Res<ClientWorld>, camera: Query<&GlobalTransform, With<Camera3d>>, mut making: ResMut<Making>, mut lamps: ResMut<Lamps>) {
    making.since += time.delta_secs();
    if let Some(task) = &mut making.task {
        let Some(made) = block_on(poll_once(task)) else { return };
        making.task = None;
        if made.is_some() || lamps.0.is_some() {
            lamps.0 = made.map(Arc::new);
        }
    }
    let Ok(camera) = camera.single() else { return };
    let eye = camera.translation().floor().as_ivec3();
    let place = eye.div_euclid(IVec3::splat(FOLLOW));
    if making.of == Some((world.lamps_changes, place)) || making.since < EVERY {
        return;
    }
    making.since = 0.0;
    making.of = Some((world.lamps_changes, place));
    making.version += 1;
    let version = making.version;
    let corner = place * FOLLOW + FOLLOW / 2 - CELLS.as_ivec3() * CELL / 2;
    let end = corner + CELLS.as_ivec3() * CELL;
    let mut near = Vec::new();
    for (chunk, found) in &world.lamps {
        let origin = chunk.0 * CHUNK_SIZE;
        if (origin + CHUNK_SIZE).cmple(corner).any() || origin.cmpge(end).any() {
            continue;
        }
        near.extend(found.iter().map(|&(at, block)| lamp(&world.registry, origin + at, block)));
    }
    making.task = Some(AsyncComputeTaskPool::get().spawn(async move {
        if near.is_empty() {
            return None;
        }
        let eye = eye.as_vec3();
        if near.len() > MOST {
            near.select_nth_unstable_by(MOST, |a, b| a.at.distance_squared(eye).total_cmp(&b.at.distance_squared(eye)));
            near.truncate(MOST);
        }
        let (hues, places) = splat(&near, corner);
        Some(Boxes { version, corner, lamps: near, hues, places })
    }));
}

fn lamp(registry: &BlockRegistry, at: IVec3, block: voxmar_engine::block::BlockId) -> Lamp {
    let colour = registry.def(block).light_color.map(|[r, g, b]| {
        let linear = Color::srgb_u8(r, g, b).to_linear().to_vec3();
        // Of a flame's brightness, whatever its hue.
        linear / linear.max_element().max(1e-3)
    });
    Lamp { at: at.as_vec3() + 0.5, level: registry.info(block).emission as f32, colour }
}

/// Every cell's hue and place, by the lamps that reach its middle.
fn splat(lamps: &[Lamp], corner: IVec3) -> (Vec<[u8; 4]>, Vec<[f16; 4]>) {
    let cells = CELLS.as_ivec3();
    let mut sums = vec![Sum::default(); (CELLS.x * CELLS.y * CELLS.z) as usize];
    for lamp in lamps {
        let from = (lamp.at - corner.as_vec3()) / CELL as f32;
        let reach = lamp.level / CELL as f32 + 1.5;
        let (low, high) = ((from - reach).floor().as_ivec3().max(IVec3::ZERO), (from + reach).ceil().as_ivec3().min(cells));
        for z in low.z..high.z {
            for y in low.y..high.y {
                for x in low.x..high.x {
                    let middle = corner.as_vec3() + (IVec3::new(x, y, z).as_vec3() + 0.5) * CELL as f32;
                    sums[((z * cells.y + y) * cells.x + x) as usize].add(lamp, middle);
                }
            }
        }
    }
    sums.iter()
        .map(|sum| {
            let (hue, place) = sum.mean();
            (hue.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8), place.to_array().map(f16::from_f32))
        })
        .unzip()
}

/// The boxes on the GPU, made with the cloud maps, which every pipeline that lights binds.
#[derive(Resource)]
pub struct LampTextures {
    pub hues: Texture,
    pub places: Texture,
}

impl LampTextures {
    pub fn new(device: &RenderDevice) -> Self {
        let texture = |label, format| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: extent(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D3,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        Self { hues: texture("lamp_hues", TextureFormat::Rgba8Unorm), places: texture("lamp_places", TextureFormat::Rgba16Float) }
    }
}

fn extent() -> Extent3d {
    Extent3d { width: CELLS.x, height: CELLS.y, depth_or_array_layers: CELLS.z }
}

fn upload(lamps: Option<Res<Lamps>>, textures: Option<Res<LampTextures>>, queue: Res<RenderQueue>, mut last: Local<u64>) {
    let (Some(lamps), Some(textures)) = (lamps, textures) else { return };
    let Some(boxes) = lamps.0.as_ref().filter(|boxes| boxes.version != *last) else { return };
    *last = boxes.version;
    let write = |texture: &Texture, bytes: &[u8]| {
        let row = bytes.len() as u32 / (CELLS.y * CELLS.z);
        queue.write_texture(texture.as_image_copy(), bytes, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(CELLS.y) }, extent());
    };
    write(&textures.hues, bytemuck::cast_slice(&boxes.hues));
    // The half floats as the GPU reads them.
    let places: Vec<[u16; 4]> = boxes.places.iter().map(|place| place.map(f16::to_bits)).collect();
    write(&textures.places, bytemuck::cast_slice(&places));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamps() -> [Lamp; 2] {
        [
            Lamp { at: Vec3::new(20.5, 20.5, 20.5), level: 12.0, colour: Some(Vec3::new(0.6, 0.3, 1.0)) },
            Lamp { at: Vec3::new(60.5, 20.5, 20.5), level: 14.0, colour: None },
        ]
    }

    /// Near a violet crystal the light is violet, near a torch a flame's, and beyond both none.
    #[test]
    fn light_takes_the_colour_of_the_lamp_near_it() {
        let (hues, _) = splat(&lamps(), IVec3::ZERO);
        let at = |x: i32| {
            let cell = IVec3::new(x, 20, 20) / CELL;
            hues[((cell.z * CELLS.y as i32 + cell.y) * CELLS.x as i32 + cell.x) as usize]
        };
        let [r, g, b, a] = at(20);
        assert!(b > r && r > g && a == 255, "{:?}", at(20));
        assert_eq!(at(60)[3], 0);
        assert_eq!(at(100), [0; 4]);
    }

    /// Between cells the blend of their offsets to a lamp is the point's own, so light is
    /// shaded from exactly where the flame is; and a body asks for its hue.
    #[test]
    fn every_place_knows_where_its_lamp_stands() {
        let lamps = lamps();
        let (_, places) = splat(&lamps, IVec3::ZERO);
        let cell = |c: IVec3| Vec4::from_array(places[((c.z * CELLS.y as i32 + c.y) * CELLS.x as i32 + c.x) as usize].map(f16::to_f32));
        let point = Vec3::new(23.2, 19.9, 18.4);
        let at = point / CELL as f32 - 0.5;
        let (low, part) = (at.floor().as_ivec3(), at - at.floor());
        let mut blended = Vec4::ZERO;
        for corner in 0..8 {
            let o = IVec3::new(corner & 1, corner >> 1 & 1, corner >> 2 & 1);
            let share = o.as_vec3() * part + (1.0 - o.as_vec3()) * (1.0 - part);
            blended += cell(low + o) * share.element_product();
        }
        assert!((point + blended.truncate()).distance(lamps[0].at) < 0.05, "{blended}");
        assert!((blended.w - 0.8).abs() < 0.01);
        let near = Lamps(Some(Arc::new(Boxes { lamps: lamps.to_vec(), ..default() })));
        let (place, hue) = near.around(point);
        assert!(place.truncate().distance(lamps[0].at) < 0.11 && hue.w > 0.99, "{place} {hue}");
        assert_eq!(near.around(Vec3::new(20.0, 90.0, 20.0)), (Vec4::ZERO, Vec4::ZERO));
    }
}
