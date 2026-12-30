//! Modelled creatures' bodies on the client: every `.glb` of `assets/models/creatures` a
//! species is drawn with (engine `creature::rig`), read and checked at launch, one mesh
//! each; and the skins painted for them, one for every coat seen (`creature::coat`), which
//! all that wear it share. `creature_anim` moves them, `creatures` puts them in the world.

use std::path::Path;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Buffer, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use rustc_hash::FxHashMap;
use voxmar_engine::creature::coat::{self, Chart, Coat, Pixels};
use voxmar_engine::creature::rig::Rig;
use voxmar_engine::creature::{CreatureRegistry, Style};

use crate::creature_anim::Moves;
use crate::render::lamps::Lamps;

/// Where the models are, under the assets.
pub const FOLDER: &str = "models/creatures";

/// A modelled body's material: its skin, lit as the ground is (`creature_light.wgsl`).
pub type RigMaterial = ExtendedMaterial<StandardMaterial, RigSkin>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct RigSkin {
    #[texture(100)]
    #[sampler(101)]
    pub skin: Handle<Image>,
    #[uniform(102)]
    pub light: BodyLight,
    #[storage(103, read_only, buffer)]
    pub atmosphere: Buffer,
}

/// What a body is lit by, and a blow showing on it: `creature_light.wgsl`'s, field by field.
#[derive(Clone, Copy, Debug, PartialEq, Reflect, ShaderType)]
pub struct BodyLight {
    /// Sky light and block light (0..1), how far it glows, and its rim.
    pub level: Vec4,
    pub flash: Vec4,
    pub tint: Vec4,
    /// Where the lamp that lights it stands and its level (0..1; 0 for none).
    pub lamp: Vec4,
    /// That lamp's hue where it is no flame's, times how much of it is not, and that share.
    pub lamp_colour: Vec4,
}

/// How strongly the sky rims a creature's edges.
const RIM: f32 = 0.45;

impl BodyLight {
    /// Lit by sky light and block light `sky` and `block` (0..=15), or by itself if it
    /// `glows`.
    pub fn new(sky: u8, block: u8, glows: bool) -> Self {
        let level = Vec4::new(f32::from(sky) / 15.0, f32::from(block) / 15.0, f32::from(u8::from(glows)), RIM);
        Self { level, flash: Vec4::ZERO, tint: Vec4::ONE, lamp: Vec4::ZERO, lamp_colour: Vec4::ZERO }
    }

    /// Lit from where the lamps about `at` stand, in their colour, as the ground there is.
    pub fn by_lamp(mut self, lamps: &Lamps, at: Vec3) -> Self {
        if self.level.y > 0.0 {
            (self.lamp, self.lamp_colour) = lamps.around(at + Vec3::Y * 0.8);
        }
        self
    }

    /// A blow's red over it, and its white giving way to that (each 0..1).
    pub fn struck(mut self, red: f32, white: f32) -> Self {
        let red = Vec4::new(0.85, 0.07, 0.04, red.clamp(0.0, 1.0) * 0.62);
        self.flash = red.lerp(Vec4::new(1.3, 1.3, 1.24, 0.62), white.clamp(0.0, 1.0));
        self
    }
}

impl MaterialExtension for RigSkin {
    fn fragment_shader() -> ShaderRef {
        "embedded://voxmar/creature_rig.wgsl".into()
    }
}

/// A model read and ready to draw.
pub struct RigBody {
    pub rig: Arc<Rig>,
    /// Which of its clips does what.
    pub moves: Arc<Moves>,
    skin: Pixels,
    slots: Option<Pixels>,
    chart: Chart,
    /// How far its body, legs aside, reaches before its middle (blocks, at full size), and
    /// whether some of its skin glows (then not all of it does).
    pub front: f32,
    /// How far before and behind its middle its fore and hind feet stand.
    pub stance: (f32, f32),
    pub glows: bool,
    /// Its mesh and binds, once something wears it.
    drawn: Option<(Handle<Mesh>, Handle<SkinnedMeshInverseBindposes>)>,
    coats: Vec<(Coat, Handle<Image>)>,
}

/// Every model a species is drawn with, by its file's name.
#[derive(Resource, Default)]
pub struct Rigs(FxHashMap<String, RigBody>);

pub(crate) fn pixels(png: &[u8]) -> Result<Pixels, String> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| format!("its skin cannot be read: {e}"))?.to_rgba8();
    Ok(Pixels { width: image.width(), height: image.height(), data: image.into_raw() })
}

