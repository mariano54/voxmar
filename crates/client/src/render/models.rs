//! Things modelled in polygons rather than drawn from a block's texture: the player's hands,
//! and the weapons and tools they, other players and the ground hold (`assets/models/held`,
//! made by `tools/models/held`). Low-poly and flat-shaded with a pixel skin.
//!
//! Every model's vertices sit in one storage buffer, pose after pose, and its skin in one
//! atlas; nothing of a model is uploaded again once read ([`ModelBank`]). A skin holds no
//! colours but a ramp and a shade in it, coloured by a [`Palette`]: one skin serves every
//! metal, and a hand has its player's own. A thing drawn ([`ModelInstance`]) is one short
//! draw of its model's vertices, between two of its poses (fingers closing, a bow drawn),
//! lit as the terrain and dropped items are.
//!
//! What is in the player's hand is placed in the view ([`Place::View`]), with a field of
//! view of its own, so a wide view or a sprint does not stretch it; its depth is squeezed
//! into a sliver just inside the near plane, where it sorts among itself and nothing of the
//! world can cut it.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::core_pipeline::core_3d::AlphaMask3d;
use bevy::core_pipeline::prepass::{OpaqueNoLightmap3dBatchSetKey, OpaqueNoLightmap3dBinKey};
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::SRes;
use bevy::math::Affine3A;
use bevy::mesh::{MeshVertexBufferLayout, MeshVertexBufferLayouts, VertexBufferLayout};
use bevy::pbr::{LightEntity, MeshPipeline, MeshPipelineKey, SetMeshViewBindGroup, SetMeshViewBindingArrayBindGroup, ViewKeyCache};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_phase::{
    AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem, RenderCommand, RenderCommandResult,
    SetItemPipeline, TrackedRenderPass, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer, BufferDescriptor, BufferInitDescriptor, BufferUsages,
    CachedRenderPipelineId, Extent3d, PipelineCache, ShaderStages, TextureDimension, TextureFormat, TextureSampleType, VertexStepMode,
    binding_types::{storage_buffer_read_only_sized, texture_2d, uniform_buffer},
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::sync_world::MainEntity;
use bevy::render::texture::GpuImage;
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bytemuck::{Pod, Zeroable};
use rustc_hash::FxHashMap;

use super::atmosphere::{Atmosphere, AtmosphereBuffer};
use super::cloud_map::{self, CloudMap};
use super::terrain::mesh_like;
use crate::held::glb::Glb;

const SHADER: &str = "embedded://voxmar/render/models.wgsl";
/// Models drawn at once at most: both hands and what they hold, then the nearest others.
pub const CAPACITY: usize = 512;
/// Ramps in a palette and shades in a ramp (`tools/models/held/kit.py`).
pub const RAMPS: usize = 16;
pub const SHADES: usize = 8;
/// How many palettes there may be.
const PALETTES: usize = 64;
/// How wide a skin is: they stack in one atlas.
pub const SKIN_WIDTH: u32 = 128;

pub struct ModelPlugin;

impl Plugin for ModelPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "models.wgsl");
        app.init_resource::<ModelInstances>().init_resource::<ModelBank>();
        let key = MainEntity::from(app.world_mut().spawn_empty().id());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .insert_resource(ModelKey(key))
            .init_resource::<Inbox>()
            .add_render_command::<AlphaMask3d, DrawModels>()
            .add_systems(RenderStartup, init_gpu)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, (upload.in_set(RenderSystems::PrepareResources), prepare_bind_group.in_set(RenderSystems::PrepareBindGroups), queue.in_set(RenderSystems::Queue)));
    }
}

/// A model in the bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModelId(u16);

/// A palette in the bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaletteId(u16);

/// A palette's colours: a ramp a row, darkest to lightest, sRGB; the fourth number is how
/// much it shines (0 to 127), or 255 for what glows by itself.
pub type Palette = [[u8; 4]; RAMPS * SHADES];

/// A vertex as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Vertex {
    at: [f32; 3],
    /// Its texel in the atlas, times 16, 16 bits each way.
    texel: u32,
    normal: [f32; 3],
    _pad: u32,
}

/// Where a model's vertices are.
#[derive(Clone, Debug)]
struct Banked {
    first: u32,
    count: u32,
    poses: u32,
    anchors: std::collections::BTreeMap<String, Vec3>,
    /// The ramp most of its brightest texels are of: what its edge is made of.
    edge: u8,
    /// Its vertices' places in its first pose, for what draws it without a GPU.
    low: Vec3,
    high: Vec3,
}

