//! People's bodies on the client: the wardrobe (`assets/models/people`, engine
//! `creature::people`) read at launch, and each person cut out of it to their look: one mesh
//! of what they wear, one material holding the colours it is drawn in, on one skin all share.
//! `creature_anim` moves them; villagers are put in the world by `creatures`, players by
//! `figures`.

use std::path::Path;
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Buffer, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use rustc_hash::FxHashMap;
use voxmar_engine::content::ContentFile;
use voxmar_engine::creature::coat::Pixels;
use voxmar_engine::creature::people::{Build, People, PersonLook, ROWS, tailor};
use voxmar_engine::creature::rig::Rig;

use crate::creature_anim::Moves;
use crate::creature_rig::{BodyLight, rig_mesh};

/// Where the wardrobe is, under the assets.
pub const FOLDER: &str = "models/people";

/// Colours a palette may have, and all a person's together (`person.wgsl`).
const SLOTS: usize = 32;
const COLOURS: usize = SLOTS * ROWS;

pub type PersonMaterial = ExtendedMaterial<StandardMaterial, PersonSkin>;

/// What a person is drawn with: the skin all people share, which says of each texel which
/// colour it is and how light a shade of it, and this one's colours.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PersonSkin {
    #[texture(100)]
    #[sampler(101)]
    pub slots: Handle<Image>,
    #[uniform(102)]
    pub light: BodyLight,
    #[storage(103, read_only, buffer)]
    pub atmosphere: Buffer,
    #[uniform(104)]
    pub colours: Colours,
}

/// A colour (sRGB) for each slot of the palette in each set of dyes worn, and how it shines.
#[derive(Clone, Debug, ShaderType)]
pub struct Colours {
    pub rows: [Vec4; COLOURS],
}

impl MaterialExtension for PersonSkin {
    fn fragment_shader() -> ShaderRef {
        "embedded://voxmar/person.wgsl".into()
    }
}

/// A person ready to draw and to move.
#[derive(Clone)]
pub struct Dressed {
    pub rig: Arc<Rig>,
    pub moves: Arc<Moves>,
    pub mesh: Handle<Mesh>,
    pub binds: Handle<SkinnedMeshInverseBindposes>,
    /// How large they are against the body as modelled.
    pub size: f32,
}

/// The wardrobe, and the callings' looks.
#[derive(Resource)]
pub struct Wardrobe {
    pub people: People,
    pub rig: Arc<Rig>,
    slots: Arc<Pixels>,
    image: Option<Handle<Image>>,
    /// Moves by manner.
    manners: FxHashMap<String, Arc<Moves>>,
    /// What is held at work, by its piece and the size of the hand that holds it.
    tools: Vec<(String, Build, Handle<Mesh>)>,
}

impl Wardrobe {
    /// Reads `people.ron` and the wardrobe, refusing data that asks for what is not in it.
    pub fn load(assets: &Path, files: &[ContentFile]) -> Result<Self, String> {
        let people = People::load(files)?;
        let path = assets.join(FOLDER).join("person.glb");
        let said = |e: String| format!("{}: {e}", path.display());
        let bytes = std::fs::read(&path).map_err(|e| said(e.to_string()))?;
        let rig = Rig::read(&bytes).map_err(said)?;
        if rig.palette.len() > SLOTS {
            return Err(said(format!("its palette has {} colours, of {SLOTS} at most", rig.palette.len())));
        }
        let slots = crate::creature_rig::pixels(rig.slots.as_deref().ok_or(said("it does not say which colour each texel is (`slots`)".into()))?)?;
        people.check(&rig)?;
        let mut manners = FxHashMap::default();
        for manner in people.kinds.values().map(|k| k.manner.clone()).chain([String::new()]) {
            let moves = Moves::with_manner(&rig, &manner).map_err(said)?;
            manners.insert(manner, Arc::new(moves));
        }
        Ok(Self { people, rig: Arc::new(rig), slots: Arc::new(slots), image: None, manners, tools: Vec::new() })
    }

    pub fn clip(&self, name: &str) -> Option<usize> {
        self.rig.clip(name)
    }

    fn moves(&self, manner: &str) -> Arc<Moves> {
        self.manners.get(manner).or_else(|| self.manners.get("")).cloned().unwrap_or_default()
    }

    /// Someone of this look, to be drawn by the CPU (`portraits`): their body, how it moves,
    /// and what it is coloured by.
    pub fn sitter(&self, look: &PersonLook) -> (Arc<Rig>, Arc<Moves>, Dyed) {
        let (rig, rows) = tailor(&self.rig, look);
        (Arc::new(rig), self.moves(&look.manner), Dyed { slots: self.slots.clone(), rows, colours: Box::new(self.colours(look)) })
    }

