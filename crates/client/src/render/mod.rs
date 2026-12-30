//! GPU side of the voxel world: terrain material, texture arrays, camera, sun and sky.
//!
//! Time of day drives a real directional light (with cascaded shadow maps), the camera's
//! ambient light and the atmosphere uniform (haze, fog, shadow filtering; see
//! `atmosphere`). Shaders read those from the view bind group and that one buffer, so the
//! day/night cycle never modifies material assets (which would respecialise every chunk).

use std::sync::Arc;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::{CameraMainTextureUsages, Hdr};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::SRes;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::cluster::ClusterConfig;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, ShadowFilteringMethod};
use bevy::math::DVec2;
use bevy::mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef};
use bevy::pbr::{DistanceFog, FogFalloff, MaterialPipeline, MaterialPipelineKey};
use bevy::render::batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport};
use bevy::render::extract_component::ExtractComponent;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems, init_gpu_resource};
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::uniform_buffer;
use bevy::render::render_resource::{
    AsBindGroup, AsBindGroupError, BindGroupLayout, BindGroupLayoutEntries, BindGroupLayoutEntry, BindingResources, Buffer,
    BufferDescriptor, BufferUsages, Extent3d, OwnedBindingResource, RenderPipelineDescriptor, ShaderStages, ShaderType,
    SpecializedMeshPipelineError, TextureDataOrder, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    TextureViewDimension, UnpreparedBindGroup, VertexFormat, encase,
};
use bevy::shader::{ShaderRef, load_shader_library};
use serde::{Deserialize, Serialize};
use voxmar_engine::block::Tint;
use voxmar_protocol::{TICKS_PER_DAY, Weather};

use crate::block_layers::BlockLayers;
use crate::textures::Rgba;
use crate::weather::atmosphere::ClientAtmosphere;
use crate::weather::{ClientWeather, DRIFT_WRAP};

pub mod atmosphere;
pub mod bolts;
pub mod cloud_map;
pub mod cracks;
pub mod day_light;
pub mod driver;
pub mod exposure;
pub mod frame_timing;
pub mod gpu_clock;
pub mod in_flight;
pub mod items;
pub mod lamps;
pub mod lod;
pub mod marks;
pub mod models;
pub mod night;
pub mod night_light;
pub mod pack;
pub mod particles;
pub mod post;
pub mod scale;
pub mod shader_files;
#[cfg(test)]
mod shader_check;
pub mod precipitation;
pub mod resolve;
pub mod terrain;
pub mod trails;
pub mod volumetric;
pub mod warm;
pub mod water;
pub mod wind;
pub(crate) mod work;

pub const ATTRIBUTE_VOXEL: MeshVertexAttribute = MeshVertexAttribute::new("Voxel", 0x766f_786d, VertexFormat::Uint32x2);
pub const ATTRIBUTE_LOD: MeshVertexAttribute = MeshVertexAttribute::new("Lod", 0x6c6f_6433, VertexFormat::Uint32x4);

const VOXEL_SHADER: &str = "embedded://voxmar/render/voxel.wgsl";
const DISTANT_SHADER: &str = "embedded://voxmar/render/lod.wgsl";
const GRASS_SHADER: &str = "embedded://voxmar/render/grass.wgsl";

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "lighting.wgsl");
        load_shader_library!(app, "wind.wgsl");
        load_shader_library!(app, "view_model.wgsl");
        embedded_asset!(app, "voxel.wgsl");
        embedded_asset!(app, "lod.wgsl");
        embedded_asset!(app, "grass.wgsl");
        embedded_asset!(app, "terrain/compact.wgsl");
        embedded_asset!(app, "sky.wgsl");
        embedded_asset!(app, "display.wgsl");
        app.add_plugins((
            atmosphere::AtmospherePlugin,
            terrain::TerrainPlugin,
            water::WaterPlugin,
            wind::WindPlugin,
            MaterialPlugin::<SkyMaterial>::default(),
            post::PostPlugin,
            scale::ScalePlugin,
            lod::LodPlugin,
            precipitation::PrecipitationPlugin,
            particles::ParticlePlugin,
            items::ItemPlugin,
            cracks::CrackPlugin,
            volumetric::VolumetricPlugin,
            cloud_map::CloudMapPlugin,
            (bolts::BoltPlugin, lamps::LampPlugin),
        ))
            .add_plugins((ExtractResourcePlugin::<SkyState>::default(), models::ModelPlugin, trails::TrailPlugin, marks::MarkPlugin, warm::WarmPlugin, resolve::ResolvePlugin, frame_timing::FrameTimingPlugin, gpu_clock::GpuClockPlugin, exposure::ExposurePlugin))
            .insert_resource(DirectionalLightShadowMap { size: ShadowQuality::default().map_size() })
            .init_resource::<DayCycle>()
            .init_resource::<SkyState>()
            .init_resource::<SceneLight>()
            .init_resource::<day_light::DayLight>()
            .init_resource::<night_light::NightLight>()
            .init_resource::<Quality>()
            .init_resource::<pack::ActivePack>()
            .add_systems(Startup, cluster_lights_on_the_cpu)
            .add_systems(Update, (pack::apply_pack, apply_quality.run_if(resource_changed::<Quality>)))
            .add_systems(PostUpdate, update_environment.before(TransformSystems::Propagate));
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .add_systems(RenderStartup, (batch_on_the_cpu.after(init_gpu_resource::<GpuPreprocessingSupport>), create_sky_buffers))
                .add_systems(Render, write_sky_buffers.in_set(RenderSystems::PrepareResources));
        }
    }
}

/// Our few Bevy meshes are batched on the CPU (see `main`), so views batch without GPU
/// preprocessing too. Otherwise Bevy files opaque meshes for indirect draws that only its
/// GPU instance builder fills, and the sky, our one opaque Bevy mesh, never draws.
fn batch_on_the_cpu(mut support: ResMut<GpuPreprocessingSupport>) {
    support.max_supported_mode = GpuPreprocessingMode::None;
}

/// Bevy sorts point and spot lights into clusters of the view on the GPU, in five render
/// passes a frame, and every pass costs about 0.2 ms of frame time on Metal however little
/// it does (see docs/rendering.md). We have no such lights, so the CPU does it for free.
fn cluster_lights_on_the_cpu(mut settings: ResMut<bevy::light::cluster::GlobalClusterSettings>) {
    settings.gpu_clustering = None;
}

/// Terrain is drawn in four passes (see `terrain`).
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TerrainPass {
    Opaque,
    /// Alpha-tested faces: leaves, glass, plants.
    Cutout,
    /// Cut-out, double-sided faces between two leaves, which cast no shadow.
    Inner,
    Translucent,
    /// Leafy sprigs sticking out of crowns, drawn only near the camera.
    Fringe,
}