/// Every model read, and the palettes they are coloured by.
#[derive(Resource, Default)]
pub struct ModelBank {
    models: Vec<Banked>,
    by_name: FxHashMap<String, ModelId>,
    vertices: Vec<Vertex>,
    /// The skins, one under another: ramp and shade a texel.
    skin: Vec<[u8; 4]>,
    palettes: Vec<Palette>,
    /// Moves on as models or palettes change, for the renderer to read them again.
    version: u32,
    image: Option<Handle<Image>>,
}

impl ModelBank {
    /// Adds a model read from a `.glb`, by its name; an earlier one of that name stays for
    /// what already draws it.
    pub fn add(&mut self, name: &str, glb: &Glb) -> Result<ModelId, String> {
        if glb.width != SKIN_WIDTH {
            return Err(format!("its skin is {} texels wide, not {SKIN_WIDTH}", glb.width));
        }
        let top = self.skin.len() as u32 / SKIN_WIDTH;
        let height = glb.skin.len() as u32 / SKIN_WIDTH;
        if top + height > 4096 {
            return Err("the models' skins together are too tall".into());
        }
        self.skin.extend(&glb.skin);
        let first = self.vertices.len() as u32;
        for pose in &glb.poses {
            for ((at, normal), uv) in pose.at.iter().zip(&pose.normal).zip(&glb.uv) {
                let x = (uv[0] * SKIN_WIDTH as f32 * 16.0).round().clamp(0.0, 65535.0) as u32;
                let y = ((uv[1] * height as f32 + top as f32) * 16.0).round().clamp(0.0, 65535.0) as u32;
                self.vertices.push(Vertex { at: *at, texel: x | y << 16, normal: *normal, _pad: 0 });
            }
        }
        let mut bright = [0u32; RAMPS];
        for [ramp, shade, ..] in &glb.skin {
            bright[*ramp as usize / 16] += (*shade >= 6 * 32) as u32;
        }
        let edge = (0..RAMPS).max_by_key(|&ramp| bright[ramp]).unwrap_or(0) as u8;
        let places = || glb.poses[0].at.iter().map(|&p| Vec3::from(p));
        let id = ModelId(self.models.len() as u16);
        self.models.push(Banked {
            first,
            count: glb.uv.len() as u32,
            poses: glb.poses.len() as u32,
            anchors: glb.anchors.clone(),
            edge,
            low: places().fold(Vec3::MAX, Vec3::min),
            high: places().fold(Vec3::MIN, Vec3::max),
        });
        self.by_name.insert(name.to_owned(), id);
        self.version += 1;
        Ok(id)
    }

    pub fn named(&self, name: &str) -> Option<ModelId> {
        self.by_name.get(name).copied()
    }

    /// A named place on a model, in its own space.
    pub fn anchor(&self, model: ModelId, name: &str) -> Option<Vec3> {
        self.models[model.0 as usize].anchors.get(name).copied()
    }

    /// The box round a model in its first pose, in its own space.
    pub fn bounds(&self, model: ModelId) -> (Vec3, Vec3) {
        let m = &self.models[model.0 as usize];
        (m.low, m.high)
    }

    /// The colour a model's edge gleams in a palette (linear, its brightest channel 1), half
    /// way to white: what tints the ribbon it leaves.
    pub fn sheen(&self, model: ModelId, palette: PaletteId) -> Vec3 {
        let at = self.models[model.0 as usize].edge as usize * SHADES + 5;
        let [r, g, b, _] = self.palettes[palette.0 as usize][at];
        let colour = LinearRgba::from(Color::srgb_u8(r, g, b)).to_vec3();
        (colour / colour.max_element().max(1e-3)).lerp(Vec3::ONE, 0.35)
    }

    /// Adds a palette, or gives the one already there with those colours.
    pub fn palette(&mut self, colours: Palette) -> PaletteId {
        if let Some(at) = self.palettes.iter().position(|p| *p == colours) {
            return PaletteId(at as u16);
        }
        if self.palettes.len() >= PALETTES {
            warn!("more than {PALETTES} palettes for held models: the rest take the last one's colours");
            return PaletteId(PALETTES as u16 - 1);
        }
        self.palettes.push(colours);
        self.version += 1;
        PaletteId(self.palettes.len() as u16 - 1)
    }