    /// Someone of this look, made to be drawn.
    pub fn dress(&self, look: &PersonLook, meshes: &mut Assets<Mesh>, binds: &mut Assets<SkinnedMeshInverseBindposes>) -> Dressed {
        let (rig, rows) = tailor(&self.rig, look);
        let inverse: Vec<Mat4> = rig.bones.iter().map(|b| b.inverse_bind).collect();
        let mesh = rig_mesh(&rig).with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, rows.iter().map(|&row| [f32::from(row), 0.0]).collect::<Vec<_>>());
        let moves = self.moves(&look.manner);
        Dressed { rig: Arc::new(rig), moves, mesh: meshes.add(mesh), binds: binds.add(SkinnedMeshInverseBindposes::from(inverse)), size: look.build.size }
    }

    /// The piece `name` by itself, as someone of `build` holds it: hung on their bones, it is
    /// where their hand is.
    pub fn tool(&mut self, name: &str, build: &Build, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>> {
        if let Some((.., mesh)) = self.tools.iter().find(|(n, b, _)| n == name && b == build) {
            return Some(mesh.clone());
        }
        self.rig.pieces.get(name)?;
        let look = PersonLook { build: *build, wear: vec![(name.to_owned(), 0)], dyes: vec![Default::default()], manner: String::new() };
        let (rig, rows) = tailor(&self.rig, &look);
        let mesh = meshes.add(rig_mesh(&rig).with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32, 0.0]; rows.len()]));
        self.tools.push((name.to_owned(), *build, mesh.clone()));
        Some(mesh)
    }

    /// The colours `look` is drawn in.
    pub fn colours(&self, look: &PersonLook) -> Colours {
        let mut rows = [Vec4::ONE; COLOURS];
        for (row, dyes) in look.dyes.iter().take(ROWS).enumerate() {
            for (slot, colour) in self.rig.palette.iter().enumerate() {
                let rgb = match (colour.rgb, colour.of) {
                    (Some(rgb), _) => Vec3::from(rgb.map(|c| f32::from(c) / 255.0)),
                    (None, Some(dye)) => Vec3::from(dyes[(dye as usize).min(dyes.len() - 1)].map(|c| f32::from(c) / 255.0)) * Vec3::from(colour.tint),
                    (None, None) => Vec3::splat(0.5),
                };
                rows[row * SLOTS + slot] = rgb.min(Vec3::ONE).extend(colour.shine);
            }
        }
        Colours { rows }
    }

    pub fn material(&mut self, look: &PersonLook, images: &mut Assets<Image>, atmosphere: &Buffer) -> PersonMaterial {
        let slots = &self.slots;
        let image = self.image.get_or_insert_with(|| {
            let extent = Extent3d { width: slots.width, height: slots.height, depth_or_array_layers: 1 };
            let mut image = Image::new(extent, TextureDimension::D2, slots.data.clone(), TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
            image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: ImageFilterMode::Nearest, min_filter: ImageFilterMode::Nearest, ..default() });
            images.add(image)
        });
        let extension = PersonSkin { slots: image.clone(), light: BodyLight::new(15, 0, false), atmosphere: atmosphere.clone(), colours: self.colours(look) };
        PersonMaterial { base: StandardMaterial { unlit: true, ..default() }, extension }
    }
}

/// The skin all people share, in one person's colours.
pub struct Dyed {
    slots: Arc<Pixels>,
    /// Which of their dyes each vertex is drawn in.
    rows: Vec<u8>,
    colours: Box<Colours>,
}

impl Dyed {
    /// The colour at `at` (0..1 across and down) of a face with `vertex` at a corner, 0 to
    /// 255 a channel: `person.wgsl`'s `texel`.
    pub fn texel(&self, at: Vec2, vertex: usize) -> [f32; 3] {
        let s = &self.slots;
        let (x, y) = ((at.x * s.width as f32) as u32, (at.y * s.height as f32) as u32);
        let i = ((y.min(s.height - 1) * s.width + x.min(s.width - 1)) * 4) as usize;
        let shade = f32::from(s.data[i + 1]) / 128.0;
        let base = self.colours.rows[usize::from(self.rows[vertex]) * SLOTS + usize::from(s.data[i]).min(SLOTS - 1)].truncate();
        let (dark, light) = ((1.0 - shade).clamp(0.0, 1.0), (shade - 1.0).clamp(0.0, 1.0));
        let mixed = (base * shade + light * 0.10) * (Vec3::ONE + dark * Vec3::new(-0.10, -0.03, 0.14) + light * Vec3::new(0.06, 0.0, -0.12));
        (mixed.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array()
    }
}