/// The layer the sun sees and the eye does not, for meshes that only cast the shadow of what
/// is drawn some other way (a falling tree's blocks, `timber`).
pub const SHADOW_ONLY: usize = 1;

/// How sun shadows are drawn: none, one sharp tap, or soft with a penumbra that widens
/// with distance from the caster (more taps, a longer reach, at higher quality).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShadowQuality {
    Off,
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl ShadowQuality {
    pub const ALL: [ShadowQuality; 5] =
        [ShadowQuality::Off, ShadowQuality::Low, ShadowQuality::Medium, ShadowQuality::High, ShadowQuality::Ultra];

    /// The key of its name in the settings (see `lang`).
    pub fn key(self) -> &'static str {
        match self {
            ShadowQuality::Off => "settings.value.off",
            ShadowQuality::Low => "settings.value.low",
            ShadowQuality::Medium => "settings.value.medium",
            ShadowQuality::High => "settings.value.high",
            ShadowQuality::Ultra => "settings.value.ultra",
        }
    }

    /// Filter taps per shadow lookup (see shadows.wgsl): 0 none, 1 a single hard tap.
    pub fn taps(self) -> u32 {
        match self {
            ShadowQuality::Off => 0,
            ShadowQuality::Low => 1,
            ShadowQuality::Medium => 8,
            ShadowQuality::High | ShadowQuality::Ultra => 16,
        }
    }

    /// Texels across each cascade's map. Ultra's 4096 sharpens shadows from about 30 blocks
    /// out, where 2048 shows steps along a shadow's edge, for about 1.8 ms a frame at the
    /// player's settings (Low Power Mode, a busy machine) and 268 MB of shadow maps.
    fn map_size(self) -> usize {
        match self {
            ShadowQuality::Low => 1024,
            ShadowQuality::Ultra => 4096,
            _ => 2048,
        }
    }

    /// The cascades: how many, how far the first reaches and how far shadows reach, in
    /// blocks. A short first cascade keeps texels small where shadows are seen up close.
    fn cascades(self) -> CascadeShadowConfig {
        let (num_cascades, first_cascade_far_bound, maximum_distance) = match self {
            ShadowQuality::Off | ShadowQuality::Low => (2, 16.0, 96.0),
            ShadowQuality::Medium => (3, 12.0, 160.0),
            ShadowQuality::High | ShadowQuality::Ultra => (4, 12.0, 200.0),
        };
        CascadeShadowConfigBuilder { num_cascades, first_cascade_far_bound, maximum_distance, ..default() }.build()
    }
}

/// The quality settings the renderer follows (the player's, from settings.rs).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    pub shadows: ShadowQuality,
    pub volumetric_light: bool,
}

impl Default for Quality {
    fn default() -> Self {
        Self { shadows: ShadowQuality::default(), volumetric_light: true }
    }
}

/// Applies the shadow quality to the sun's shadow maps.
fn apply_quality(quality: Res<Quality>, mut map: ResMut<DirectionalLightShadowMap>, mut sun: Query<(&mut DirectionalLight, &mut CascadeShadowConfig), With<Sun>>) {
    let shadows = quality.shadows;
    if map.size != shadows.map_size() {
        map.size = shadows.map_size();
    }
    for (mut light, mut cascades) in &mut sun {
        light.shadow_maps_enabled = shadows != ShadowQuality::Off;
        *cascades = shadows.cascades();
    }
}

/// Maps the HDR image to the screen in place of a tonemapper (see `post.rs` and
/// `display.wgsl`): colours
/// up to 0.8 pass through unchanged, so blocks keep their texture colours in daylight as in
/// Minecraft, and brighter ones (the sun, glints, light sources) roll off to white. The
/// shader pack's colour grading is applied first.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, PartialEq)]
pub struct DisplayTransform {
    /// Scales the image before the curve.
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub warmth: f32,
}

impl Default for DisplayTransform {
    fn default() -> Self {
        Self::from(&pack::ShaderPack::default())
    }
}

impl From<&pack::ShaderPack> for DisplayTransform {
    fn from(pack: &pack::ShaderPack) -> Self {
        Self {
            exposure: pack.exposure,
            contrast: pack.contrast,
            saturation: pack.saturation,
            vibrance: pack.vibrance,
            warmth: pack.warmth,
        }
    }
}


#[derive(ShaderType, Clone, Copy, Default, Debug, PartialEq)]
pub struct SkyParams {
    pub zenith: Vec4,
    pub horizon: Vec4,
    pub sun: Vec4,
    /// x: seconds of game time, y: low cloud cover, z: how heaped it is, w: cirrus.
    pub clouds: Vec4,
    /// x: fraction of the day, which turns the night sky with the sun; y: days elapsed
    /// (wrapped every 1000 days), for the planets and comets; z: fraction of the year,
    /// which turns the stars against the sun (see `night`).
    pub stars: Vec4,
    /// xyz: direction towards the moon, w: how much of it is lit, 0 (new) to 1 (full).
    pub moon: Vec4,
    /// xy: the cloud layer's offset over the camera in cloud units, z: precipitation,
    /// w: lightning flash.
    pub weather: Vec4,
    /// Light in the sky, 0..1: x rainbow (above 0.75 a double one), y halo (above 0.5
    /// with sun dogs), z aurora, w falling stars (1 a meteor shower).
    pub optics: Vec4,
    /// The glow around the sun, dulled by cloud (rgb).
    pub glow: Vec4,
}

/// Blocks per unit of the sky shader's cloud noise. The cloud layer's offset wraps every
/// 4096 units, which the wind drift's wrapping matches, so wrapping never shows.
pub(crate) const CLOUD_UNIT: f64 = DRIFT_WRAP as f64 / 4096.0;

/// The sky dome's uniform state on the CPU, extracted to the render world and written into
/// persistent GPU buffers without touching the material asset (so no buffers or bind groups
/// are recreated per frame).
#[derive(Resource, ExtractResource, Clone)]
pub struct SkyState {
    pub params: SkyParams,
    pub layout: Arc<night::SkyLayout>,
    pub layout_version: u64,
}

impl Default for SkyState {
    fn default() -> Self {
        Self { params: SkyParams::default(), layout: Arc::new(night::SkyLayout::default()), layout_version: 0 }
    }
}

#[derive(Resource)]
pub struct SkyBuffers {
    params: Buffer,
    layout: Buffer,
}