/// How far a body, legs aside, reaches before its middle (blocks, at full size), and how far
/// before and behind it its fore and hind feet stand.
pub fn reach(rig: &Rig) -> (f32, (f32, f32)) {
    let of_leg: Vec<bool> = (0..rig.bones.len()).map(|b| rig.legs.iter().any(|l| [l.upper, l.lower, l.foot, l.toe].contains(&b))).collect();
    let front = rig
        .mesh
        .positions
        .iter()
        .zip(rig.mesh.joints.iter().zip(&rig.mesh.weights))
        .filter(|(_, (joints, weights))| joints.iter().zip(*weights).all(|(&j, &w)| w < 0.3 || !of_leg[j as usize]))
        .map(|(p, _)| -p[2])
        .fold(0.0, f32::max);
    let toes = rig.legs.iter().map(|l| -rig.bones[l.toe].inverse_bind.inverse().w_axis.z);
    (front, toes.fold((0.0f32, 0.0f32), |(fore, hind), z| (fore.max(z), hind.max(-z))))
}

impl RigBody {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let rig = Rig::read(bytes)?;
        let moves = Moves::of(&rig)?;
        let skin = pixels(&rig.skin)?;
        let slots = rig.slots.as_deref().map(pixels).transpose()?;
        if let Some(slots) = &slots
            && (slots.width, slots.height) != (skin.width, skin.height)
        {
            return Err(format!("its slots are {}x{} texels and its skin {}x{}", slots.width, slots.height, skin.width, skin.height));
        }
        let chart = Chart::new(&rig, skin.width, skin.height);
        let (front, stance) = reach(&rig);
        let glows = rig.palette.iter().any(|s| s.glow > 0.0);
        Ok(Self { front, stance, glows, rig: Arc::new(rig), moves: Arc::new(moves), skin, slots, chart, drawn: None, coats: Vec::new() })
    }

    /// Its mesh and binds, made when first asked for.
    pub fn drawn(&mut self, meshes: &mut Assets<Mesh>, binds: &mut Assets<SkinnedMeshInverseBindposes>) -> (Handle<Mesh>, Handle<SkinnedMeshInverseBindposes>) {
        let rig = &self.rig;
        self.drawn
            .get_or_insert_with(|| {
                let inverse: Vec<Mat4> = rig.bones.iter().map(|b| b.inverse_bind).collect();
                (meshes.add(rig_mesh(rig)), binds.add(SkinnedMeshInverseBindposes::from(inverse)))
            })
            .clone()
    }

    /// The skin painted in `coat`.
    pub fn painted(&self, coat: &Coat) -> Pixels {
        coat::paint(&self.rig, &self.chart, &self.skin, self.slots.as_ref(), coat)
    }

    /// The skin in `coat`, painted the first time it is seen. A quarter of a millisecond or
    /// so, once for each coat.
    pub fn worn(&mut self, coat: Coat, images: &mut Assets<Image>) -> Handle<Image> {
        if let Some((_, image)) = self.coats.iter().find(|(c, _)| *c == coat) {
            return image.clone();
        }
        let painted = self.painted(&coat);
        let extent = Extent3d { width: painted.width, height: painted.height, depth_or_array_layers: 1 };
        let mut image = Image::new(extent, TextureDimension::D2, painted.data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: ImageFilterMode::Nearest, min_filter: ImageFilterMode::Nearest, ..default() });
        let image = images.add(image);
        self.coats.push((coat, image.clone()));
        image
    }
}

/// A rig's mesh as Bevy draws it.
pub(crate) fn rig_mesh(rig: &Rig) -> Mesh {
    let m = &rig.mesh;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uvs.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(m.joints.clone()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, m.weights.clone())
        .with_inserted_indices(Indices::U32(m.indices.clone()))
}

impl Rigs {
    /// Reads every model a species of `creatures` names. One missing or wrong is refused,
    /// saying which and why.
    pub fn load(assets: &Path, creatures: &CreatureRegistry) -> Result<Self, String> {
        let mut rigs = Self::default();
        for (_, species) in creatures.iter() {
            let Some(name) = species.def.body.rig.as_deref() else { continue };
            if rigs.0.contains_key(name) {
                continue;
            }
            let path = assets.join(FOLDER).join(format!("{name}.glb"));
            let said = |e: String| format!("{}: {e} (the body of {})", path.display(), species.def.name);
            let bytes = std::fs::read(&path).map_err(|e| said(e.to_string()))?;
            let body = RigBody::read(&bytes).map_err(said)?;
            if let Some(attack) = species.def.attack.as_ref().filter(|a| body.moves.attack(None, a.style).is_none()) {
                return Err(said(format!("no clip for its {} attack", attack.style.key())));
            }
            if matches!(species.def.movement.style, Style::Drifter | Style::Flier) && !body.moves.flies() {
                return Err(said("it flies, and has no clip `fly`".into()));
            }
            rigs.0.insert(name.to_owned(), body);
        }
        Ok(rigs)
    }

    pub fn get(&self, name: &str) -> Option<&RigBody> {
        self.0.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut RigBody> {
        self.0.get_mut(name)
    }
}
