//! Felled trees going over (`timber`), drawn with the terrain's own shader and pages' format so
//! a tree looks to the last leaf as it did standing: its blocks are meshed as they stood, by
//! the mesher and in the light that drew them there, and each draw turns that mesh as the fall
//! has it (voxel.wgsl, `FALLING`). Its shadow goes over with it, by the terrain's shadow pass.
//! A tree is a few meshes, one a chunk it stood in, each uploaded once.

use std::sync::Arc;

use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey};
use bevy::core_pipeline::prepass::{OpaqueNoLightmap3dBatchSetKey, OpaqueNoLightmap3dBinKey};
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::{Read, SRes};
use bevy::mesh::MeshVertexBufferLayouts;
use bevy::pbr::{
    LightEntity, MeshPipeline, PrepassPipeline, SetMeshViewBindGroup, SetMeshViewBindingArrayBindGroup, SetPrepassViewBindGroup, SetPrepassViewEmptyBindGroup, Shadow,
    ShadowBatchSetKey, ShadowBinKey, ViewKeyCache,
};
use bevy::prelude::*;
use bevy::render::render_phase::{
    AddRenderCommand, BinnedRenderPhaseType, InputUniformIndex, PhaseItem, RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, Buffer, BufferDescriptor, BufferInitDescriptor, BufferUsages, IndexFormat, PipelineCache, ShaderType, encase,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use rustc_hash::{FxHashMap, FxHashSet};
use voxmar_engine::block::BlockRegistry;
use voxmar_engine::coords::{CHUNK_SIZE, ChunkPos, ColumnPos};
use voxmar_engine::light::{LitRegion, Neighborhood};
use voxmar_engine::mesh::{MeshBuffers, mesh_chunk};
use voxmar_engine::world::Column;

use super::{Phases, TerrainGpu, TerrainPass, TerrainPipelines};

/// The passes a tree has faces in: its logs, its leaves, the leaves between leaves and the
/// cards its crown is bushy with.
const PASSES: [TerrainPass; 4] = [TerrainPass::Opaque, TerrainPass::Cutout, TerrainPass::Inner, TerrainPass::Fringe];
/// Of those, the ones that cast its shadow, as the terrain's do (`SHADOW_PASSES`).
const CASTING: usize = 2;

/// A tree's faces by chunk it stood in, each pass's in `PASSES` order.
#[derive(Default)]
pub struct TreeMesh {
    chunks: Vec<(ChunkPos, [MeshBuffers; PASSES.len()])>,
}

impl TreeMesh {
    /// Meshes the blocks at `cells` alone, as they stand among `columns` (each column they
    /// stand in, with those round it), in the light there is there.
    pub fn new(registry: &BlockRegistry, columns: &[(ColumnPos, Neighborhood)], cells: &[IVec3]) -> Self {
        let mut chunks = Vec::new();
        for (column, around) in columns {
            let origin = column.origin();
            let mine: FxHashSet<IVec3> = cells.iter().map(|&cell| cell - origin).collect();
            let mut region = LitRegion::compute(registry, around);
            region.keep_only(&mine);
            // The mesher takes blocks from the region; from the column, only which chunks hold any.
            let mut alone = Column::default();
            let mut layers: Vec<i32> = Vec::new();
            for &cell in cells.iter().filter(|&&cell| ColumnPos::of_block(cell) == *column) {
                let at = cell - origin;
                alone.set_block(at, around[4].block(at));
                let layer = at.y.div_euclid(CHUNK_SIZE);
                if !layers.contains(&layer) {
                    layers.push(layer);
                }
            }
            for layer in layers {
                let mesh = mesh_chunk(registry, &region, &alone, layer, 1);
                chunks.push((column.chunk(layer), [mesh.opaque, mesh.cutout, mesh.inner, mesh.fringe]));
            }
        }
        Self { chunks }
    }

    /// Its faces in `chunk`, by pass.
    #[cfg(test)]
    pub fn of(&self, chunk: ChunkPos) -> Option<[&MeshBuffers; PASSES.len()]> {
        self.chunks.iter().find(|(at, _)| *at == chunk).map(|(_, meshes)| meshes.each_ref())
    }
}

/// A tree on its way down: its mesh, and where the fall has it.
#[derive(Clone)]
pub struct FallingTree {
    /// Its own among all there have been, by which its buffers are kept.
    pub id: u64,
    pub mesh: Arc<TreeMesh>,
    /// How it is turned, about `hinge` (where that stood), which has come to `moved`.
    pub turn: Quat,
    pub hinge: Vec3,
    pub moved: Vec3,
}

/// The trees to draw this frame, which `timber` fills.
#[derive(Resource, Default)]
pub struct FallingTrees(pub Vec<FallingTree>);

/// Where one chunk of a tree is, as voxel.wgsl's `Falling`.
#[derive(ShaderType, Clone, Copy)]
pub(super) struct FallingUniform {
    origin: IVec4,
    turn: Vec4,
    hinge: Vec4,
    moved: Vec4,
}

/// Stands for one pass of the trees in the phases.
#[derive(Component, Clone, Copy)]
struct FallingPass(usize);

#[derive(Resource)]
struct FallingItems([(Entity, MainEntity); PASSES.len()]);

#[derive(Resource)]
struct FallingKeys([MainEntity; PASSES.len()]);

/// The trees as the main world last had them.
#[derive(Resource, Default)]
struct FallingNow(Vec<FallingTree>);

/// One chunk of a tree on the GPU.
struct ChunkBuffers {
    chunk: ChunkPos,
    /// Vertices, indices and how many of them, by pass.
    passes: [Option<(Buffer, Buffer, u32)>; PASSES.len()],
    uniform: Buffer,
    bind_group: BindGroup,
}

#[derive(Resource, Default)]
struct FallingGpu {
    trees: FxHashMap<u64, Vec<ChunkBuffers>>,
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<FallingTrees>();
    let keys = FallingKeys(PASSES.map(|_| MainEntity::from(app.world_mut().spawn_empty().id())));
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
    render_app
        .insert_resource(keys)
        .init_resource::<FallingNow>()
        .init_resource::<FallingGpu>()
        .add_render_command::<Opaque3d, DrawFallingMain>()
        .add_render_command::<AlphaMask3d, DrawFallingMain>()
        .add_render_command::<Shadow, DrawFallingShadow>()
        .add_systems(RenderStartup, |mut commands: Commands, keys: Res<FallingKeys>| {
            let items = std::array::from_fn(|pass| (commands.spawn(FallingPass(pass)).id(), keys.0[pass]));
            commands.insert_resource(FallingItems(items));
        })
        .add_systems(ExtractSchedule, |trees: Extract<Res<FallingTrees>>, mut now: ResMut<FallingNow>| {
            if !(trees.0.is_empty() && now.0.is_empty()) {
                now.0.clone_from(&trees.0);
            }
        })
        .add_systems(Render, (prepare.in_set(RenderSystems::PrepareResources), queue.in_set(RenderSystems::Queue)));
}

/// Uploads the trees that are new, forgets those gone and says where each is now.
fn prepare(mut gpu: ResMut<FallingGpu>, now: Res<FallingNow>, terrain: Res<TerrainGpu>, pipelines: Res<TerrainPipelines>, cache: Res<PipelineCache>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    gpu.trees.retain(|id, _| now.0.iter().any(|tree| tree.id == *id));
    for tree in &now.0 {
        let chunks = gpu.trees.entry(tree.id).or_insert_with(|| {
            let layout = cache.get_bind_group_layout(&pipelines.falling_layout);
            let filled = |label, contents: &[u8], usage| device.create_buffer_with_data(&BufferInitDescriptor { label: Some(label), contents, usage });
            let chunk = |(chunk, meshes): &(ChunkPos, [MeshBuffers; PASSES.len()])| {
                let passes = meshes.each_ref().map(|mesh| {
                    (!mesh.is_empty()).then(|| {
                        let vertices = filled("falling_vertices", bytemuck::cast_slice(&mesh.vertices), BufferUsages::VERTEX);
                        (vertices, filled("falling_indices", bytemuck::cast_slice(&mesh.indices), BufferUsages::INDEX), mesh.indices.len() as u32)
                    })
                });
                let uniform = device.create_buffer(&BufferDescriptor {
                    label: Some("falling_chunk"),
                    size: FallingUniform::min_size().get(),
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bind_group = device.create_bind_group("falling_chunk", &layout, &BindGroupEntries::single(uniform.as_entire_binding()));
                ChunkBuffers { chunk: *chunk, passes, uniform, bind_group }
            };
            tree.mesh.chunks.iter().map(chunk).collect()
        });
        for chunk in chunks {
            let column = IVec2::new(chunk.chunk.0.x, chunk.chunk.0.z);
            let colours = terrain.column_colours.get(&column).or(terrain.default_colours.as_ref()).map_or(0, |range| range.start as i32);
            let place = FallingUniform {
                origin: (chunk.chunk.0 * CHUNK_SIZE).extend(colours),
                turn: Vec4::from(tree.turn),
                hinge: tree.hinge.extend(0.0),
                moved: tree.moved.extend(0.0),
            };
            let mut bytes = [0u8; 64];
            encase::UniformBuffer::new(bytes.as_mut_slice()).write(&place).expect("a tree's place fits its uniform");
            queue.write_buffer(&chunk.uniform, 0, &bytes);
        }
    }
}

/// Puts the trees into every view's phases while there are any. Their pipelines are asked for
/// all along, so they are compiled as the world loads and not as the first tree goes.
#[allow(clippy::too_many_arguments)]
fn queue(
    now: Res<FallingNow>,
    items: Res<FallingItems>,
    mut pipelines: ResMut<TerrainPipelines>,
    mesh_pipeline: Res<MeshPipeline>,
    prepass: Res<PrepassPipeline>,
    mut layouts: ResMut<MeshVertexBufferLayouts>,
    cache: Res<PipelineCache>,
    view_keys: Res<ViewKeyCache>,
    mut phases: Phases,
    views: Query<(&ExtractedView, Has<LightEntity>), Or<(With<LightEntity>, With<Camera3d>)>>,
) {
    let drawing = !now.0.is_empty();
    let registered = "falling trees' draw is registered";
    let opaque_draw = phases.opaque_draw.read().get_id::<DrawFallingMain>().expect(registered);
    let mask_draw = phases.mask_draw.read().get_id::<DrawFallingMain>().expect(registered);
    let shadow_draw = phases.shadow_draw.read().get_id::<DrawFallingShadow>().expect(registered);
    let asset_id = AssetId::<Mesh>::default().untyped();
    for (view, is_light) in &views {
        let retained = &view.retained_view_entity;
        if is_light {
            let Some(phase) = phases.shadow.get_mut(retained) else { continue };
            for (pass, item) in PASSES.into_iter().zip(items.0).take(CASTING) {
                phase.remove(item.1);
                let pipeline = pipelines.shadow(pass, true, &prepass, &cache);
                if drawing {
                    let key = ShadowBatchSetKey { pipeline, draw_function: shadow_draw, material_bind_group_index: None, slabs: default() };
                    phase.add(key, ShadowBinKey { asset_id }, item, InputUniformIndex::default(), BinnedRenderPhaseType::NonMesh);
                }
            }
            continue;
        }
        let Some(&view_key) = view_keys.get(retained) else { continue };
        for (pass, item) in PASSES.into_iter().zip(items.0) {
            let pipeline = pipelines.main(view_key, pass, true, &mesh_pipeline, &mut layouts, &cache);
            if pass == TerrainPass::Opaque {
                let Some(phase) = phases.opaque.get_mut(retained) else { continue };
                phase.remove(item.1);
                if let Some(pipeline) = pipeline.filter(|_| drawing) {
                    let key = Opaque3dBatchSetKey { pipeline, draw_function: opaque_draw, material_bind_group_index: None, slabs: default(), lightmap_slab: None };
                    phase.add(key, Opaque3dBinKey { asset_id }, item, InputUniformIndex::default(), BinnedRenderPhaseType::NonMesh);
                }
            } else {
                let Some(phase) = phases.mask.get_mut(retained) else { continue };
                phase.remove(item.1);
                if let Some(pipeline) = pipeline.filter(|_| drawing) {
                    let key = OpaqueNoLightmap3dBatchSetKey { pipeline, draw_function: mask_draw, material_bind_group_index: None, slabs: default() };
                    phase.add(key, OpaqueNoLightmap3dBinKey { asset_id }, item, InputUniformIndex::default(), BinnedRenderPhaseType::NonMesh);
                }
            }
        }
    }
}

type DrawFallingMain = (SetItemPipeline, SetMeshViewBindGroup<0>, SetMeshViewBindingArrayBindGroup<1>, DrawFalling);
type DrawFallingShadow = (SetItemPipeline, SetPrepassViewBindGroup<0>, SetPrepassViewEmptyBindGroup<1>, DrawFalling);

/// Draws one pass of every tree.
struct DrawFalling;

impl<P: PhaseItem> RenderCommand<P> for DrawFalling {
    type Param = (SRes<TerrainGpu>, SRes<FallingGpu>);
    type ViewQuery = ();
    type ItemQuery = Read<FallingPass>;

    fn render<'w>(
        _item: &P,
        _view: (),
        pass: Option<&'w FallingPass>,
        (terrain, falling): SystemParamItem<'w, '_, Self::Param>,
        render_pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let (terrain, falling) = (terrain.into_inner(), falling.into_inner());
        let (Some(&FallingPass(pass)), Some(bind_group)) = (pass, &terrain.bind_group) else { return RenderCommandResult::Skip };
        render_pass.set_bind_group(2, bind_group, &[]);
        for chunk in falling.trees.values().flatten() {
            let Some((vertices, indices, count)) = &chunk.passes[pass] else { continue };
            render_pass.set_bind_group(3, &chunk.bind_group, &[]);
            render_pass.set_vertex_buffer(0, vertices.slice(..));
            render_pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
            render_pass.draw_indexed(0..*count, 0, 0..1);
        }
        RenderCommandResult::Success
    }
}
