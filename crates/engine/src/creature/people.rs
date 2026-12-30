//! People: how they are built and what they wear (`people.ron`, docs/models.md "People").
//!
//! Everyone is one modelled body with one skeleton and a wardrobe of pieces on it
//! (`assets/models/people`, read as a [`Rig`]). A [`PersonLook`] is one person's: a build, the
//! pieces they wear, and the dyes those are drawn in. [`tailor`] cuts it out of the wardrobe:
//! a mesh of what shows, fitted to the build. A villager's look comes from their calling,
//! their genes and their seed ([`People::villager`]); a player's from their name and what they
//! wear ([`People::player`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Affine3A, Mat4, Vec3};
use serde::Deserialize;

use super::rig::{Bone, Rig, RigMesh};
use super::skin::Marking;
use super::{mix, unit_from};
use crate::content::ContentFile;
use crate::genes::Traits;

pub const FILE: &str = "people.ron";

/// What a palette's colours are `of` for people, in the model's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
pub enum Dye {
    Shirt,
    Trousers,
    Leather,
    Hair,
    Hat,
    Apron,
    Skin,
    Iris,
    Metal,
    Trim,
}

pub const DYES: usize = 10;
/// How many sets of dyes one person may wear: their own, and one for each thing worn or held
/// that brings its own.
pub const ROWS: usize = 8;

pub type Dyes = [[u8; 3]; DYES];

/// How the body is built, as shares of the one modelled.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Build {
    /// How often it is drawn among a kind's builds.
    pub share: f32,
    /// All of it, before its genes' height.
    pub size: f32,
    pub legs: f32,
    pub trunk: f32,
    pub arms: f32,
    /// How broad it is at the shoulders and the hips, and how thick at the belly, the chest
    /// and the limbs.
    pub shoulders: f32,
    pub hips: f32,
    pub belly: f32,
    pub chest: f32,
    pub limbs: f32,
    pub head: f32,
}

impl Default for Build {
    fn default() -> Self {
        Self { share: 1.0, size: 1.0, legs: 1.0, trunk: 1.0, arms: 1.0, shoulders: 1.0, hips: 1.0, belly: 1.0, chest: 1.0, limbs: 1.0, head: 1.0 }
    }
}

/// A piece worn: its name alone, or with dyes of its own.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub piece: String,
    #[serde(default)]
    pub dyes: BTreeMap<Dye, [u8; 3]>,
    /// How often it is drawn among the choices for its place.
    #[serde(default = "one")]
    pub share: f32,
}

fn one() -> f32 {
    1.0
}

/// A place on the body and what may be worn there, one of them drawn; a piece named `""` is
/// nothing.
pub type Choice = Vec<Piece>;

/// The two figures people come in, and what is particular to each.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Figure {
    pub share: f32,
    pub builds: Vec<Build>,
    pub hair: Choice,
    #[serde(default)]
    pub beard: Choice,
    /// Features laid over the body's own.
    #[serde(default)]
    pub face: Choice,
}

/// What a calling's people are like.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    /// Whose clips they move with where the wardrobe has them: `elder`, `guard`, `child`.
    #[serde(default)]
    pub manner: String,
    /// The one build they all have, over their figure's.
    #[serde(default)]
    pub build: Option<Build>,
    /// Bare of hair and of their figure's: a monster's body is a piece itself.
    #[serde(default)]
    pub bare: bool,
    /// What anyone of them wears, and what only one figure of them does (by its name).
    #[serde(default)]
    pub wear: Vec<Choice>,
    #[serde(default)]
    pub figures: BTreeMap<String, Vec<Choice>>,
    /// Hair or beards in place of their figure's (by its name).
    #[serde(default)]
    pub hair: BTreeMap<String, Choice>,
    #[serde(default)]
    pub beard: Option<Choice>,
    #[serde(default)]
    pub dyes: BTreeMap<Dye, [u8; 3]>,
    /// What is in their hand going about.
    #[serde(default)]
    pub holds: Option<String>,
    /// What they do where they work: a clip, and what blocks it is done at (any of these
    /// tags or names, within reach before them); the first that fits.
    #[serde(default)]
    pub works: Vec<Work>,
    /// Their clothes are their calling's, whatever the people: a guard's, a baker's whites.
    #[serde(default)]
    pub uniform: bool,
    /// The clip they greet with, over their people's.
    #[serde(default)]
    pub greets: Option<String>,
    /// How many of their walks they have a full basket in their arms on, 0 ..= 1.
    #[serde(default)]
    pub loads: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    pub clip: String,
    #[serde(default)]
    pub at: Vec<String>,
}