fn create_sky_buffers(mut commands: Commands, device: Res<RenderDevice>) {
    let params = device.create_buffer(&BufferDescriptor {
        label: Some("sky_params"),
        size: SkyParams::min_size().get(),
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let layout = device.create_buffer(&BufferDescriptor {
        label: Some("sky_layout"),
        size: night::SkyLayout::min_size().get(),
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    commands.insert_resource(SkyBuffers { params, layout });
}

fn write_sky_buffers(
    state: Res<SkyState>,
    buffers: Res<SkyBuffers>,
    queue: Res<RenderQueue>,
    mut last_params: Local<Option<SkyParams>>,
    mut last_layout: Local<Option<u64>>,
) {
    if last_params.as_ref() != Some(&state.params) {
        *last_params = Some(state.params);
        let mut bytes = [0u8; 144];
        debug_assert_eq!(bytes.len() as u64, SkyParams::min_size().get());
        let mut uniform = encase::UniformBuffer::new(bytes.as_mut_slice());
        uniform.write(&state.params).expect("sky params fit a uniform");
        queue.write_buffer(&buffers.params, 0, &bytes);
    }
    if *last_layout != Some(state.layout_version) {
        *last_layout = Some(state.layout_version);
        let mut uniform = encase::UniformBuffer::new(Vec::<u8>::new());
        uniform.write(state.layout.as_ref()).expect("sky layout fits a uniform");
        queue.write_buffer(&buffers.layout, 0, uniform.as_ref());
    }
}

/// The sky dome's material: binds persistent GPU buffers directly via [`AsBindGroup`], so
/// the asset itself is never mutated after startup.
#[derive(Asset, TypePath, Clone, Default)]
pub struct SkyMaterial;

impl AsBindGroup for SkyMaterial {
    type Data = ();
    type Param = (SRes<SkyBuffers>, SRes<atmosphere::AtmosphereBuffer>);

    fn label() -> &'static str {
        "sky_material"
    }

    fn bind_group_data(&self) -> Self::Data {}

    fn unprepared_bind_group(
        &self,
        _layout: &BindGroupLayout,
        _render_device: &RenderDevice,
        (sky, atm): &mut SystemParamItem<'_, '_, Self::Param>,
        _force_no_bindless: bool,
    ) -> Result<UnpreparedBindGroup, AsBindGroupError> {
        Ok(UnpreparedBindGroup {
            bindings: BindingResources(vec![
                (0, OwnedBindingResource::Buffer(sky.params.clone())),
                (1, OwnedBindingResource::Buffer(atm.0.clone())),
                (2, OwnedBindingResource::Buffer(sky.layout.clone())),
            ]),
        })
    }

    fn bind_group_layout_entries(_render_device: &RenderDevice, _force_no_bindless: bool) -> Vec<BindGroupLayoutEntry> {
        BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer::<SkyParams>(false),
                uniform_buffer::<atmosphere::Atmosphere>(false),
                uniform_buffer::<night::SkyLayout>(false),
            ),
        )
        .to_vec()
    }
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://voxmar/render/sky.wgsl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        // The sky leaves the depth cleared, so passes that read depth (water, light shafts)
        // know the view reaches it rather than something drawn.
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// Marker inserted once the sky dome and its material have been spawned.
#[derive(Resource)]
pub struct SkyHandle;

/// Server time, advanced locally between updates.
#[derive(Resource, Default)]
pub struct DayCycle {
    pub ticks: f64,
    /// Fog end distance in blocks: the edge of the distant terrain.
    pub view_distance: f32,
    pub underwater: bool,
    /// Under water, the height of the water's surface above the eye.
    pub water_surface: f32,
}

#[derive(Component)]
pub struct SkyDome;

#[derive(Component)]
pub struct Sun;

/// Creates the texture arrays, materials, camera, sun and sky dome. `glow` is how brightly
/// each block texture layer glows by itself, 0..1 (see `glow_table`).
pub fn setup(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    sky_materials: &mut Assets<SkyMaterial>,
    blocks: &BlockLayers,
    shapes: Vec<[f32; 4]>,
) {
    commands.insert_resource(particles::TexturePieces::new(blocks));
    // Overlays are blended by their alpha, so their mips keep its average.
    let mut blended = vec![false; blocks.textures.len()];
    for &(overlay, _) in blocks.layers.iter().filter_map(|l| l.overlay.as_ref()) {
        blended[overlay as usize] = true;
    }
    let textures = images.add(array_image(&blocks.textures, true, ImageAddressMode::Repeat, &blended));
    let layers = images.add(layer_table(&blocks.layers));
    commands.insert_resource(terrain::TerrainTextures { textures, layers, shapes: std::sync::Arc::new(shapes) });
    let sky = sky_materials.add(SkyMaterial);
    commands.insert_resource(SkyHandle);
    commands.spawn((
        SkyDome,
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(32, 16))),
        MeshMaterial3d(sky),
        Transform::from_scale(Vec3::splat(20_000.0)),
        NoFrustumCulling,
    ));
    commands.spawn((
        Sun,
        DirectionalLight { shadow_maps_enabled: true, illuminance: 1.0, ..default() },
        ShadowQuality::default().cascades(),
        // What is drawn, and what only casts a shadow (`SHADOW_ONLY`).
        RenderLayers::from_layers(&[0, SHADOW_ONLY]),
    ));
    commands.spawn((
        // Water reads the depth of the scene behind it, and so does the volumetric light; without
        // MSAA water copies the scene into the image it draws in (see `water`).
        Camera3d { depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).into(), ..default() },
        CameraMainTextureUsages::default().with(TextureUsages::COPY_DST),
        Projection::Perspective(PerspectiveProjection { fov: 75f32.to_radians(), near: 0.05, ..default() }),
        Hdr,
        // No depth prepass: it doubles opaque vertex work and measured slower than the
        // occlusion culling it enables, since the visibility graph already hides caves.
        Msaa::Off,
        ShadowFilteringMethod::Gaussian,
        // The display transform maps HDR to the screen instead of a tonemapper, which would
        // wash out and desaturate sunlit blocks.
        Tonemapping::None,
        DisplayTransform::default(),
        post::Glow { intensity: 0.1 },
        AmbientLight { brightness: 1.0, ..default() },
        DistanceFog::default(),
        // We have no point or spot lights to sort into clusters (see
        // `cluster_lights_on_the_cpu`): one cluster spares Bevy rebuilding and uploading
        // the default 3456 clusters' lists every frame.
        ClusterConfig::Single,
        Transform::from_xyz(0.0, 100.0, 0.0),
    ));
}

