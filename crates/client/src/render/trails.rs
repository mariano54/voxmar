//! The ribbon a weapon leaves through a blow: what its edge has swept lately, drawn in the
//! player's view over everything (`voxmar::view_model`), brightest at the edge and along the
//! far end, breaking up into texels as it fades. The hand says where the edge has been
//! ([`Trail`], every frame a blow's ribbon shows); the mesh is rebuilt only then.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub struct TrailPlugin;

impl Plugin for TrailPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "trails.wgsl");
        app.init_resource::<Trail>()
            .add_plugins(MaterialPlugin::<TrailMaterial>::default())
            .add_systems(Startup, spawn)
            .add_systems(PostUpdate, shape.before(TransformSystems::Propagate));
    }
}

/// Where the edge has been, newest first: its near end and its far end in the camera's axes,
/// and how strongly the ribbon shows there (0 to 1); and the ribbon's colour (linear, may
/// pass 1 to glow). Empty shows none.
#[derive(Resource, Default, Debug)]
pub struct Trail {
    pub swept: Vec<(Vec3, Vec3, f32)>,
    pub colour: Vec3,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct TrailMaterial {}

impl Material for TrailMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://voxmar/render/trails.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://voxmar/render/trails.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), Mesh::ATTRIBUTE_UV_0.at_shader_location(1), Mesh::ATTRIBUTE_COLOR.at_shader_location(2)])?];
        Ok(())
    }
}

#[derive(Component)]
struct Ribbon;

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<TrailMaterial>>) {
    // Never empty: the renderer's mesh allocator cannot hold a mesh with no vertices.
    let nothing = mesh(&Trail { swept: vec![(Vec3::ZERO, Vec3::ZERO, 0.0); 2], colour: Vec3::ZERO });
    let material = materials.add(TrailMaterial::default());
    // Its pipeline compiles as the world loads, not at the first blow.
    super::warm::warm(&mut commands, meshes.add(nothing.clone()), material.clone(), false, ());
    commands.spawn((Ribbon, Mesh3d(meshes.add(nothing)), MeshMaterial3d(material), Transform::IDENTITY, Visibility::Hidden, NoFrustumCulling, NotShadowCaster));
}

/// The ribbon's mesh, in the camera's axes; `uv` is how long ago (0 now, 1 its oldest) and
/// how far along the edge.
fn mesh(trail: &Trail) -> Mesh {
    let last = (trail.swept.len() - 1).max(1) as f32;
    let (mut at, mut uv, mut colour, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, &(near, far, strength)) in trail.swept.iter().enumerate() {
        let age = i as f32 / last;
        at.extend([near.to_array(), far.to_array()]);
        uv.extend([[age, 0.0], [age, 1.0]]);
        colour.extend([trail.colour.extend(strength).to_array(); 2]);
        if i > 0 {
            let b = i as u32 * 2;
            indices.extend([b - 2, b - 1, b, b, b - 1, b + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colour)
        .with_inserted_indices(Indices::U32(indices))
}

fn shape(
    trail: Res<Trail>,
    camera: Query<&Transform, (With<Camera3d>, Without<Ribbon>)>,
    mut ribbon: Query<(&Mesh3d, &mut Visibility, &mut Transform), With<Ribbon>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok((held, mut visibility, mut transform)) = ribbon.single_mut() else { return };
    if trail.swept.len() < 2 {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    // At the eye, so it sorts nearest of all that is see-through and goes over it.
    if let Ok(camera) = camera.single() {
        transform.translation = camera.translation;
    }
    if let Some(mut m) = meshes.get_mut(&held.0) {
        *m = mesh(&trail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ribbon_has_a_quad_between_each_two_places() {
        let trail = Trail { swept: (0..5).map(|i| (Vec3::X * i as f32, Vec3::X * i as f32 + Vec3::Y, 1.0)).collect(), colour: Vec3::ONE };
        let mesh = mesh(&trail);
        assert_eq!((mesh.count_vertices(), mesh.indices().unwrap().len()), (10, 24));
    }
}