/// How a people dress (a family's `dress` in `cultures.ron`): the colours of their cloth,
/// and their own way with a garment.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Folk {
    pub shirts: Vec<[u8; 3]>,
    pub trousers: Vec<[u8; 3]>,
    /// Bands, sashes and trims; a town's guards wear the first two.
    pub trims: Vec<[u8; 3]>,
    /// What they wear for a garment others do: one of these for the piece named.
    pub swaps: BTreeMap<String, Choice>,
    /// What any of them wears besides, one of each choice.
    pub wear: Vec<Choice>,
    /// The clip they greet with; a wave if none.
    pub greets: Option<String>,
    /// What they are called, in English and Japanese (the family's `title`).
    #[serde(skip)]
    pub title: (String, String),
}

/// As much of `cultures.ron` as is read here: worldgen reads the rest.
#[derive(Deserialize)]
struct CulturesFile {
    #[serde(default)]
    families: Vec<FamilyDress>,
}

#[derive(Deserialize)]
struct FamilyDress {
    name: String,
    #[serde(default)]
    title: (String, String),
    #[serde(default)]
    dress: Folk,
}

pub const CULTURES: &str = "cultures.ron";

/// How an item worn or carried on the arm is drawn.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Worn {
    pub piece: String,
    #[serde(default)]
    pub dyes: BTreeMap<Dye, [u8; 3]>,
}

/// What players are drawn in, by their name.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerDress {
    pub skins: Vec<[u8; 3]>,
    pub shirts: Vec<[u8; 3]>,
    pub trousers: Vec<[u8; 3]>,
    pub hair: Vec<[u8; 3]>,
    pub wear: Vec<Choice>,
}

/// `people.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct People {
    pub figures: BTreeMap<String, Figure>,
    pub kinds: BTreeMap<String, Kind>,
    pub irises: Vec<[u8; 3]>,
    /// The dyes of what no gene or calling colours.
    pub dyes: BTreeMap<Dye, [u8; 3]>,
    /// Trims, for scarves, patches and pouches, one drawn by each.
    pub trims: Vec<[u8; 3]>,
    pub worn: BTreeMap<String, Worn>,
    pub player: PlayerDress,
    /// Every people's dress, by its family's name, in the order the packages give them.
    #[serde(skip)]
    pub folk: Vec<(String, Folk)>,
}

/// One person's look. Two alike share what is made for them.
#[derive(Clone, Debug, PartialEq)]
pub struct PersonLook {
    pub build: Build,
    /// Each piece worn, and which of `dyes` it is drawn in.
    pub wear: Vec<(String, u8)>,
    pub dyes: Vec<Dyes>,
    pub manner: String,
}

impl PersonLook {
    /// Puts on (or takes up) a piece with dyes of its own.
    pub fn put_on(&mut self, piece: &str, dyes: &BTreeMap<Dye, [u8; 3]>) {
        if piece.is_empty() || self.wear.iter().any(|(p, _)| p == piece) {
            return;
        }
        let mut own = self.dyes[0];
        for (dye, rgb) in dyes {
            own[*dye as usize] = *rgb;
        }
        let row = match self.dyes.iter().position(|d| *d == own) {
            Some(row) => row,
            None if self.dyes.len() < ROWS => {
                self.dyes.push(own);
                self.dyes.len() - 1
            }
            None => 0,
        };
        self.wear.push((piece.to_owned(), row as u8));
    }
}

