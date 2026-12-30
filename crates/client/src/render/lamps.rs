//! The colour of the light blocks give (`light_color` in blocks.ron): the light engine spreads
//! one level of light, whatever gave it, and the terrain's shaders draw it as a flame's warm
//! gold. Around the camera, the lamps the mesher found (`ChunkMesh::lamps`) are splatted into
//! a coarse box of colours, a few blocks a cell, and the shaders take the hue of block light
//! from it (lighting.wgsl, `lamp_light`), so a grove of glowcaps lies in teal light and a
//! crystal cave in violet while its walls still stop the light where they stand. Where only
//! flames burn, nothing is made or read.

use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::{Extent3d, TexelCopyBufferLayout, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderSystems};
use std::sync::Arc;
use voxmar_engine::block::BlockRegistry;
use voxmar_engine::coords::CHUNK_SIZE;

use crate::world::ClientWorld;

/// The box's cells along x, y and z, and a cell's side in blocks.
const CELLS: UVec3 = UVec3::new(48, 32, 48);
const CELL: i32 = 3;
/// How far the camera moves before the box follows it, in blocks.
const FOLLOW: i32 = 12;
/// Seconds between two makings of it, however often lamps change.
const EVERY: f32 = 0.25;
/// The most lamps splatted, the nearest first.
const MOST: usize = 768;

pub struct LampPlugin;

impl Plugin for LampPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lamps>().add_plugins(ExtractResourcePlugin::<Lamps>::default()).add_systems(Update, gather);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(Render, upload.in_set(RenderSystems::PrepareResources));
    }
}

/// The box of colours, from its corner in the world: linear RGB times how much of the light
/// there is coloured, and that share.
#[derive(Resource, ExtractResource, Clone, Default)]
pub struct Lamps {
    corner: IVec3,
    /// None while no lamp near gives coloured light.
    colours: Option<Arc<Vec<[u8; 4]>>>,
    version: u64,
    /// The lamps' changes and the camera's place it was made for.
    made_of: Option<(u64, IVec3)>,
    since: f32,
}

impl Lamps {
    /// For `Atmosphere::lamps`.
    pub fn place(&self) -> Vec4 {
        if self.colours.is_some() { self.corner.as_vec3().extend(CELL as f32) } else { Vec4::ZERO }
    }
}

/// A lamp: where, its level and its light's colour, none for a flame's.
struct Lamp {
    at: Vec3,
    level: f32,
    colour: Option<Vec3>,
}

fn gather(time: Res<Time>, world: Res<ClientWorld>, camera: Query<&GlobalTransform, With<Camera3d>>, mut lamps: ResMut<Lamps>) {
    let Ok(camera) = camera.single() else { return };
    let eye = camera.translation().floor().as_ivec3();
    let place = eye.div_euclid(IVec3::splat(FOLLOW));
    let bypassed = lamps.bypass_change_detection();
    bypassed.since += time.delta_secs();
    if bypassed.made_of == Some((world.lamps_changes, place)) || bypassed.since < EVERY {
        return;
    }
    bypassed.since = 0.0;
    bypassed.made_of = Some((world.lamps_changes, place));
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
    if near.iter().all(|lamp| lamp.colour.is_none()) {
        if lamps.colours.is_some() {
            lamps.colours = None;
        }
        return;
    }
    if near.len() > MOST {
        let eye = eye.as_vec3();
        near.select_nth_unstable_by(MOST, |a, b| a.at.distance_squared(eye).total_cmp(&b.at.distance_squared(eye)));
        near.truncate(MOST);
    }
    lamps.corner = corner;
    lamps.colours = Some(Arc::new(splat(&near, corner)));
    lamps.version += 1;
}

