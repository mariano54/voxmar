//! The mark a blow leaves in the air where it lands, for a few hundredths of a second: a
//! slash's bright cut along the way the blade went, a stab's star, a blunt blow's rays. Each
//! is a quad facing the eye, drawn on a grid of its own as the skins are (`marks.wgsl`);
//! the mesh is rebuilt only while one shows.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub struct MarkPlugin;

impl Plugin for MarkPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "marks.wgsl");
        app.init_resource::<Marks>()
            .add_plugins(MaterialPlugin::<MarkMaterial>::default())
            .add_systems(Startup, spawn)
            .add_systems(PostUpdate, shape.after(TransformSystems::Propagate));
    }
}

/// What a mark looks like, by how the blow struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Slash,
    Star,
    Thud,
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: Vec3,
    /// Which way it runs on screen, radians from the right.
    pub angle: f32,
    /// Blocks from its middle to its end.
    pub size: f32,
    pub cut: Cut,
    /// Linear, past 1 to glow.
    pub colour: Vec3,
    /// When it came (app seconds) and how long it shows.
    pub born: f32,
    pub life: f32,
}

/// The marks showing.
#[derive(Resource, Default, Debug)]
pub struct Marks(pub Vec<Mark>);

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct MarkMaterial {}

impl Material for MarkMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://voxmar/render/marks.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://voxmar/render/marks.wgsl".into()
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
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), Mesh::ATTRIBUTE_UV_0.at_shader_location(1), Mesh::ATTRIBUTE_UV_1.at_shader_location(2), Mesh::ATTRIBUTE_COLOR.at_shader_location(3)])?];
        Ok(())
    }
}

#[derive(Component)]
struct Showing;

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<MarkMaterial>>) {
    let nothing = mesh(&[Mark { at: Vec3::ZERO, angle: 0.0, size: 0.0, cut: Cut::Slash, colour: Vec3::ZERO, born: 0.0, life: 1.0 }], 0.0, Vec3::X, Vec3::Y);
    let material = materials.add(MarkMaterial::default());
    super::warm::warm(&mut commands, meshes.add(nothing.clone()), material.clone(), false, ());
    commands.spawn((Showing, Mesh3d(meshes.add(nothing)), MeshMaterial3d(material), Transform::IDENTITY, Visibility::Hidden, NoFrustumCulling, NotShadowCaster));
}

/// The marks' quads at `now`, facing an eye whose right and up are these. The second pair of
/// skin places is what kind each is and how far through its life.
fn mesh(marks: &[Mark], now: f32, right: Vec3, up: Vec3) -> Mesh {
    let (mut at, mut uv, mut kind, mut colour, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for mark in marks {
        let age = ((now - mark.born) / mark.life).clamp(0.0, 1.0);
        let (sin, cos) = mark.angle.sin_cos();
        let (x, y) = (right * cos + up * sin, up * cos - right * sin);
        let base = at.len() as u32;
        for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            at.push((mark.at + (x * u + y * v) * mark.size).to_array());
            uv.push([u, v]);
            kind.push([mark.cut as u32 as f32, age]);
            colour.push(mark.colour.extend(1.0).to_array());
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, kind)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colour)
        .with_inserted_indices(Indices::U32(indices))
}

fn shape(time: Res<Time>, mut marks: ResMut<Marks>, camera: Query<&GlobalTransform, With<Camera3d>>, mut showing: Query<(&Mesh3d, &mut Visibility), With<Showing>>, mut meshes: ResMut<Assets<Mesh>>) {
    let (Ok(camera), Ok((held, mut visibility))) = (camera.single(), showing.single_mut()) else { return };
    let now = time.elapsed_secs();
    marks.0.retain(|m| now - m.born < m.life);
    if marks.0.is_empty() {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    if let Some(mut m) = meshes.get_mut(&held.0) {
        *m = mesh(&marks.0, now, *camera.right(), *camera.up());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_a_quad_along_its_way() {
        let mark = Mark { at: Vec3::Z, angle: std::f32::consts::FRAC_PI_2, size: 2.0, cut: Cut::Slash, colour: Vec3::ONE, born: 0.0, life: 0.2 };
        let mesh = mesh(&[mark, mark], 0.1, Vec3::X, Vec3::Y);
        assert_eq!((mesh.count_vertices(), mesh.indices().unwrap().len()), (8, 12));
    }
}