/// A name's own number, the same on every machine.
pub fn name_hash(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// One of `choices` by their shares.
fn draw<T>(choices: &[T], share: impl Fn(&T) -> f32, roll: f32) -> Option<&T> {
    let whole: f32 = choices.iter().map(&share).sum();
    let mut at = roll * whole;
    for choice in choices {
        at -= share(choice);
        if at < 0.0 {
            return Some(choice);
        }
    }
    choices.last()
}

impl People {
    /// Reads every package's file in order; a later one's kinds and worn items are added to
    /// (or replace) the earlier ones', and the rest of it replaces theirs.
    pub fn load(files: &[ContentFile]) -> Result<Self, String> {
        let mut all: Option<People> = None;
        for file in files.iter().filter(|f| f.name == FILE) {
            let mut next: People = ron::from_str(&file.source).map_err(|e| format!("{}/{FILE}: {e}", file.package))?;
            if let Some(before) = all.take() {
                for (name, kind) in before.kinds {
                    next.kinds.entry(name).or_insert(kind);
                }
                for (name, worn) in before.worn {
                    next.worn.entry(name).or_insert(worn);
                }
            }
            all = Some(next);
        }
        let mut all = all.ok_or(format!("no package gives {FILE}"))?;
        for file in files.iter().filter(|f| f.name == CULTURES) {
            let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
            let read: CulturesFile = options.from_str(&file.source).map_err(|e| format!("{}/{CULTURES}: {e}", file.package))?;
            for mut f in read.families {
                f.dress.title = f.title;
                match all.folk.iter_mut().find(|(name, _)| *name == f.name) {
                    Some(before) => before.1 = f.dress,
                    None => all.folk.push((f.name, f.dress)),
                }
            }
        }
        Ok(all)
    }

    /// The number a family's people go by in views of them, from 1; 0 for none.
    pub fn folk_number(&self, family: &str) -> u8 {
        self.folk.iter().position(|(name, _)| name == family).map_or(0, |i| (i + 1).min(255) as u8)
    }

    /// The people a view of one of them says by its number.
    pub fn folk_of(&self, number: u8) -> Option<&Folk> {
        self.folk.get(usize::from(number).checked_sub(1)?).map(|(_, folk)| folk)
    }

    /// The clip someone of `kind`, one of the people `folk`, greets with, if not a wave.
    pub fn greeting(&self, kind: &str, folk: u8) -> Option<&str> {
        self.kinds.get(kind).and_then(|k| k.greets.as_deref()).or_else(|| self.folk_of(folk)?.greets.as_deref())
    }

    /// Whether every piece and clip named is in the wardrobe.
    pub fn check(&self, wardrobe: &Rig) -> Result<(), String> {
        let piece = |name: &str, whose: &str| if name.is_empty() || wardrobe.pieces.contains_key(name) { Ok(()) } else { Err(format!("{FILE}: {whose} wears `{name}`, which the wardrobe has not")) };
        if self.figures.is_empty() || self.irises.is_empty() || self.trims.is_empty() {
            return Err(format!("{FILE}: it gives no figures, irises or trims"));
        }
        for (name, figure) in &self.figures {
            if figure.builds.is_empty() || figure.hair.is_empty() {
                return Err(format!("{FILE}: the figure `{name}` has no build or no hair"));
            }
            for p in figure.hair.iter().chain(&figure.beard).chain(&figure.face) {
                piece(&p.piece, name)?;
            }
        }
        for (name, kind) in &self.kinds {
            let hair = kind.hair.values().flatten().chain(kind.beard.iter().flatten());
            for p in kind.wear.iter().chain(kind.figures.values().flatten()).flatten().chain(hair) {
                piece(&p.piece, name)?;
            }
            piece(kind.holds.as_deref().unwrap_or(""), name)?;
            for work in &kind.works {
                if wardrobe.clip(&work.clip).is_none() {
                    return Err(format!("{FILE}: `{name}` works by the clip `{}`, which there is not", work.clip));
                }
            }
            if let Some(figure) = kind.figures.keys().chain(kind.hair.keys()).find(|f| !self.figures.contains_key(*f)) {
                return Err(format!("{FILE}: `{name}` names a figure `{figure}`, which there is not"));
            }
        }
        for (item, worn) in &self.worn {
            piece(&worn.piece, item)?;
        }
        for (name, folk) in &self.folk {
            for garment in folk.swaps.keys() {
                piece(garment, name)?;
            }
            for p in folk.swaps.values().chain(&folk.wear).flatten() {
                piece(&p.piece, name)?;
            }
        }
        for greets in self.kinds.values().filter_map(|k| k.greets.as_deref()).chain(self.folk.iter().filter_map(|(_, f)| f.greets.as_deref())) {
            if wardrobe.clip(greets).is_none() {
                return Err(format!("{FILE}: someone greets by the clip `{greets}`, which there is not"));
            }
        }
        let p = &self.player;
        for (name, list) in [("skins", &p.skins), ("shirts", &p.shirts), ("trousers", &p.trousers), ("hair", &p.hair)] {
            if list.is_empty() {
                return Err(format!("{FILE}: the player's `{name}` is empty"));
            }
        }
        for p in p.wear.iter().flatten() {
            piece(&p.piece, "the player")?;
        }
        Ok(())
    }

    fn base(&self) -> Dyes {
        let mut dyes = [[128; 3]; DYES];
        for (dye, rgb) in &self.dyes {
            dyes[*dye as usize] = *rgb;
        }
        dyes
    }

    /// The look of one of `kind`, its body's `colours` (shirt, trousers, leather, hair, hat,
    /// apron) as its genes show them, `seed` its own, one of the people `folk`
    /// ([`People::folk_number`]).
    pub fn villager(&self, kind: &str, colours: &[[u8; 3]], traits: &Traits, seed: u32, folk: u8) -> Option<PersonLook> {
        let def = self.kinds.get(kind)?;
        let roll = |salt: u64| unit_from(mix(u64::from(seed), 7000 + salt));
        let mut dyes = self.base();
        for (dye, rgb) in &def.dyes {
            dyes[*dye as usize] = *rgb;
        }
        let mut own = colours.to_vec();
        for &(index, rgb) in &traits.colours {
            if let Some(colour) = own.get_mut(index as usize) {
                *colour = rgb;
            }
        }
        for (dye, rgb) in [Dye::Shirt, Dye::Trousers, Dye::Leather, Dye::Hair, Dye::Hat, Dye::Apron].into_iter().zip(&own) {
            if !def.dyes.contains_key(&dye) {
                dyes[dye as usize] = *rgb;
            }
        }
        if !def.dyes.contains_key(&Dye::Iris) {
            dyes[Dye::Iris as usize] = self.irises[(roll(1) * self.irises.len() as f32) as usize % self.irises.len()];
        }
        if !def.dyes.contains_key(&Dye::Trim) {
            dyes[Dye::Trim as usize] = self.trims[(roll(2) * self.trims.len() as f32) as usize % self.trims.len()];
        }
        for marking in &traits.markings {
            match marking {
                Marking::Hood { colour } => dyes[Dye::Skin as usize] = *colour,
                Marking::Saddle { colour } => dyes[Dye::Trim as usize] = *colour,
                _ => {}
            }
        }
        let folk = self.folk_of(folk).filter(|_| !def.bare);
        if let Some(folk) = folk {
            let mut take = |dye: Dye, from: &[[u8; 3]], at: usize| {
                if let Some(rgb) = from.get(at) {
                    dyes[dye as usize] = *rgb;
                }
            };
            let any = |from: &[[u8; 3]], salt: u64| (roll(salt) * from.len() as f32) as usize;
            if def.uniform {
                take(Dye::Trim, &folk.trims, 0);
                take(Dye::Apron, &folk.trims, 1);
            } else {
                // Most of what they wear is woven here.
                if roll(40) < 0.75 {
                    take(Dye::Shirt, &folk.shirts, any(&folk.shirts, 41));
                }
                if roll(42) < 0.75 {
                    take(Dye::Trousers, &folk.trousers, any(&folk.trousers, 43));
                }
                take(Dye::Trim, &folk.trims, any(&folk.trims, 44));
            }
        }
        let figures: Vec<_> = self.figures.iter().collect();
        let (figure_name, figure) = *draw(&figures, |(_, f)| f.share, roll(3))?;
        let build = def.build.or_else(|| draw(&figure.builds, |b| b.share, roll(4)).copied()).unwrap_or_default();
        let mut look = PersonLook { build, wear: Vec::new(), dyes: vec![dyes], manner: def.manner.clone() };
        if !def.bare {
            look.wear.push(("body".into(), 0));
            let hair = def.hair.get(figure_name).unwrap_or(&figure.hair);
            let beard = if figure.beard.is_empty() { &figure.beard } else { def.beard.as_ref().unwrap_or(&figure.beard) };
            for (i, choice) in [hair, beard, &figure.face].into_iter().enumerate() {
                if let Some(p) = draw(choice, |p| p.share, roll(10 + i as u64)) {
                    look.put_on(&p.piece, &p.dyes);
                }
            }
        }
        let besides = folk.into_iter().filter(|_| !def.uniform).flat_map(|f| &f.wear);
        for (i, choice) in def.wear.iter().chain(def.figures.get(figure_name).into_iter().flatten()).chain(besides).enumerate() {
            let Some(mut p) = draw(choice, |p| p.share, roll(20 + i as u64)) else { continue };
            // Their people's way with it, if they have one.
            if let Some(own) = folk.and_then(|f| f.swaps.get(&p.piece))
                && let Some(own) = draw(own, |p| p.share, roll(50 + i as u64))
            {
                p = own;
            }
            look.put_on(&p.piece, &p.dyes);
        }
        Some(look)
    }

    /// The look of the player called `name`, wearing `worn` (items' names, shields too).
    pub fn player<'a>(&self, name: &str, worn: impl IntoIterator<Item = &'a str>) -> PersonLook {
        let own = name_hash(name);
        let roll = |salt: u64| unit_from(mix(own, 7000 + salt));
        // The same draws a player's colours were always made by.
        let pick = |list: &[[u8; 3]], salt: u64| list[(mix(own, salt) % list.len() as u64) as usize];
        let p = &self.player;
        let mut dyes = self.base();
        dyes[Dye::Shirt as usize] = pick(&p.shirts, 1);
        dyes[Dye::Trousers as usize] = pick(&p.trousers, 2);
        dyes[Dye::Hair as usize] = pick(&p.hair, 3);
        dyes[Dye::Skin as usize] = pick(&p.skins, 4);
        dyes[Dye::Iris as usize] = pick(&self.irises, 5);
        dyes[Dye::Trim as usize] = pick(&self.trims, 6);
        let figures: Vec<_> = self.figures.values().collect();
        let figure = draw(&figures, |f| f.share, roll(3));
        let build = figure.and_then(|f| draw(&f.builds, |b| b.share, roll(4)).copied()).unwrap_or_default();
        let mut look = PersonLook { build, wear: vec![("body".into(), 0)], dyes: vec![dyes], manner: String::new() };
        for (i, choice) in figure.into_iter().flat_map(|f| [&f.hair, &f.beard, &f.face]).chain(&p.wear).enumerate() {
            if let Some(p) = draw(choice, |p| p.share, roll(10 + i as u64)) {
                look.put_on(&p.piece, &p.dyes);
            }
        }
        for item in worn {
            if let Some(worn) = self.worn_as(item) {
                look.put_on(&worn.piece, &worn.dyes);
            }
        }
        look
    }

    /// How `item` (its name, with or without its package) is drawn worn.
    pub fn worn_as(&self, item: &str) -> Option<&Worn> {
        self.worn.get(item).or_else(|| self.worn.get(item.split_once(':')?.1))
    }
}