fn lamp(registry: &BlockRegistry, at: IVec3, block: voxmar_engine::block::BlockId) -> Lamp {
    let colour = registry.def(block).light_color.map(|[r, g, b]| {
        let linear = Color::srgb_u8(r, g, b).to_linear().to_vec3();
        // Of a flame's brightness, whatever its hue.
        linear / linear.max_element().max(1e-3)
    });
    Lamp { at: at.as_vec3() + 0.5, level: registry.info(block).emission as f32, colour }
}

/// Each cell's colour: the mean of the coloured lamps that reach it, by the light each gives
/// there, premultiplied by their share of all the light there.
fn splat(lamps: &[Lamp], corner: IVec3) -> Vec<[u8; 4]> {
    let cells = CELLS.as_ivec3();
    // The coloured light, with its amount in w, and all of it.
    let mut sums = vec![(Vec4::ZERO, 0.0f32); (CELLS.x * CELLS.y * CELLS.z) as usize];
    for lamp in lamps {
        let from = (lamp.at - corner.as_vec3()) / CELL as f32;
        // A cell past where the light ends, so the filter never mixes in a cell of none.
        let end = lamp.level + CELL as f32 * 1.5;
        let reach = end / CELL as f32;
        let (low, high) = ((from - reach).floor().as_ivec3().max(IVec3::ZERO), (from + reach).ceil().as_ivec3().min(cells));
        for z in low.z..high.z {
            for y in low.y..high.y {
                for x in low.x..high.x {
                    let away = (IVec3::new(x, y, z).as_vec3() + 0.5 - from).length() * CELL as f32;
                    let weight = ((end - away).max(0.0) / 15.0).powi(3);
                    let (coloured, all) = &mut sums[((z * cells.y + y) * cells.x + x) as usize];
                    *coloured += lamp.colour.map_or(Vec4::ZERO, |colour| colour.extend(1.0)) * weight;
                    *all += weight;
                }
            }
        }
    }
    let pack = |(coloured, all): (Vec4, f32)| if all > 0.0 { (coloured / all).to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8) } else { [0; 4] };
    sums.into_iter().map(pack).collect()
}

/// The box on the GPU, made with the cloud maps, which every pipeline that lights binds.
#[derive(Resource)]
pub struct LampTexture(pub Texture);

pub fn texture(device: &RenderDevice) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("lamp_colours"),
        size: extent(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn extent() -> Extent3d {
    Extent3d { width: CELLS.x, height: CELLS.y, depth_or_array_layers: CELLS.z }
}

fn upload(lamps: Option<Res<Lamps>>, texture: Option<Res<LampTexture>>, queue: Res<RenderQueue>, mut last: Local<u64>) {
    let (Some(lamps), Some(texture)) = (lamps, texture) else { return };
    let Some(colours) = lamps.colours.as_ref().filter(|_| lamps.version != *last) else { return };
    *last = lamps.version;
    let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(CELLS.x * 4), rows_per_image: Some(CELLS.y) };
    queue.write_texture(texture.0.as_image_copy(), bytemuck::cast_slice(colours), layout, extent());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Near a violet crystal the light is violet, near a torch a flame's, and beyond both none.
    #[test]
    fn light_takes_the_colour_of_the_lamp_near_it() {
        let violet = Vec3::new(0.6, 0.3, 1.0);
        let lamps = [
            Lamp { at: Vec3::new(20.5, 20.5, 20.5), level: 12.0, colour: Some(violet) },
            Lamp { at: Vec3::new(60.5, 20.5, 20.5), level: 14.0, colour: None },
        ];
        let colours = splat(&lamps, IVec3::ZERO);
        let at = |x: i32| {
            let cell = IVec3::new(x, 20, 20) / CELL;
            colours[((cell.z * CELLS.y as i32 + cell.y) * CELLS.x as i32 + cell.x) as usize]
        };
        let [r, g, b, a] = at(20);
        assert!(b > r && r > g && a == 255, "{:?}", at(20));
        assert_eq!(at(60)[3], 0);
        assert_eq!(at(100), [0; 4]);
    }
}