    /// Every triangle of a model as `instance` places it (its corners, where on the skin
    /// each is, and its colour there), for drawing it without a GPU.
    #[cfg(test)]
    pub fn triangles(&self, instance: &ModelInstance) -> impl Iterator<Item = [(Vec3, [f32; 2]); 3]> {
        let m = &self.models[instance.model.0 as usize];
        let (a, b) = (m.first + instance.poses.0.min(m.poses - 1) * m.count, m.first + instance.poses.1.min(m.poses - 1) * m.count);
        let affine = match instance.place {
            Place::View(affine) | Place::World(affine) => affine,
        };
        let corner = move |i: u32| {
            let (p, q) = (self.vertices[(a + i) as usize], self.vertices[(b + i) as usize]);
            let at = Vec3::from(p.at).lerp(Vec3::from(q.at), instance.blend);
            (affine.transform_point3(at), [(p.texel & 0xffff) as f32 / 16.0, (p.texel >> 16) as f32 / 16.0])
        };
        (0..m.count / 3).map(move |t| [corner(t * 3), corner(t * 3 + 1), corner(t * 3 + 2)])
    }

    /// The colour of a texel of the atlas in a palette.
    #[cfg(test)]
    pub fn colour(&self, palette: PaletteId, texel: [f32; 2]) -> [u8; 4] {
        let at = (texel[1] as usize * SKIN_WIDTH as usize + (texel[0] as usize).min(SKIN_WIDTH as usize - 1)).min(self.skin.len() - 1);
        let [ramp, shade, ..] = self.skin[at];
        self.palettes[palette.0 as usize][ramp as usize / 16 * SHADES + shade as usize / 32]
    }
}

/// Where a model is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// In the player's view: from its space to the camera's (x right, y up, z back).
    View(Affine3A),
    /// In the world.
    World(Affine3A),
}

/// A model to draw this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelInstance {
    pub model: ModelId,
    pub palette: PaletteId,
    pub place: Place,
    /// Which two of its poses it is between, and how far from the first to the second.
    pub poses: (u32, u32),
    pub blend: f32,
    /// Sky and block light where it is, 0..=15.
    pub light: [u8; 2],
    /// Lit up by itself, 0 to 1: a perfect block's flash.
    pub flash: f32,
}

/// The models to draw this frame: cleared by the drops, which come first, and added to by
/// what other players and the player hold.
#[derive(Resource, Default)]
pub struct ModelInstances(pub Vec<ModelInstance>);

/// A model as the shader reads it (`Model` in models.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct GpuModel {
    /// Its space to the view's or the world's, row by row.
    rows: [[f32; 4]; 3],
    /// The first vertex of each of its poses.
    first: [u32; 2],
    blend: f32,
    flash: f32,
    palette: u32,
    /// Block light:4 | sky light:4 | in the view:1.
    flags: u32,
    _pad: [u32; 2],
}

#[derive(Resource)]
struct ModelKey(MainEntity);

/// What extraction hands the render world.
#[derive(Resource, Default)]
struct Inbox {
    models: Vec<GpuModel>,
    /// Vertices each draws.
    counts: Vec<u32>,
    /// The bank, when it changed since it was last taken in.
    version: u32,
    bank: Option<(Vec<Vertex>, Vec<Palette>, Handle<Image>)>,
}

