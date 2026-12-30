//! The block texture array: which of its layers each block texture shows. A block's mesh names
//! a texture by its number in the registry, and the layer table (`render::layer_table`) says
//! which layer that is, so textures that look alike share one layer: a fruit tree's leaves are
//! its plain cousin's under other fruit, a dyed cloth every other in another colour. Graphics cards hold only so many layers (2048 on many),
//! so what a pack can do without (drawings larger than a block, other drawings) is left out
//! when they run short, and a texture there is no room for at all shows a picture that says so.
//! The game and the test of the budget both build it here: what is counted is what is drawn.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};

use bevy::prelude::*;
use voxmar_engine::block::{BlockId, BlockRegistry, RenderKind, Tint};
use voxmar_engine::coords::Face;

use crate::render::{Animation, LayerInfo, Variants};
use crate::textures::{self, Rgba, Source};

/// The most layers a texture array may have on the least of the cards the game runs on
/// (Metal and Direct3D 12), for what cannot ask the card itself.
#[cfg(test)]
const LAYERS: usize = 2048;

/// The block texture array and what the shaders know of each block texture.
pub struct BlockLayers {
    /// The array's layers, all of one size.
    pub textures: Vec<Rgba>,
    /// By the texture's number in the registry.
    pub layers: Vec<LayerInfo>,
}

impl BlockLayers {
    /// Each texture in a layer of its own with nothing more to it, for tests.
    #[cfg(test)]
    pub fn plain(textures: Vec<Rgba>) -> Self {
        let layers = (0..textures.len() as u16).map(|at| LayerInfo { at, ..default() }).collect();
        Self { textures, layers }
    }

    /// What the registry's texture `number` looks like, dyed, without its overlay.
    pub fn texture(&self, number: u16) -> Rgba {
        let LayerInfo { at, dye, .. } = self.layers[number as usize];
        let drawn = self.textures[at as usize].clone();
        dye.map_or(drawn.clone(), |dye| drawn.multiplied(dye))
    }
}

/// The array's layers as they fill up.
struct Shelf {
    textures: Vec<Rgba>,
    /// Whether each layer is laid over another by its alpha: its smaller mips then keep its
    /// average alpha rather than its shape, so such a layer is shared only with its like.
    blended: Vec<bool>,
    /// The layers by a hash of their texels.
    alike: HashMap<u64, Vec<u16>>,
    hasher: RandomState,
    room: usize,
}

impl Shelf {
    fn new(room: usize) -> Self {
        Self { textures: Vec::new(), blended: Vec::new(), alike: HashMap::new(), hasher: RandomState::new(), room }
    }

    /// The first of the layers in a row that show `run`: ones there already, or else new ones
    /// if there is room.
    fn place(&mut self, run: Vec<Rgba>, blended: bool) -> Option<u16> {
        let hash = |texture: &Rgba| self.hasher.hash_one(&texture.pixels);
        let hashes: Vec<u64> = run.iter().map(hash).collect();
        let shows = |&at: &u16| (at as usize..).zip(&run).all(|(at, texture)| self.textures.get(at) == Some(texture) && self.blended[at] == blended);
        if let Some(at) = self.alike.get(hashes.first()?).and_then(|there| there.iter().copied().find(shows)) {
            return Some(at);
        }
        let first = self.textures.len();
        if first + run.len() > self.room {
            return None;
        }
        for (at, hash) in (first as u16..).zip(hashes) {
            self.alike.entry(hash).or_default().push(at);
        }
        self.blended.extend(run.iter().map(|_| blended));
        self.textures.extend(run);
        Some(first as u16)
    }

    /// Puts `texture` in the layer kept past the room.
    fn spare(&mut self, texture: Rgba) -> u16 {
        self.textures.push(texture);
        self.blended.push(false);
        self.room = self.textures.len();
        self.textures.len() as u16 - 1
    }
}