/// A square texture array with an optional mip chain. The mips of cut-out layers keep the
/// fraction of texels that pass the alpha test, except those `blended` by their alpha.
fn array_image(layers: &[Rgba], mipmaps: bool, address: ImageAddressMode, blended: &[bool]) -> Image {
    let size = layers[0].width;
    let levels = if mipmaps { size.trailing_zeros() + 1 } else { 1 };
    let mut data = Vec::new();
    for (i, layer) in layers.iter().enumerate() {
        let coverage = if blended.get(i).copied().unwrap_or(false) { 1.0 } else { alpha_coverage(&layer.pixels) };
        let mut level = layer.pixels.clone();
        let mut level_size = size;
        if mipmaps {
            bleed(&mut level, level_size);
        }
        data.extend_from_slice(&level);
        for _ in 1..levels {
            level = downsample(&level, level_size);
            level_size /= 2;
            bleed(&mut level, level_size);
            if coverage < 1.0 {
                preserve_coverage(&mut level, coverage);
            }
            data.extend_from_slice(&level);
        }
    }

    let extent = Extent3d { width: size, height: size, depth_or_array_layers: layers.len() as u32 };
    let base_len = (size * size * 4) as usize * layers.len();
    let mut image = Image::new(
        extent,
        TextureDimension::D2,
        data[..base_len].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.data_order = TextureDataOrder::LayerMajor;
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    // Block textures keep crisp texels up close and blend when minified, so distant
    // blocks do not sparkle as texels drop in and out between pixels.
    let mag_filter = if mipmaps { ImageFilterMode::Nearest } else { ImageFilterMode::Linear };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mag_filter,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// What the shaders know of a block texture besides its texels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayerInfo {
    /// The layer of the texture array it shows; textures alike share one.
    pub at: u16,
    /// A colour it is multiplied by (sRGB), a dyed block's: the dyes of a block share a layer.
    pub dye: Option<[u8; 3]>,
    /// A layer of the array drawn over it by its alpha, tinted with a biome colour, as Minecraft
    /// draws a grass block's side: the fringe of grass takes the colour the top has.
    pub overlay: Option<(u16, Tint)>,
    /// How brightly it glows by itself, 0..1.
    pub glow: f32,
    /// It glows by the block light passing through it, a lit room's window
    /// (`BlockDef::lit_through`).
    pub through: bool,
    /// How it varies from block to block (see `voxmar_engine::block::TextureVariety`).
    pub variety: voxmar_engine::block::TextureVariety,
    /// Its animation, if its texture is a strip of frames.
    pub animation: Option<Animation>,
    /// The other drawings of it its pack gives, if any and it does not animate.
    pub variants: Option<Variants>,
}

/// A layer's other drawings: `count` layers from `first`, one of which, or the layer
/// itself, each block face shows, picked by its position at random; or, with `across`, the
/// blocks of one drawing that many blocks wide, row by row, laid out over the world so the
/// drawing runs on from block to block (never the layer itself).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Variants {
    pub first: u16,
    pub count: u8,
    pub across: u8,
}

/// An animated layer's other frames: `frames - 1` layers from `first`, each shown for
/// `ticks` twentieths of a second after the layer itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Animation {
    pub first: u16,
    pub frames: u8,
    pub ticks: u8,
}

/// The tint byte's bit (`layer_table`) for a layer that animates.
const ANIMATED: u8 = 32;
/// The tint byte's bit for a layer with other drawings.
const VARIED: u8 = 16;
/// The glow byte's bit for a layer that glows by the block light through it.
const THROUGH: u8 = 128;

/// Each block texture's `LayerInfo`, a column of two texels per texture, by its number. The
/// first: red the layer it shows, green the overlay's layer plus one (0 for none), alpha the
/// colour it is dyed (5, 6 and 5 bits, white for none). Blue holds in its low byte the
/// overlay's tint in four bits, whether it has other drawings (16), whether it animates (32),
/// and whether it turns (64) and mirrors (128) from block to block, and in its high byte the
/// glow in seven bits and whether it glows by the light through it (`THROUGH`). The terrain
/// shader adds the glow to the texels bright enough to be the glowing part (see voxel.wgsl).
/// The second, read only for a texture that animates or has other drawings:
/// red the layer of its second frame (or first other drawing), green how many frames
/// (or drawings, itself included), blue the twentieths of a second each frame shows, or
/// how many blocks across a drawing larger than a block is (1 for drawings picked at random).
fn layer_table(layers: &[LayerInfo]) -> Image {
    let first = layers.iter().flat_map(|layer| {
        let (overlay, tint) = layer.overlay.map_or((0, 0), |(overlay, tint)| (overlay + 1, tint as u8));
        let variety = (layer.variety.turn as u8) << 6 | (layer.variety.mirror as u8) << 7;
        let animated = match (layer.animation, layer.variants) {
            (Some(_), _) => ANIMATED,
            (None, Some(_)) => VARIED,
            (None, None) => 0,
        };
        let glow = (layer.glow.clamp(0.0, 1.0) * 127.0).round() as u8 | if layer.through { THROUGH } else { 0 };
        let [red, green, blue] = layer.dye.unwrap_or([255; 3]).map(|c| c as f32 / 255.0);
        let dye = (red * 31.0).round() as u16 | ((green * 63.0).round() as u16) << 5 | ((blue * 31.0).round() as u16) << 11;
        [layer.at, overlay, u16::from_le_bytes([tint | animated | variety, glow]), dye]
    });
    let second = layers.iter().flat_map(|layer| {
        let (first, count, ticks) = match (layer.animation, layer.variants) {
            (Some(animation), _) => (animation.first, animation.frames as u16, animation.ticks),
            (None, Some(sheet)) if sheet.across > 1 => (sheet.first, sheet.count as u16, sheet.across),
            (None, Some(variants)) => (variants.first, variants.count as u16 + 1, 1),
            (None, None) => (0, 0, 1),
        };
        [first, count, ticks.max(1) as u16, 0]
    });
    let data: Vec<u8> = first.chain(second).flat_map(u16::to_le_bytes).collect();
    let mut image = Image::new(
        Extent3d { width: layers.len().max(1) as u32, height: 2, depth_or_array_layers: 1 },
        TextureDimension::D2,
        if data.is_empty() { vec![0; 16] } else { data },
        TextureFormat::Rgba16Uint,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Fraction of texels that pass the 0.5 alpha test.
fn alpha_coverage(pixels: &[u8]) -> f32 {
    let texels = pixels.len() / 4;
    pixels.iter().skip(3).step_by(4).filter(|&&a| a >= 128).count() as f32 / texels as f32
}

/// Scales a mip level's alpha so the same fraction of texels passes the alpha test as in
/// the full-size texture. Without this, leaves thin out and vanish with distance.
fn preserve_coverage(pixels: &mut [u8], coverage: f32) {
    let (mut low, mut high) = (0.0f32, 8.0f32);
    let scaled = |scale: f32, pixels: &[u8]| {
        let texels = pixels.len() / 4;
        pixels.iter().skip(3).step_by(4).filter(|&&a| a as f32 * scale >= 128.0).count() as f32 / texels as f32
    };
    for _ in 0..12 {
        let mid = (low + high) / 2.0;
        if scaled(mid, pixels) < coverage {
            low = mid;
        } else {
            high = mid;
        }
    }
    for alpha in pixels.iter_mut().skip(3).step_by(4) {
        *alpha = (*alpha as f32 * high).min(255.0) as u8;
    }
}

/// Gives the clear texels of an RGBA8 square the colour of the visible ones nearest them,
/// spreading outwards from them a texel at a time, and keeps them clear.
/// Filtering blends a texel with its clear neighbours when the texture is minified, and a
/// cut-out's edge passing the alpha test there took their colour, black in most textures:
/// plants seen from above or far off showed as black crosses.
fn bleed(pixels: &mut [u8], size: u32) {
    let size = size as usize;
    let visible = |p: &[u8], i: usize| p[i * 4 + 3] > 0;
    let mut filled: Vec<bool> = (0..size * size).map(|i| visible(pixels, i)).collect();
    if filled.iter().all(|&f| f) || !filled.iter().any(|&f| f) {
        return;
    }
    for _ in 0..size {
        let before = pixels.to_vec();
        let was = filled.clone();
        let mut grew = false;
        for i in (0..size * size).filter(|&i| !was[i]) {
            let (x, y) = (i % size, i / size);
            let mut sum = [0u32; 3];
            let mut count = 0;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= size as i32 || ny >= size as i32 {
                    continue;
                }
                let n = ny as usize * size + nx as usize;
                if was[n] {
                    for c in 0..3 {
                        sum[c] += before[n * 4 + c] as u32;
                    }
                    count += 1;
                }
            }
            if count > 0 {
                for c in 0..3 {
                    pixels[i * 4 + c] = (sum[c] / count) as u8;
                }
                filled[i] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
}

/// Halves an RGBA8 square, averaging colour weighted by alpha so cut-out edges do not
/// bleed dark fringes into lower mips.
fn downsample(pixels: &[u8], size: u32) -> Vec<u8> {
    let half = (size / 2).max(1);
    let mut out = Vec::with_capacity((half * half * 4) as usize);
    for y in 0..half {
        for x in 0..half {
            let mut rgb = [0u32; 3];
            let mut alpha = 0u32;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy) * size + x * 2 + dx) * 4) as usize;
                let a = pixels[i + 3] as u32;
                for c in 0..3 {
                    rgb[c] += pixels[i + c] as u32 * a;
                }
                alpha += a;
            }
            // Clear all over: the plain average, of colours `bleed` gave the clear texels.
            let plain = |c: usize| (0..4).map(|k| pixels[(((y * 2 + k / 2) * size + x * 2 + k % 2) * 4) as usize + c] as u32).sum::<u32>() / 4;
            for (c, sum) in rgb.into_iter().enumerate() {
                out.push(sum.checked_div(alpha).unwrap_or_else(|| plain(c)) as u8);
            }
            out.push((alpha / 4) as u8);
        }
    }
    out
}