/// Whether what a piece hides (`by`: a part, or how its name begins; `*/` for any piece's)
/// covers `part`.
fn hides(by: &str, part: &str) -> bool {
    match by.strip_prefix("*/") {
        Some(by) => part.split_once('/').is_some_and(|(_, part)| part.starts_with(by)),
        None => part.starts_with(by),
    }
}

/// The body someone has: the wardrobe's skeleton fitted to their build, the mesh of what they
/// wear and shows, and for each of its vertices which of their dyes it is drawn in.
pub fn tailor(wardrobe: &Rig, look: &PersonLook) -> (Rig, Vec<u8>) {
    let covers = |piece: &str| wardrobe.pieces.get(piece).into_iter().flatten().map(String::as_str);
    // What is wholly covered (a tunic under a mail shirt) hides nothing itself.
    let shows = |piece: &str| {
        let over: Vec<&str> = look.wear.iter().filter(|(p, _)| p != piece).flat_map(|(p, _)| covers(p)).collect();
        wardrobe.mesh.parts.iter().any(|(part, _)| part.split_once('/').is_some_and(|(p, _)| p == piece) && !over.iter().any(|by| hides(by, part)))
    };
    let hidden: Vec<&str> = look.wear.iter().filter(|(p, _)| shows(p)).flat_map(|(p, _)| covers(p)).collect();
    let mut mesh = RigMesh { min: Vec3::MAX, max: Vec3::MIN, ..Default::default() };
    let mut rows = Vec::new();
    let from = &wardrobe.mesh;
    let mut moved = vec![u32::MAX; from.positions.len()];
    let fitted = fit(wardrobe, &look.build);
    for (name, range) in &from.parts {
        let Some((piece, _)) = name.split_once('/') else { continue };
        let Some(&(_, row)) = look.wear.iter().find(|(p, _)| p == piece) else { continue };
        if hidden.iter().any(|by| hides(by, name)) {
            continue;
        }
        let begins = mesh.indices.len();
        for &i in &from.indices[range.clone()] {
            let i = i as usize;
            if moved[i] == u32::MAX {
                moved[i] = mesh.positions.len() as u32;
                let p = fitted.point(from, i);
                (mesh.min, mesh.max) = (mesh.min.min(p), mesh.max.max(p));
                mesh.positions.push(p.to_array());
                mesh.normals.push(from.normals[i]);
                mesh.uvs.push(from.uvs[i]);
                mesh.joints.push(from.joints[i]);
                mesh.weights.push(from.weights[i]);
                rows.push(row);
            }
            mesh.indices.push(moved[i]);
        }
        mesh.parts.push((name.clone(), begins..mesh.indices.len()));
    }
    let bones: Vec<Bone> = wardrobe.bones.iter().zip(&fitted.bones).map(|(b, f)| Bone { rest: super::pose::Local { place: f.place, ..b.rest }, inverse_bind: f.inverse, ..b.clone() }).collect();
    let fit = wardrobe.bones.iter().zip(&fitted.bones).map(|(b, f)| (b.rest.place, f.place, f.moves)).collect();
    let rig = Rig {
        mesh,
        bones,
        clips: Arc::clone(&wardrobe.clips),
        legs: wardrobe.legs.clone(),
        palette: Vec::new(),
        skin: Vec::new(),
        slots: None,
        neck: wardrobe.neck.clone(),
        spine: wardrobe.spine.clone(),
        tail: wardrobe.tail.clone(),
        ears: wardrobe.ears.clone(),
        some: Vec::new(),
        pieces: BTreeMap::new(),
        fit,
    };
    (rig, rows)
}