/// The layers the blocks of `registry` need from the packs of `source`, at most `room`.
pub fn assemble(source: &mut Source, registry: &BlockRegistry, room: usize) -> BlockLayers {
    let (size, mut block_textures, animations) = source.block_textures(registry.textures());
    // A pack we don't ship may give an opaque face clear texels, which are filled below; it
    // hears of it if that is most of the face.
    let opaque = textures::opaque_faces(registry);
    for warning in textures::see_through_warnings(registry.textures(), &block_textures, &opaque, &source.servers(registry.textures())) {
        warn!("{warning}");
    }
    // Opaque blocks must not show see-through texels; cut-out and translucent ones, and the
    // quads of shapes, keep them.
    let mut see_through = vec![false; block_textures.len()];
    for id in 0..registry.len() {
        let block = BlockId(id as u16);
        let info = registry.info(block);
        if !matches!(info.render, RenderKind::Opaque | RenderKind::Invisible) {
            for &layer in info.layers.iter().chain(registry.shape_layers(block)) {
                see_through[layer as usize] = true;
            }
        }
    }
    // But an opaque block's face is always filled, though a shape or a cut-out block shares
    // it (planks with the slabs): drawn without an alpha test, it would show clear texels
    // in their own colour.
    for (keep, block) in see_through.iter_mut().zip(&opaque) {
        *keep &= block.is_none();
    }
    for (texture, &keep) in block_textures.iter_mut().zip(&see_through) {
        if !keep {
            texture.fill_transparent();
        }
    }
    // Blocks that give off light glow by themselves, as brightly as the light they give, and
    // windows by the light through them;
    // opaque ones vary their textures from block to block as their data says.
    let mut layers: Vec<LayerInfo> = registry.textures().iter().map(|r| LayerInfo { dye: r.tint, ..default() }).collect();
    for (layer, glow) in layers.iter_mut().zip(textures::own_glow(registry)) {
        layer.glow = glow;
    }
    for id in 0..registry.len() {
        let block = BlockId(id as u16);
        let info = registry.info(block);
        let def = registry.def(block);
        let variety = def.texture_variety;
        for face in Face::ALL {
            let layer = &mut layers[info.layers[face as usize] as usize];
            // Only a face drawn its own way glows by the light through it (one without a
            // drawing takes the first layer), as the registry's load check counts them.
            layer.through |= def.lit_through && def.textures.face(face).is_some();
            if info.render == RenderKind::Opaque {
                layer.variety.turn |= variety.turn;
                layer.variety.mirror |= variety.mirror;
            }
        }
    }
    // The untinted sides of an opaque block with a tinted top (a grass block) take the
    // pack's overlay for them, tinted as the top is, after the textures themselves. Leaves
    // take theirs untinted over the tinted leaves: the blossom and fruit of fruit leaves.
    let mut overlay_tint: Vec<Option<Tint>> = vec![None; block_textures.len()];
    for id in 0..registry.len() {
        let info = registry.info(BlockId(id as u16));
        let top = info.tints[Face::PosY as usize];
        if info.render == RenderKind::Opaque && top != Tint::None {
            for face in Face::ALL.into_iter().filter(|&f| f != Face::PosY && info.tints[f as usize] == Tint::None) {
                overlay_tint[info.layers[face as usize] as usize] = Some(top);
            }
        } else if info.render == RenderKind::Leaves {
            for layer in info.layers {
                overlay_tint[layer as usize] = Some(Tint::None);
            }
        }
    }
    // The registry's textures go first: each must show something. The last layer is kept for
    // the picture of a texture that finds no room.
    let mut shelf = Shelf::new(room.saturating_sub(1));
    let mut homeless: Vec<&str> = Vec::new();
    let mut missing = None;
    for ((layer, texture), r) in layers.iter_mut().zip(block_textures).zip(registry.textures()) {
        layer.at = shelf.place(vec![texture], false).unwrap_or_else(|| {
            homeless.push(&r.name);
            *missing.get_or_insert_with(|| shelf.spare(textures::missing(size)))
        });
    }
    if !homeless.is_empty() {
        let some = homeless.iter().take(12).copied().collect::<Vec<_>>().join(", ");
        error!(
            "this graphics card holds {room} block textures at once and the game's blocks need {} more, so those show a pink cross: \
             take out a mod that adds blocks, or the texture pack. Without room: {some}",
            homeless.len(),
        );
    }
    let mut left_out = 0;
    let overlays = source.overlays(registry.textures(), size, |i| overlay_tint[i].is_some());
    for ((layer, overlay), tint) in layers.iter_mut().zip(overlays).zip(&overlay_tint) {
        if let (Some(overlay), &Some(tint)) = (overlay, tint) {
            layer.overlay = shelf.place(vec![overlay], true).map(|at| (at, tint));
            left_out += layer.overlay.is_none() as usize;
        }
    }
    // An animated texture's frames after its first, which the terrain shader steps through by
    // the clock (`LayerInfo`).
    for ((layer, animation), &keep) in layers.iter_mut().zip(animations).zip(&see_through) {
        let Some(mut animation) = animation else { continue };
        if !keep {
            animation.frames.iter_mut().for_each(Rgba::fill_transparent);
        }
        let frames = animation.frames.len() as u8 + 1;
        layer.animation = shelf.place(animation.frames, false).map(|first| Animation { first, frames, ticks: animation.ticks });
        left_out += layer.animation.is_none() as usize;
    }
    // The blocks of a drawing larger than a block (`sheets.ron`): every face of a texture that
    // has one shows its own piece. So does the rock round an ore, with the ore alone as an
    // overlay over it, unless the ore glows, which its whole drawing must do.
    let mut sheets: Vec<(String, (u32, Vec<Rgba>))> = source.block_sheets(registry.textures(), size).into_iter().collect();
    sheets.sort_by(|a, b| a.0.cmp(&b.0));
    let mut placed: HashMap<String, Variants> = HashMap::new();
    for (name, (blocks, mut pieces)) in sheets {
        pieces.iter_mut().for_each(Rgba::fill_transparent);
        let count = pieces.len() as u8;
        match shelf.place(pieces, false) {
            Some(first) => drop(placed.insert(name, Variants { first, count, across: blocks as u8 })),
            None => left_out += 1,
        }
    }
    let ores = source.ores(registry.textures(), size);
    for (((layer, r), ore), &keep) in layers.iter_mut().zip(registry.textures()).zip(ores).zip(&see_through) {
        let Some(&sheet) = placed.get(r.under.as_ref().unwrap_or(&r.name)) else { continue };
        if let Some(ore) = ore {
            if layer.glow > 0.0 || layer.overlay.is_some() {
                continue;
            }
            let Some(at) = shelf.place(vec![ore], true) else { continue };
            layer.overlay = Some((at, Tint::None));
        }
        if !keep {
            layer.variety = default();
            layer.variants = Some(sheet);
        }
    }
    // Other drawings of a texture its pack gives (`variants.ron`), which the terrain shader
    // picks among by each block's position. They are drawn to run on into each other, lit
    // from one side, so such a texture is neither turned nor mirrored.
    let alternates = source.block_variants(registry.textures(), size);
    for ((layer, mut alternates), &keep) in layers.iter_mut().zip(alternates).zip(&see_through) {
        if alternates.is_empty() || layer.animation.is_some() || layer.variants.is_some() {
            continue;
        }
        alternates.truncate(255);
        if !keep {
            alternates.iter_mut().for_each(Rgba::fill_transparent);
        }
        let count = alternates.len() as u8;
        layer.variants = shelf.place(alternates, false).map(|first| Variants { first, count, across: 0 });
        match layer.variants {
            Some(_) => layer.variety = default(),
            None => left_out += 1,
        }
    }
    if left_out > 0 {
        warn!("this graphics card holds {room} block textures at once, which is not enough for {left_out} textures' other drawings, frames or overlays: those blocks look plainer");
    }
    info!("{} of {room} block texture layers, for {} textures", shelf.textures.len(), layers.len());
    BlockLayers { textures: shelf.textures, layers }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packs() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs")
    }

    /// The packs' block textures leave mods room on the least of cards.
    #[test]
    fn the_packs_leave_room_in_the_texture_array() {
        let content = voxmar_server::load_content(&packs().join("..")).expect("content");
        for pack in ["default", textures::HD_PACK] {
            let built = assemble(&mut Source::of_pack(&packs().join(pack)), &content.blocks, LAYERS);
            let size = built.textures[0].width;
            assert!(built.textures.iter().all(|t| (t.width, t.height) == (size, size)), "{pack}: layers of one size");
            let stone = content.blocks.textures().iter().position(|r| r.name == "stone").expect("stone");
            assert!(built.layers[stone].variants.is_some_and(|v| v.across > 1), "{pack}: stone has a sheet");
            println!("{pack}: {} layers for {} textures", built.textures.len(), built.layers.len());
            assert!(built.textures.len() + 300 <= LAYERS, "{pack}: {} layers leave mods fewer than 300 of {LAYERS}", built.textures.len());
        }
    }

    /// Short of room, the drawings a pack can do without go first; with none left, a texture
    /// shows the picture that says so, and every number still names a layer there is.
    #[test]
    fn a_card_short_of_room_draws_every_block() {
        let content = voxmar_server::load_content(&packs().join("..")).expect("content");
        let with = |room| assemble(&mut Source::of_pack(&packs().join("default")), &content.blocks, room);
        let whole = with(LAYERS);
        for room in [1500, 600] {
            let built = with(room);
            assert!(built.textures.len() <= room, "{} layers in room for {room}", built.textures.len());
            for (number, layer) in built.layers.iter().enumerate() {
                let shown = built.texture(number as u16);
                assert!(shown == whole.texture(number as u16) || room == 600 && layer.at as usize == built.textures.len() - 1, "texture {number} in room for {room}");
                let last = |first: u16, count: u8| first as usize + count as usize;
                assert!(layer.variants.is_none_or(|v| last(v.first, v.count) <= built.textures.len()));
                assert!(layer.animation.is_none_or(|a| last(a.first, a.frames - 1) <= built.textures.len()));
                assert!(layer.overlay.is_none_or(|(at, _)| (at as usize) < built.textures.len()));
            }
        }
        let full = with(600);
        assert!(full.textures.last() == Some(&textures::missing(full.textures[0].width)));
    }

    /// Textures alike share a layer, but not with one whose mips are made another way.
    #[test]
    fn pictures_alike_share_a_layer() {
        let picture = |shade| Rgba { width: 1, height: 1, pixels: vec![shade; 4] };
        let mut shelf = Shelf::new(5);
        assert_eq!(shelf.place(vec![picture(1)], false), Some(0));
        assert_eq!(shelf.place(vec![picture(1), picture(2)], false), Some(1), "a run needs its layers in a row");
        assert_eq!(shelf.place(vec![picture(2)], false), Some(2));
        assert_eq!(shelf.place(vec![picture(2)], true), Some(3));
        assert_eq!(shelf.place(vec![picture(3), picture(4)], false), None, "no room for both");
        assert_eq!(shelf.place(vec![picture(3)], false), Some(4));
    }
}