/// A flat 2D image for UI use, with pixel-art sampling.
pub fn ui_image(texture: &Rgba) -> Image {
    let mut image = Image::new(
        Extent3d { width: texture.width, height: texture.height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        texture.pixels.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Sun position, light colours and sky colours for a time of day (0..1, 0 = sunrise).
struct Environment {
    to_sun: Vec3,
    /// Towards the moon, and in w how much of it is lit.
    to_moon: Vec4,
    daylight: f32,
    /// How strongly the side of the sky towards the low sun is warmer than the side away
    /// (see `atmosphere::Light::dusk`).
    dusk: f32,
    light_direction: Vec3,
    light_color: Vec3,
    ambient: Vec3,
    zenith: Vec3,
    horizon: Vec3,
    /// The glow around the sun, in the sky and the haze.
    glow: Vec3,
    /// Sunlight still reaching the clouds from under the horizon, after the land has lost it.
    afterglow: Vec3,
}

// A sunlit top face gets about 1.0 in all at noon, so textures keep their own colours in
// daylight; shade is lit by the cooler sky alone. Night is a dozen or two times darker than
// day: a faint blue full moon and sky, which torches and glowstone easily outshine, and
// darker as the moon wanes, but never so dark that the ground turns black: on a moonless
// night under rain it was (Mariano's playtest, 2026-10-06). The colours of both are data
// (`day_light::DayLight`, `day_light.ron`, and `night_light::NightLight`, `night_light.ron`).
/// The sun's height between which the last of the dusk turns to night.
const NIGHTFALL: (f32, f32) = (-0.27, -0.12);
/// How fast hail builds up on open ground at full hail (cover per second), and how fast it
/// melts away after: white within a few seconds of a heavy fall, gone a minute or two later.
const HAIL_SETTLING: f32 = 0.25;
const HAIL_MELTING: f32 = 0.006;
/// Water's colour where no world says otherwise (between worlds), linear RGB.
const WATER: Vec3 = Vec3::new(0.05, 0.2, 0.7);

/// The direction towards the sun at a time of day (0..1, 0 = sunrise): a slightly tilted
/// arc across the sky, lifted so the sun is up two thirds of the day (the engine's
/// `calendar::sun_vector`, which the server and creatures follow too).
fn sun_path(day_fraction: f32) -> Vec3 {
    let [x, y, z] = voxmar_engine::calendar::sun_vector(day_fraction as f64);
    Vec3::new(x as f32, y as f32, z as f32).normalize()
}

/// The sun's light moves across the sky in steps of this fraction of a day (about a tenth of
/// a degree of its arc at noon, less when it stands low, about a third of a second at the normal pace). Between steps the
/// shadow maps are drawn from exactly the same direction, so nothing in them changes and
/// shadows stand still; each step moves a shadow cast from eight blocks up by under a
/// texel of the nearest shadow map, which the soft filter hides.
const LIGHT_STEP: f32 = 0.07 / 360.0;

/// The time of day the sun's light is drawn at: `day_fraction` to the nearest step.
fn light_time(day_fraction: f32) -> f32 {
    (day_fraction / LIGHT_STEP).round() * LIGHT_STEP
}

impl Environment {
    /// The light `days` days after the world began, its days as `day` gives and its nights as
    /// `night` does.
    fn at(days: f64, day: &day_light::DayLight, night: &night_light::NightLight) -> Self {
        let day_fraction = days.fract() as f32;
        let to_sun = sun_path(day_fraction);
        let daylight = smoothstep(-0.2, 0.15, to_sun.y);
        let dusk = day.dusk(to_sun.y);
        let hour = day.at(to_sun.y, if day_fraction < 1.0 / 3.0 || day_fraction > 5.0 / 6.0 { 1.0 } else { 0.0 });
        let (to_moon, lit) = night::moon(days, sun_path);

        // One shadow-casting light: the sun by day, the moon by night, as much of it as is
        // lit. Each fades to nothing at the horizon, and the moon until dusk has gone, so
        // swapping between them is invisible. Its direction moves in steps; its colour and
        // the sky change smoothly.
        let (light_direction, light_color) = if to_sun.y > 0.0 {
            let stepped = sun_path(light_time(day_fraction));
            (stepped, hour.sun * smoothstep(0.0, 0.04, to_sun.y))
        } else {
            let stepped = night::moon(days.floor() + light_time(day_fraction) as f64, sun_path).0;
            let up = smoothstep(0.0, 0.2, to_moon.y) * smoothstep(0.0, 0.15, -to_sun.y);
            (stepped, night.moon * lit.powf(1.5) * up)
        };
        // A moonlit night's sky is brighter than a moonless one's.
        let moonlit = night.moonless + (1.0 - night.moonless) * lit * smoothstep(-0.1, 0.3, to_moon.y);

        let dawned = smoothstep(NIGHTFALL.0, NIGHTFALL.1, to_sun.y);
        let zenith = fade(night.zenith * moonlit, hour.zenith, dawned);
        let horizon = fade(night.horizon * moonlit, hour.horizon, dawned);
        let ambient = fade(night.ambient * moonlit, hour.ambient, dawned);
        let afterglow = hour.glow * smoothstep(-0.18, -0.02, to_sun.y) * (1.0 - smoothstep(0.05, 0.36, to_sun.y));
        Self { to_sun, to_moon: to_moon.extend(lit), daylight, dusk, light_direction, light_color, ambient, zenith, horizon, glow: hour.glow, afterglow }
    }

    /// The same light under cloud: a full layer hides the sun or moon, and the sky and
    /// ambient light turn grey, darker still in rain and storms. Lightning (`flash`, 0..1)
    /// lights everything up for a moment.
    fn under(mut self, weather: &Weather, flash: f32) -> Self {
        let overcast = smoothstep(0.3, 1.0, weather.cover);
        let gloom = 1.0 - 0.75 * weather.precipitation * (0.5 + 0.5 * weather.convection);
        let grey = |color: Vec3, brightness: f32| {
            color.lerp(Vec3::splat(color.dot(Vec3::new(0.2126, 0.7152, 0.0722)) * brightness), overcast)
        };
        self.light_color *= (1.0 - 0.9 * overcast) * gloom;
        // Under cloud no side of the sky is lit more than another.
        self.dusk *= 1.0 - overcast;
        self.afterglow *= 1.0 - overcast;
        self.zenith = grey(self.zenith, 1.0) * gloom;
        self.horizon = grey(self.horizon, 0.9) * gloom;
        // Cloud spreads the hidden sunlight over the whole sky, brightening the shade. At
        // night rain darkens it less: the night is dark enough already.
        let night_gloom = 1.0 - (1.0 - gloom) * (0.4 + 0.6 * self.daylight);
        self.ambient = grey(self.ambient, 1.0 + 0.6 * self.daylight) * night_gloom;
        let lightning = Vec3::new(0.7, 0.75, 1.0) * flash;
        // Most of its light comes from the bolt's own side (`Atmosphere::strike`).
        self.ambient += lightning * 0.6;
        self.zenith += lightning * 0.4;
        self.horizon += lightning * 0.6;
        self
    }
}

/// The light on what is drawn outside the terrain's shaders (creatures, dropped items), as
/// the terrain's `shade_normal` (lighting.wgsl) lights a surface open to the sky at the same
/// sky and block light levels: the sky's ambient light, falling off steeply with the sky
/// light level, a share of the sun or moon, torchlight and a faint floor. Multiply a colour
/// by `at` to light it as the ground around it is lit.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SceneLight {
    /// What full sky light (15) gives.
    sky: Vec3,
    /// How steeply sky light falls off with its level (the pack's).
    falloff: f32,
}

impl Default for SceneLight {
    fn default() -> Self {
        Self { sky: Vec3::ONE, falloff: 2.2 }
    }
}

/// The share of the sun's or moon's direct light a creature gets, its faces turned every
/// way, against a top face's.
const DIRECT_SHARE: f32 = 0.75;
/// lighting.wgsl's torchlight colour and brightness (atmosphere.wgsl `lamp_shade`, from no one
/// side), and the light no place goes below.
const BLOCK_LIGHT: Vec3 = Vec3::new(1.0, 0.74, 0.44);
const BLOCK_LIGHT_FAR: Vec3 = Vec3::new(1.0, 0.5, 0.2);
const BLOCK_LIGHT_GAIN: f32 = 1.4 * 0.8;
const LIGHT_FLOOR: Vec3 = Vec3::new(0.010, 0.010, 0.014);

impl SceneLight {
    /// The light at sky light `sky` and block light `block` (each 0..=15).
    pub fn at(&self, sky: u8, block: u8) -> LinearRgba {
        let sky = self.sky * (sky.min(15) as f32 / 15.0).powf(self.falloff);
        let level = block.min(15) as f32 / 15.0;
        let flame = BLOCK_LIGHT_FAR.lerp(BLOCK_LIGHT, smoothstep(0.2, 0.95, level));
        let torch = flame * (level / (2.5 - 1.5 * level)) * (0.5 + 0.75 * level) * BLOCK_LIGHT_GAIN;
        let light = sky + torch + LIGHT_FLOOR;
        LinearRgba::rgb(light.x, light.y, light.z)
    }
}

/// Blends night to day colours geometrically, so brightness changes evenly to the eye
/// through dusk and dawn instead of collapsing at the very end.
fn fade(night: Vec3, day: Vec3, daylight: f32) -> Vec3 {
    night * (day / night).powf(daylight)
}

/// How far in front of the eye a light held in the hand shines from, in blocks.
const HELD_LIGHT_AHEAD: f32 = 0.4;

/// The light level of what the local player holds, if it gives light held
/// (`held_light:N`) and they are alive in the world.
pub(crate) fn held_light(player: Option<&crate::player::LocalPlayer>, launch: Option<&crate::session::Launch>) -> Option<u8> {
    let (player, launch) = (player?, launch?);
    if player.dead || !player.joined {
        return None;
    }
    let item = player.inventory.get(player.selected)?.item;
    Some(launch.content.tools.held_light(item)).filter(|&level| level > 0)
}

/// Advances time of day and moves the sun, light colours, the air and sky to match.
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_environment(
    time: Res<Time>,
    mut cycle: ResMut<DayCycle>,
    weather: Res<ClientWeather>,
    sky_handle: Option<Res<SkyHandle>>,
    mut sky_state: ResMut<SkyState>,
    mut camera: Query<(&Transform, &mut AmbientLight, &mut DistanceFog), With<Camera3d>>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), (With<Sun>, Without<Camera3d>)>,
    mut dome: Query<&mut Transform, (With<SkyDome>, Without<Sun>, Without<Camera3d>)>,
    mut clear: ResMut<ClearColor>,
    (pack, quality, air, mut atmosphere): (Res<pack::ActivePack>, Res<Quality>, Res<ClientAtmosphere>, ResMut<atmosphere::Atmosphere>),
    (generator, mut water_column, mut hail_lying): (Option<Res<lod::WorldGenerator>>, Local<Option<(IVec2, Vec3)>>, Local<f32>),
    (player, mut sky_of, mut scene_light): (Option<Res<crate::player::LocalPlayer>>, Local<Option<u64>>, ResMut<SceneLight>),
    (sky_open, launch): (Res<exposure::SkyOpen>, Option<Res<crate::session::Launch>>),
    (day, night, lamps): (Res<day_light::DayLight>, Res<night_light::NightLight>, Res<lamps::Lamps>),
) {
    if sky_handle.is_none() {
        return;
    }
    // The camera's own transform (it has no parent), as this frame moved it: the global one
    // is still last frame's, and the cloud layer placed from it would lag a frame behind.
    let Ok((camera, mut ambient, mut fog)) = camera.single_mut() else { return };
    cycle.ticks += time.delta_secs_f64() * voxmar_protocol::TICKS_PER_SECOND as f64;
    let days = cycle.ticks / TICKS_PER_DAY as f64;
    let shown = &weather.current;
    let flash = weather.flash();
    let mut env = Environment::at(days, &day, &night).under(shown, flash);
    env.light_color *= pack.sun * pack.sun_tint;
    env.ambient *= pack.ambient * pack.shade_tint;
    scene_light.set_if_neq(SceneLight { sky: env.ambient + env.light_color * env.light_direction.y.max(0.0) * DIRECT_SHARE, falloff: pack.sky_falloff });
    // The place's sky tint, as far as the pack lets it show.
    let tint = Vec3::ONE.lerp(air.sky, pack.local_air.clamp(0.0, 1.0));
    env.zenith *= tint;
    env.horizon *= pack.haze_tint * tint;

    if let Ok((mut transform, mut light)) = sun.single_mut() {
        let rotation = Transform::default().looking_to(-env.light_direction, Vec3::Y).rotation;
        // Only a new step moves the light, so the shadow maps stay exactly as they were.
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
        let next_light_color = Color::linear_rgb(env.light_color.x, env.light_color.y, env.light_color.z);
        if light.color != next_light_color {
            light.color = next_light_color;
        }
    }
    if let Ok(mut dome) = dome.single_mut()
        && dome.translation != camera.translation
    {
        dome.translation = camera.translation;
    }

    let horizon = env.horizon;
    // Haze glows around the sun like the sky does, while the sun is the light, and as
    // dully as the sky's glow under thick cloud.
    let overcast = smoothstep(0.4, 1.0, shown.cover);
    // Under water only while the camera is below the surface: a camera lifted far above a
    // player in water (a capture's pose) drew the sky as the deep water, black.
    if cycle.underwater && camera.translation.y > cycle.water_surface {
        cycle.underwater = false;
    }
    let sky_glow = env.glow * (env.daylight * 2.0).min(1.0) * (1.0 - 0.7 * overcast);
    let glow = if cycle.underwater || env.to_sun.y <= 0.0 { Vec3::ZERO } else { sky_glow };
    let across = Vec2::new(env.to_sun.x, env.to_sun.z).normalize_or_zero();
    let dusk = if cycle.underwater { 0.0 } else { env.dusk };
    let light = atmosphere::Light {
        horizon,
        ambient: env.ambient,
        sun: env.light_color,
        glow,
        elevation: env.light_direction.y,
        dusk: across.extend(dusk),
        afterglow: env.afterglow,
    };
    let air = atmosphere::Air { haze: Some(air.haze), density: air.haze_density };
    let seconds = (cycle.ticks / voxmar_protocol::TICKS_PER_SECOND as f64) as f32 % 100_000.0;
    let position = camera.translation.as_dvec3();
    let layer = ((DVec2::new(position.x, position.z) + weather.drift.as_dvec2()) / CLOUD_UNIT).rem_euclid(DVec2::splat(4096.0)).as_vec2();
    let underwater = cycle.underwater.then(|| atmosphere::Submerged {
        tint: water_tint(generator.as_deref(), camera.translation, &mut water_column),
        surface: cycle.water_surface,
        light: env.light_color * env.light_direction.y.max(0.0) + env.ambient,
    });
    // Mist belongs to the open air: dug down, in a cave or a room, it is gone.
    let mist_share = pack.mist_share(sky_open.shown);
    let view = atmosphere::View { distance: cycle.view_distance, eye_height: camera.translation.y, underwater, mist_share };
    let lifting = dawn_mist(shown, days.fract() as f32);
    let mut air = atmosphere::Atmosphere::new(&light, &lifting, &air, &pack, *quality, view);
    if !cycle.underwater {
        // The brightest flash inside the cloud lights the cloud around it.
        let in_cloud = weather.cloud_flashes().max_by(|a, b| a.1.total_cmp(&b.1));
        air = air.with_clouds(shown, layer, position, env.light_direction, seconds, flash, in_cloud, &pack);
    }
    // Hail lies white on open ground for a while after it falls, as a snow dusting does;
    // freezing rain glazes what it falls on with ice, which mirrors the sky as a wet surface.
    let dt = time.delta_secs();
    *hail_lying = (*hail_lying + dt * shown.precipitation * shown.hail * HAIL_SETTLING - dt * HAIL_MELTING).clamp(0.0, 1.0);
    air.ground.z = air.ground.z.max(*hail_lying * pack.frost);
    let glaze = shown.frost.min(shown.sleet * 4.0).clamp(0.0, 1.0);
    air.ground.x = air.ground.x.max(glaze * pack.wet_ground);
    // A rainbow, opposite the sun while it is up.
    if !cycle.underwater && env.to_sun.y > 0.0 {
        air.bow = env.to_sun.extend(shown.rainbow * smoothstep(0.0, 0.05, env.to_sun.y));
    }
    // A light held in the hand (a firebrand), from a little in front of the eye.
    air.held = held_light(player.as_deref(), launch.as_deref()).map_or(Vec4::ZERO, |level| {
        (camera.translation + camera.forward() * HELD_LIGHT_AHEAD).extend(level as f32 / 15.0)
    });
    air.lamps = lamps.place();
    if let Some((at, bright)) = weather.strike().filter(|_| !cycle.underwater) {
        let way = (at - camera.translation).normalize_or(Vec3::Y);
        // Never quite level with the land, whose every face it would graze.
        air.strike = way.with_y(way.y.max(0.3)).normalize().extend(bright);
    }
    atmosphere.set_if_neq(air);

    let horizon_color = Color::linear_rgb(horizon.x, horizon.y, horizon.z);
    if clear.0 != horizon_color {
        clear.0 = horizon_color;
    }
    let next_ambient = Color::linear_rgb(env.ambient.x, env.ambient.y, env.ambient.z);
    if ambient.color != next_ambient {
        ambient.color = next_ambient;
    }
    // Water reflects the horizon's colour from here (`fog.base_color`); the air itself is
    // the atmosphere uniform's.
    if fog.color != horizon_color {
        fog.color = horizon_color;
    }
    if !matches!(fog.falloff, FogFalloff::Linear { start, end } if start == air.haze_shape.z && end == air.haze_shape.w) {
        fog.falloff = FogFalloff::Linear { start: air.haze_shape.z, end: air.haze_shape.w };
    }

    let next_params = SkyParams {
        zenith: env.zenith.extend(1.0),
        horizon: horizon.extend(1.0),
        sun: env.to_sun.extend(env.daylight),
        clouds: Vec4::new(seconds, shown.cover, shown.convection, shown.cirrus),
        stars: Vec4::new(voxmar_engine::calendar::sun_turn(days.fract()) as f32, (days % night::SKY_DAYS) as f32, voxmar_engine::calendar::year_fraction(days), 0.0),
        moon: env.to_moon,
        weather: layer.extend(shown.precipitation).extend(flash),
        optics: Vec4::new(shown.rainbow, shown.halo, shown.aurora, shown.falling_stars),
        glow: sky_glow.extend(0.0),
    };
    if sky_state.params != next_params {
        sky_state.params = next_params;
    }
    // The world's own night sky, laid out once it is known.
    let seed = player.as_ref().filter(|p| p.joined).map_or(0, |p| p.seed);
    if *sky_of != Some(seed) {
        *sky_of = Some(seed);
        sky_state.layout = Arc::new(night::SkyLayout::of_world(seed));
        sky_state.layout_version = sky_state.layout_version.wrapping_add(1);
    }
}

/// The mist that lifts off low, damp ground and water as a clear, still night ends, thin and
/// gone within the morning, over whatever fog the weather has (whose own dawn mists are
/// thicker, and rarer).
fn dawn_mist(shown: &Weather, day_fraction: f32) -> Weather {
    let hour = if day_fraction > 0.5 { day_fraction - 1.0 } else { day_fraction };
    let morning = smoothstep(-0.06, 0.0, hour) * (1.0 - smoothstep(0.03, 0.11, hour));
    let still = (1.0 - smoothstep(2.0, 7.0, shown.wind.length())) * (1.0 - smoothstep(0.05, 0.3, shown.precipitation));
    let damp = smoothstep(0.35, 0.7, shown.humidity) * (1.0 - smoothstep(0.5, 0.9, shown.cover));
    let mist = DAWN_MIST * morning * still * damp;
    if mist <= shown.ground_fog { shown.clone() } else { Weather { ground_fog: mist, fog_top: shown.fog_top.max(DAWN_MIST_TOP), ..shown.clone() } }
}

/// How thick dawn's mist gets (`Weather::ground_fog`), and the height it lies under, a few
/// blocks over the sea and the lowlands' lakes and rivers.
const DAWN_MIST: f32 = 0.3;
const DAWN_MIST_TOP: f32 = voxmar_worldgen::SEA_LEVEL as f32 + 5.0;

/// The biome's colour of the water at `eye`, linear RGB, as the terrain's water takes it,
/// looked up again only when the eye moves to another column (`last`).
fn water_tint(generator: Option<&lod::WorldGenerator>, eye: Vec3, last: &mut Option<(IVec2, Vec3)>) -> Vec3 {
    let column = IVec2::new(eye.x.floor() as i32, eye.z.floor() as i32);
    if let Some((at, tint)) = *last
        && at == column
    {
        return tint;
    }
    let Some(world) = generator.and_then(|g| g.get()) else { return WATER };
    let [r, g, b] = world.sampler(column, column).colors(column.x, column.y).water;
    let tint = Color::srgb_u8(r, g, b).to_linear().to_vec3();
    *last = Some((column, tint));
    tint
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layer_table_keeps_tint_and_variety_apart() {
        use voxmar_engine::block::TextureVariety;
        let layers = [
            LayerInfo { at: 7, overlay: Some((300, Tint::Water)), glow: 1.0, variety: TextureVariety { turn: true, mirror: false }, ..default() },
            LayerInfo {
                at: 8,
                dye: Some([255, 128, 0]),
                overlay: None,
                glow: 0.0,
                variety: TextureVariety { turn: false, mirror: true },
                animation: Some(Animation { first: 700, frames: 4, ticks: 3 }),
                variants: None,
                through: false,
            },
            LayerInfo { variants: Some(Variants { first: 900, count: 2, across: 0 }), through: true, ..default() },
            LayerInfo { variants: Some(Variants { first: 902, count: 16, across: 4 }), ..default() },
        ];
        let table = layer_table(&layers);
        let data: Vec<u16> = table.data.unwrap().as_chunks::<2>().0.iter().map(|&texel| u16::from_le_bytes(texel)).collect();
        assert_eq!(data[..4], [7, 301, u16::from_le_bytes([Tint::Water as u8 | 64, 127]), 0xFFFF]);
        assert_eq!(data[4..8], [8, 0, (128 | ANIMATED) as u16, 31 | 32 << 5]);
        // A window: no glow of its own, but by the light through it.
        assert_eq!(data[8..12], [0, 0, u16::from_le_bytes([VARIED, THROUGH]), 0xFFFF]);
        // The second row: where the frames or drawings are, how many, and for how long.
        assert_eq!(data[12..16], [0, 0, VARIED as u16, 0xFFFF]);
        assert_eq!(data[16..20], [0, 0, 1, 0]);
        assert_eq!(data[20..24], [700, 4, 3, 0]);
        assert_eq!(data[24..28], [900, 3, 1, 0]);
        // A drawing four blocks across has all its pieces from the first.
        assert_eq!(data[28..32], [902, 16, 4, 0]);
        assert!((Tint::Water as u8) < VARIED, "tints must fit under the variant, animation and variety bits");
    }

    #[test]
    fn clear_texels_take_the_colour_of_visible_ones_in_every_mip() {
        // 4×4, clear black except one red texel in a corner.
        let mut pixels = vec![0u8; 4 * 4 * 4];
        pixels[..4].copy_from_slice(&[200, 10, 10, 255]);
        bleed(&mut pixels, 4);
        for texel in pixels.chunks(4).skip(1) {
            assert_eq!(texel, [200, 10, 10, 0]);
        }
        // A 2×2 block with nothing visible keeps that colour rather than turning black.
        let half = downsample(&pixels, 4);
        assert_eq!(&half[12..16], [200, 10, 10, 0]);
    }
}