struct FittedBone {
    /// Where it was and is, in model space, and how what follows it grows across (x and z)
    /// and along (y).
    was: Vec3,
    at: Vec3,
    grows: Vec3,
    place: Vec3,
    inverse: Mat4,
    moves: f32,
}

struct Fitted {
    bones: Vec<FittedBone>,
}

impl Fitted {
    fn point(&self, mesh: &RigMesh, vertex: usize) -> Vec3 {
        let p = Vec3::from(mesh.positions[vertex]);
        let mut out = Vec3::ZERO;
        for (&joint, &weight) in mesh.joints[vertex].iter().zip(&mesh.weights[vertex]) {
            if weight > 0.0 {
                let b = &self.bones[joint as usize];
                out += weight * (b.at + (p - b.was) * b.grows);
            }
        }
        out
    }
}

/// The skeleton at rest for `build`: people stand with every limb hanging, so a bone's length
/// is up and down and its thickness across.
fn fit(rig: &Rig, build: &Build) -> Fitted {
    let b = build;
    let rest: Vec<Affine3A> = rig.rest().globals(rig);
    let at = |name: &str| rig.bone(name).map(|i| Vec3::from(rest[i].translation));
    let (pelvis, hip, ankle) = (at("pelvis").unwrap_or(Vec3::ZERO), at("thigh_l").unwrap_or(Vec3::ZERO), at("foot_l").unwrap_or(Vec3::ZERO));
    // The hips stand as high as the legs carry them.
    let feet = b.limbs.clamp(0.9, 1.1);
    let hips = ankle.y * feet + (hip.y - ankle.y) * b.legs + (pelvis.y - hip.y) * b.trunk;
    let mut bones: Vec<FittedBone> = Vec::with_capacity(rig.bones.len());
    for (i, bone) in rig.bones.iter().enumerate() {
        let was = Vec3::from(rest[i].translation);
        let name = bone.name.as_str();
        let stem = name.strip_suffix("_l").or_else(|| name.strip_suffix("_r")).unwrap_or(name);
        let (thick, long) = match stem {
            "root" => (1.0, 1.0),
            "pelvis" => (b.hips, b.trunk),
            "spine1" | "spine2" => (b.belly, b.trunk),
            "chest" => (b.chest, b.trunk),
            "neck" => (b.limbs, 1.0),
            "clav" => (b.shoulders, 1.0),
            "arm" | "fore" => (b.limbs, b.arms),
            "thigh" | "shin" => (b.limbs, b.legs),
            "foot" | "toe" => (feet, feet),
            "hand" | "fingers" | "grip" | "shield" => (b.arms, b.arms),
            "cape1" | "cape2" | "cape3" => (b.shoulders, (b.trunk + b.legs) / 2.0),
            _ => (b.head, b.head),
        };
        let grows = Vec3::new(if stem == "chest" { b.shoulders.max(thick) } else { thick }, long, thick);
        let place = match bone.parent {
            None => was,
            Some(_) if stem == "pelvis" => Vec3::new(was.x, hips, was.z),
            Some(p) => {
                let by = was - bones[p].was;
                let by = match stem {
                    // Hung as wide as the shoulders and the hips are.
                    "clav" | "arm" => Vec3::new(by.x * b.shoulders, by.y, by.z),
                    "thigh" => Vec3::new(by.x * (0.5 + 0.5 * b.hips), by.y * b.trunk, by.z),
                    // Limbs lengthen along themselves.
                    "fore" | "hand" | "fingers" | "grip" | "shield" => by * b.arms,
                    "shin" | "foot" => by * b.legs,
                    "cape1" => Vec3::new(by.x, by.y * b.trunk, by.z * b.chest),
                    _ => by * bones[p].grows,
                };
                bones[p].at + by
            }
        };
        let parent = bone.parent.map_or(Vec3::ZERO, |p| bones[p].at);
        // The bones' own axes at rest are the model's, turned; a place in a parent's frame is
        // turned with it.
        let above = bone.parent.map_or(glam::Quat::IDENTITY, |p| rest[p].to_scale_rotation_translation().1);
        let turn = rest[i].to_scale_rotation_translation().1;
        let moves = if stem == "pelvis" { b.legs } else if stem == "root" { 1.0 } else { b.head };
        bones.push(FittedBone { was, at: place, grows, place: above.inverse() * (place - parent), inverse: Mat4::from_rotation_translation(turn, place).inverse(), moves });
    }
    Fitted { bones }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::rig::skinned;

    fn read(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(name)).unwrap()
    }

    fn shipped() -> (People, Rig) {
        let source = String::from_utf8(read("content/base/people.ron")).unwrap();
        let cultures = String::from_utf8(read("content/base/cultures.ron")).unwrap();
        let file = |name: &str, source| ContentFile { package: "base".into(), name: name.into(), source };
        let people = People::load(&[file(FILE, source), file(CULTURES, cultures)]).unwrap();
        (people, Rig::read(&read("models/people/person.glb")).unwrap())
    }

    const COLOURS: [[u8; 3]; 6] = [[200, 188, 158], [92, 74, 56], [60, 48, 40], [84, 60, 42], [206, 176, 98], [96, 70, 46]];

    /// Everything the data dresses people in is in the wardrobe, and everyone dressed from it
    /// stands on the ground, in one piece and few enough triangles for a crowd.
    #[test]
    fn everyone_is_dressed_and_stands_on_the_ground() {
        let (people, wardrobe) = shipped();
        people.check(&wardrobe).unwrap();
        for kind in people.kinds.keys() {
            for seed in 0..40 {
                let look = people.villager(kind, &COLOURS, &Traits::default(), seed, 0).unwrap();
                assert!(look.dyes.len() <= ROWS);
                let (rig, rows) = tailor(&wardrobe, &look);
                let m = &rig.mesh;
                assert_eq!(rows.len(), m.positions.len());
                assert!(m.indices.len() / 3 < 4200, "a {kind} has {} triangles", m.indices.len() / 3);
                assert!(m.min.y.abs() < 0.03, "a {kind} stands {} off the ground: {:?}", m.min.y, look.build);
                let globals = rig.rest().globals(&rig);
                for v in (0..m.positions.len()).step_by(97) {
                    assert!(skinned(&rig, &globals, v).distance(m.positions[v].into()) < 3e-3, "a {kind}'s vertex {v} moves at rest");
                }
            }
        }
    }

    /// No two of a calling are alike: of forty, nearly all look their own way.
    #[test]
    fn no_two_in_a_square_look_the_same() {
        let (people, _) = shipped();
        for kind in ["villager", "farmer", "trader"] {
            let looks: Vec<PersonLook> = (0..40).map(|seed| people.villager(kind, &COLOURS, &Traits::default(), seed, 0).unwrap()).collect();
            let alike = looks.iter().enumerate().filter(|(i, a)| looks[..*i].contains(a)).count();
            assert!(alike <= 6, "{alike} of forty {kind}s look like another");
        }
    }

    /// Each people dress their own way: a crowd of each differs from every other's by what
    /// is worn, and all of it still stands on the ground, few enough triangles for a crowd.
    #[test]
    fn every_people_dress_their_own_way() {
        let (people, wardrobe) = shipped();
        assert!(people.folk.len() >= 15, "only {} peoples", people.folk.len());
        let crowd = |folk: u8| -> Vec<PersonLook> { ["villager", "farmer", "trader", "elder"].iter().flat_map(|k| (0..12).map(move |seed| (k, seed))).map(|(k, seed)| people.villager(k, &COLOURS, &Traits::default(), seed, folk).unwrap()).collect() };
        let shirts = |crowd: &[PersonLook]| crowd.iter().map(|l| (l.wear.clone(), l.dyes[0][Dye::Shirt as usize])).collect::<Vec<_>>();
        let plain = shirts(&crowd(0));
        for (i, (name, folk)) in people.folk.iter().enumerate() {
            let looks = crowd(i as u8 + 1);
            assert_eq!(people.folk_number(name), i as u8 + 1);
            assert!(folk.trims.len() >= 2, "{name}: its guards have no colours");
            let changed = shirts(&looks).iter().zip(&plain).filter(|(a, b)| a != b).count();
            assert!(changed * 2 > plain.len(), "{name}: only {changed} of {} dress otherwise than anywhere", plain.len());
            for look in &looks {
                let (rig, _) = tailor(&wardrobe, look);
                assert!(rig.mesh.min.y.abs() < 0.03 && rig.mesh.indices.len() / 3 < 4200, "{name}: {} triangles, {} off the ground: {:?}", rig.mesh.indices.len() / 3, rig.mesh.min.y, look.wear);
                assert!(rig.mesh.parts.iter().any(|(p, _)| p.starts_with("body/head")), "{name}: no head");
            }
        }
    }

    /// Armour goes over clothes and hides what is under it; a helmet leaves no hair through
    /// it; and what is worn brings its own metal.
    #[test]
    fn what_a_player_wears_shows_and_hides_what_is_under_it() {
        let (people, wardrobe) = shipped();
        let bare = tailor(&wardrobe, &people.player("Ada", [])).0;
        assert!(bare.mesh.parts.iter().any(|(p, _)| p.starts_with("tunic/") || p.starts_with("shirt/")), "a player with nothing on wears no shirt");
        let mut metals = Vec::new();
        for item in people.worn.keys() {
            let look = people.player("Ada", [item.as_str()]);
            let piece = &people.worn[item].piece;
            let (rig, _) = tailor(&wardrobe, &look);
            assert!(rig.mesh.parts.iter().any(|(p, _)| p.split_once('/').unwrap().0 == piece), "{item} does not show");
            metals.push(look.dyes.last().unwrap()[Dye::Metal as usize]);
        }
        metals.sort();
        metals.dedup();
        assert!(metals.len() >= 3, "every metal looks the same: {metals:?}");
        let (helmed, _) = tailor(&wardrobe, &people.player("Ada", ["base:chainmail_coif"]));
        assert!(!helmed.mesh.parts.iter().any(|(p, _)| p.starts_with("hair_") && p.contains("/top")), "hair through a helmet");
    }

    #[test]
    fn what_hides_what() {
        assert!(hides("body/arm", "body/arm_r") && !hides("body/arm", "body/head"));
        assert!(hides("*/top", "hair_short/top_fringe") && !hides("*/top", "hair_short/low"));
    }

    /// A player's look is the same every time they come, and players differ.
    #[test]
    fn a_name_gives_its_own_look_every_time() {
        let (people, _) = shipped();
        assert_eq!(people.player("Ada", []), people.player("Ada", []));
        let names = ["Ada", "Bo", "Cy", "Di", "Ed", "Flo", "Gus", "Hal"];
        let shirts: std::collections::BTreeSet<[u8; 3]> = names.iter().map(|n| people.player(n, []).dyes[0][Dye::Shirt as usize]).collect();
        assert!(shirts.len() >= 3, "eight names wore only {} shirts", shirts.len());
    }
}