/// Puts the bank's skins in an image, when they change.
pub fn paint(mut bank: ResMut<ModelBank>, mut images: ResMut<Assets<Image>>, mut painted: Local<usize>) {
    if bank.skin.is_empty() || *painted == bank.skin.len() {
        return;
    }
    *painted = bank.skin.len();
    let size = Extent3d { width: SKIN_WIDTH, height: bank.skin.len() as u32 / SKIN_WIDTH, depth_or_array_layers: 1 };
    let image = Image::new(size, TextureDimension::D2, bytemuck::cast_slice(&bank.skin).to_vec(), TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    bank.image = Some(images.add(image));
    bank.version += 1;
}

fn extract(bank: Extract<Res<ModelBank>>, instances: Extract<Res<ModelInstances>>, mut inbox: ResMut<Inbox>) {
    if inbox.version != bank.version
        && let Some(image) = &bank.image
    {
        inbox.version = bank.version;
        inbox.bank = Some((bank.vertices.clone(), bank.palettes.clone(), image.clone()));
    }
    let inbox = &mut *inbox;
    inbox.models.clear();
    inbox.counts.clear();
    for m in instances.0.iter().take(CAPACITY) {
        let banked = &bank.models[m.model.0 as usize];
        let (affine, view) = match m.place {
            Place::View(affine) => (affine, 1),
            Place::World(affine) => (affine, 0),
        };
        let [x, y, z] = [affine.matrix3.x_axis, affine.matrix3.y_axis, affine.matrix3.z_axis];
        let t = affine.translation;
        let pose = |p: u32| banked.first + p.min(banked.poses - 1) * banked.count;
        let [sky, block] = m.light.map(|l| l.min(15) as u32);
        inbox.models.push(GpuModel {
            rows: [[x.x, y.x, z.x, t.x], [x.y, y.y, z.y, t.y], [x.z, y.z, z.z, t.z]],
            first: [pose(m.poses.0), pose(m.poses.1)],
            blend: m.blend,
            flash: m.flash,
            palette: m.palette.0 as u32,
            flags: block | sky << 4 | view << 8,
            _pad: [0; 2],
        });
        inbox.counts.push(banked.count);
    }
}

#[derive(Resource)]
struct ModelGpu {
    instances: Buffer,
    counts: Vec<u32>,
    vertices: Option<Buffer>,
    palettes: Buffer,
    image: Option<Handle<Image>>,
    layout: BindGroupLayoutDescriptor,
    bind_group: Option<BindGroup>,
    shader: Handle<Shader>,
    vertex_layout: MeshVertexBufferLayout,
    pipelines: FxHashMap<MeshPipelineKey, CachedRenderPipelineId>,
    item: Entity,
}

fn init_gpu(mut commands: Commands, device: Res<RenderDevice>, asset_server: Res<AssetServer>) {
    let buffer = |label, size: usize| device.create_buffer(&BufferDescriptor { label: Some(label), size: size as u64, usage: BufferUsages::STORAGE | BufferUsages::COPY_DST, mapped_at_creation: false });
    let mut layout = BindGroupLayoutDescriptor::new(
        "model_layout",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::VERTEX_FRAGMENT,
            (
                (0, texture_2d(TextureSampleType::Float { filterable: false })),
                (1, storage_buffer_read_only_sized(false, None)),
                (2, storage_buffer_read_only_sized(false, None)),
                (3, storage_buffer_read_only_sized(false, None)),
                // The air and light, at the binding lighting.wgsl expects.
                (6, uniform_buffer::<Atmosphere>(false)),
            ),
        ),
    );
    layout.entries.extend(cloud_map::layout_entries(ShaderStages::VERTEX_FRAGMENT));
    // No vertex buffer: the vertex and instance indices say everything.
    let vertex_layout = MeshVertexBufferLayout::new(Vec::new(), VertexBufferLayout { array_stride: 0, step_mode: VertexStepMode::Vertex, attributes: Vec::new() });
    let item = commands.spawn_empty().id();
    commands.insert_resource(ModelGpu {
        instances: buffer("held models", CAPACITY * size_of::<GpuModel>()),
        counts: Vec::new(),
        vertices: None,
        palettes: buffer("held palettes", PALETTES * size_of::<Palette>()),
        image: None,
        layout,
        bind_group: None,
        shader: asset_server.load(SHADER),
        vertex_layout,
        pipelines: FxHashMap::default(),
        item,
    });
}

fn upload(mut gpu: ResMut<ModelGpu>, mut inbox: ResMut<Inbox>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    if let Some((vertices, palettes, image)) = inbox.bank.take() {
        gpu.vertices = Some(device.create_buffer_with_data(&BufferInitDescriptor { label: Some("held vertices"), contents: bytemuck::cast_slice(&vertices), usage: BufferUsages::STORAGE }));
        queue.write_buffer(&gpu.palettes, 0, bytemuck::cast_slice(&palettes));
        gpu.image = Some(image);
        gpu.bind_group = None;
    }
    let gpu = &mut *gpu;
    std::mem::swap(&mut gpu.counts, &mut inbox.counts);
    if !inbox.models.is_empty() {
        queue.write_buffer(&gpu.instances, 0, bytemuck::cast_slice(&inbox.models));
    }
}

fn prepare_bind_group(
    mut gpu: ResMut<ModelGpu>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    atmosphere: Res<AtmosphereBuffer>,
    cloud_map: Option<Res<CloudMap>>,
) {
    if gpu.bind_group.is_some() {
        return;
    }
    let (Some(cloud_map), Some(vertices), Some(skin)) = (cloud_map, &gpu.vertices, gpu.image.as_ref().and_then(|i| images.get(i))) else { return };
    let bind_group = device.create_bind_group(
        "model_bind_group",
        &pipeline_cache.get_bind_group_layout(&gpu.layout),
        &[
            &BindGroupEntries::with_indices((
                (0, &skin.texture_view),
                (1, vertices.as_entire_binding()),
                (2, gpu.instances.as_entire_binding()),
                (3, gpu.palettes.as_entire_binding()),
                (6, atmosphere.0.as_entire_binding()),
            ))[..],
            &cloud_map.entries(),
        ]
        .concat(),
    );
    gpu.bind_group = Some(bind_group);
}

impl ModelGpu {
    fn pipeline(&mut self, view_key: MeshPipelineKey, mesh_pipeline: &MeshPipeline, layouts: &mut MeshVertexBufferLayouts, cache: &PipelineCache) -> Option<CachedRenderPipelineId> {
        if let Some(&id) = self.pipelines.get(&view_key) {
            return Some(id);
        }
        let key = view_key | MeshPipelineKey::MAY_DISCARD;
        let mut descriptor = mesh_like(mesh_pipeline, layouts, key, &self.vertex_layout, &self.layout, &self.shader, "held models".into())?;
        descriptor.vertex.buffers.clear();
        // A left hand is a right one mirrored, its triangles wound the other way: the shader
        // drops the faces turned away itself.
        descriptor.primitive.cull_mode = None;
        let id = cache.queue_render_pipeline(descriptor);
        self.pipelines.insert(view_key, id);
        Some(id)
    }
}

#[allow(clippy::too_many_arguments)]
fn queue(
    mut gpu: ResMut<ModelGpu>,
    key: Res<ModelKey>,
    mesh_pipeline: Res<MeshPipeline>,
    mut layouts: ResMut<MeshVertexBufferLayouts>,
    cache: Res<PipelineCache>,
    view_keys: Res<ViewKeyCache>,
    mut phases: ResMut<ViewBinnedRenderPhases<AlphaMask3d>>,
    draw_functions: Res<DrawFunctions<AlphaMask3d>>,
    views: Query<&ExtractedView, (Without<LightEntity>, With<Camera3d>)>,
) {
    let draw_function = draw_functions.read().get_id::<DrawModels>().expect("the model draw is registered");
    let drawing = !gpu.counts.is_empty() && gpu.bind_group.is_some();
    for view in &views {
        let retained = &view.retained_view_entity;
        let (Some(phase), Some(&view_key)) = (phases.get_mut(retained), view_keys.get(retained)) else { continue };
        phase.remove(key.0);
        // Asked for while nothing is drawn too, so it is compiled as the world loads.
        let Some(pipeline) = gpu.pipeline(view_key, &mesh_pipeline, &mut layouts, &cache) else { continue };
        if !drawing {
            continue;
        }
        let batch = OpaqueNoLightmap3dBatchSetKey { pipeline, draw_function, material_bind_group_index: None, slabs: default() };
        let bin = OpaqueNoLightmap3dBinKey { asset_id: AssetId::<Mesh>::default().untyped() };
        phase.add(batch, bin, (gpu.item, key.0), InputUniformIndex::default(), BinnedRenderPhaseType::NonMesh);
    }
}

type DrawModels = (SetItemPipeline, SetMeshViewBindGroup<0>, SetMeshViewBindingArrayBindGroup<1>, DrawEach);

/// One draw a model.
struct DrawEach;

impl<P: PhaseItem> RenderCommand<P> for DrawEach {
    type Param = SRes<ModelGpu>;
    type ViewQuery = ();
    type ItemQuery = ();

    fn render<'w>(_item: &P, _view: (), _: Option<()>, gpu: SystemParamItem<'w, '_, Self::Param>, render_pass: &mut TrackedRenderPass<'w>) -> RenderCommandResult {
        let gpu = gpu.into_inner();
        let Some(bind_group) = &gpu.bind_group else { return RenderCommandResult::Skip };
        render_pass.set_bind_group(2, bind_group, &[]);
        for (i, &count) in gpu.counts.iter().enumerate() {
            render_pass.draw(0..count, i as u32..i as u32 + 1);
        }
        RenderCommandResult::Success
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_pack_as_the_shader_reads_them() {
        assert_eq!((size_of::<Vertex>(), size_of::<GpuModel>(), size_of::<Palette>()), (32, 80, 512));
    }
}
