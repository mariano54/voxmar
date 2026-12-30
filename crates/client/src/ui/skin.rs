//! The interface's look: the pixel font and the pixel-art pieces every screen is built
//! from, prepared once at startup.
//!
//! The fonts are drawn as text in `assets/ui/fonts` and the chosen one is built into a
//! TrueType font when the game starts or the setting changes (`voxmar_texgen::font`). The pieces (panels, buttons, slots, wells, the
//! hotbar's frame) are `ui/*` textures from the texture packs, so a pack can reskin the
//! interface the way it retextures blocks; our default pack draws them all in
//! `recipes/ui.ron`. Both live behind fixed handles, so widgets can name a piece without
//! carrying the skin around.

use bevy::asset::uuid::Uuid;
use bevy::prelude::*;
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use serde::{Deserialize, Serialize};
use voxmar_texgen::font::{EM_PIXELS, PixelFont};

use crate::render::ui_image;
use crate::textures::{Rgba, Source};

/// Screen pixels (logical) per texel of the pieces and per pixel of the font.
pub const PX: f32 = 2.0;

/// The pixel font, at every size.
/// The narrowest a key cap is drawn: its sliced frame needs room for both corners, or a
/// one-letter cap loses pixels of its border.
pub const CAP_MIN: f32 = 12.0 * PX;

pub const FONT: Handle<Font> = Handle::Uuid(Uuid::from_u128(0x766f_786d_6172_5f75_695f_666f_6e74_0000), std::marker::PhantomData);

/// Font sizes that draw each font pixel as a whole number of screen pixels.
pub const fn font_size(scale: u32) -> f32 {
    (EM_PIXELS as u32 * scale) as f32
}

/// A tooltip's rim, for what is not rare.
pub const PLAIN_RIM: Color = Color::srgb(0.46, 0.55, 0.75);

/// How a piece is stretched over its node.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slicing {
    /// Drawn whole, stretched over its node.
    Whole,
    /// Nine-sliced, its corners this many texels each way.
    Corners(f32),
    /// Nine-sliced, its corners this many texels across and down.
    Ends(f32, f32),
}

/// Declares the pieces: each one's texture in the packs, its size in texels and its slicing.
macro_rules! pieces {
    ($($(#[$doc:meta])* $piece:ident => $name:literal, $size:expr, $slicing:expr;)*) => {
        /// A piece of pixel art the interface is built from (docs/ui.md).
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Piece {
            $($(#[$doc])* $piece,)*
        }

        impl Piece {
            const ALL: &[Piece] = &[$(Piece::$piece,)*];

            /// The texture's name in the packs, its size in texels and its slicing.
            fn spec(self) -> (&'static str, (u32, u32), Slicing) {
                match self {
                    $(Piece::$piece => ($name, $size, $slicing),)*
                }
            }
        }
    };
}

pieces! {
    /// A window's frame, over the gradient `widgets::panel` lays under it.
    Panel => "ui/panel", (26, 26), Slicing::Corners(10.0);
    /// A window's nameplate, astride its top edge.
    Plate => "ui/plate", (24, 15), Slicing::Ends(10.0, 7.0);
    /// A recessed section of a window.
    Tray => "ui/tray", (12, 12), Slicing::Corners(4.0);
    /// A leaf of parchment, for what is written down.
    Page => "ui/page", (20, 20), Slicing::Corners(6.0);
    Button => "ui/button", (14, 14), Slicing::Corners(4.0);
    ButtonHover => "ui/button_hover", (14, 14), Slicing::Corners(4.0);
    ButtonDown => "ui/button_down", (14, 14), Slicing::Corners(4.0);
    ButtonSelected => "ui/button_selected", (14, 14), Slicing::Corners(4.0);
    Primary => "ui/primary", (14, 14), Slicing::Corners(4.0);
    PrimaryHover => "ui/primary_hover", (14, 14), Slicing::Corners(4.0);
    PrimaryDown => "ui/primary_down", (14, 14), Slicing::Corners(4.0);
    Danger => "ui/danger", (14, 14), Slicing::Corners(4.0);
    DangerHover => "ui/danger_hover", (14, 14), Slicing::Corners(4.0);
    DangerDown => "ui/danger_down", (14, 14), Slicing::Corners(4.0);
    /// A key on a keyboard, beside what it does.
    KeyCap => "ui/keycap", (10, 10), Slicing::Corners(3.0);
    Tab => "ui/tab", (12, 12), Slicing::Corners(3.0);
    TabHover => "ui/tab_hover", (12, 12), Slicing::Corners(3.0);
    TabOn => "ui/tab_on", (12, 12), Slicing::Corners(3.0);
    /// An item slot, at rest, under the pointer, chosen, and holding something ready to make.
    Slot => "ui/slot", (12, 12), Slicing::Corners(3.0);
    SlotHover => "ui/slot_hover", (12, 12), Slicing::Corners(3.0);
    SlotFocus => "ui/slot_focus", (12, 12), Slicing::Corners(3.0);
    SlotReady => "ui/slot_ready", (12, 12), Slicing::Corners(3.0);
    /// A text field or a track.
    Well => "ui/well", (8, 8), Slicing::Corners(3.0);
    WellHover => "ui/well_hover", (8, 8), Slicing::Corners(3.0);
    WellFocus => "ui/well_focus", (8, 8), Slicing::Corners(3.0);
    Bar => "ui/bar", (4, 6), Slicing::Corners(1.0);
    BarHealth => "ui/bar_health", (4, 6), Slicing::Corners(1.0);
    BarHunger => "ui/bar_hunger", (4, 6), Slicing::Corners(1.0);
    BarGold => "ui/bar_gold", (4, 6), Slicing::Corners(1.0);
    BarMagic => "ui/bar_magic", (4, 6), Slicing::Corners(1.0);
    /// A boss's bar, its fill, and the stones where its fight changes.
    BossFrame => "ui/boss_frame", (56, 23), Slicing::Ends(26.0, 11.0);
    BarBoss => "ui/bar_boss", (4, 6), Slicing::Corners(1.0);
    BossStone => "ui/boss_stone", (13, 13), Slicing::Whole;
    BossStoneSpent => "ui/boss_stone_spent", (13, 13), Slicing::Whole;
    Meter => "ui/meter", (10, 10), Slicing::Corners(3.0);
    Knob => "ui/knob", (8, 10), Slicing::Whole;
    KnobSmall => "ui/knob_small", (6, 6), Slicing::Whole;
    /// Dark glass in a pale rim, which whoever draws it may tint.
    Tooltip => "ui/tooltip", (12, 12), Slicing::Corners(4.0);
    Frame => "ui/frame", (12, 12), Slicing::Corners(4.0);
    Selection => "ui/selection", (12, 12), Slicing::Corners(4.0);
    Heart => "ui/heart", (9, 9), Slicing::Whole;
    HeartHalf => "ui/heart_half", (9, 9), Slicing::Whole;
    HeartEmpty => "ui/heart_empty", (9, 9), Slicing::Whole;
    /// What each worn slot takes, faint in it while it is empty.
    WornHead => "ui/slot/helm", (16, 16), Slicing::Whole;
    WornBody => "ui/slot/chest", (16, 16), Slicing::Whole;
    WornLegs => "ui/slot/legs", (16, 16), Slicing::Whole;
    WornHands => "ui/slot/gloves", (16, 16), Slicing::Whole;
    WornFeet => "ui/slot/boots", (16, 16), Slicing::Whole;
    WornShield => "ui/slot/shield", (16, 16), Slicing::Whole;
    WornCharm => "ui/slot/charm", (16, 16), Slicing::Whole;
    /// What a crafting grid makes, this way.
    Arrow => "ui/arrow", (12, 9), Slicing::Whole;
    StatArmour => "ui/stat/armour", (9, 9), Slicing::Whole;
    StatCombat => "ui/stat/combat", (9, 9), Slicing::Whole;
    /// A goal still to reach, and one reached.
    Check => "ui/check", (9, 9), Slicing::Whole;
    CheckOn => "ui/check_on", (9, 9), Slicing::Whole;
    /// Where a blow came from: an arc, pale to be tinted.
    Hurt => "ui/hurt", (48, 14), Slicing::Whole;
    /// Something that turned up in ordinary work.
    Find => "ui/find", (16, 16), Slicing::Whole;
    /// The game's name (tools/ui/logo.py).
    Logo => "ui/logo", (383, 78), Slicing::Whole;
    /// Rays behind what a banner marks, pale to be tinted.
    Rays => "ui/rays", (64, 64), Slicing::Whole;
    /// The quest book's marks on a quest: done, with rewards waiting, and waiting on
    /// those before it.
    QuestDone => "ui/quest/done", (9, 9), Slicing::Whole;
    QuestReady => "ui/quest/ready", (9, 9), Slicing::Whole;
    QuestLocked => "ui/quest/locked", (9, 9), Slicing::Whole;
}

impl Piece {
    pub fn handle(self) -> Handle<Image> {
        Handle::Uuid(Uuid::from_u128(0x766f_786d_6172_5f75_695f_7069_6563_0000 + self as u128), std::marker::PhantomData)
    }

    /// The piece as a node's image: nine-sliced at its inset, each texel `PX` screen
    /// pixels, or stretched over the node when drawn whole.
    pub fn image(self) -> ImageNode {
        let (_, _, slicing) = self.spec();
        let sliced = |border| {
            NodeImageMode::Sliced(TextureSlicer {
                border,
                center_scale_mode: SliceScaleMode::Stretch,
                sides_scale_mode: SliceScaleMode::Stretch,
                max_corner_scale: PX,
            })
        };
        let mode = match slicing {
            Slicing::Corners(inset) => sliced(BorderRect::all(inset)),
            Slicing::Ends(across, down) => sliced(BorderRect::axes(across, down)),
            Slicing::Whole => NodeImageMode::Stretch,
        };
        // The tooltip's art is pale, to take any rim; plain, it is steel.
        let color = if self == Piece::Tooltip { PLAIN_RIM } else { Color::WHITE };
        ImageNode { image: self.handle(), image_mode: mode, visual_box: VisualBox::BorderBox, color, ..default() }
    }

    /// The piece's size on screen when drawn whole.
    pub fn size(self) -> Vec2 {
        let (_, (w, h), _) = self.spec();
        Vec2::new(w as f32, h as f32) * PX
    }
}

/// The pixel fonts a player can choose from, drawn in `assets/ui/fonts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterfaceFont {
    /// A monospace font with a typewriter's slab serifs.
    #[default]
    Ledger,
    /// A monospace font with square corners.
    Block,
    /// The first, proportional font.
    Voxmar,
}

impl InterfaceFont {
    pub const ALL: [InterfaceFont; 3] = [InterfaceFont::Ledger, InterfaceFont::Block, InterfaceFont::Voxmar];

    /// Its name in the font it builds and in the gate's log; players see [`Self::key`].
    pub fn label(self) -> &'static str {
        match self {
            InterfaceFont::Ledger => "Ledger",
            InterfaceFont::Block => "Block",
            InterfaceFont::Voxmar => "Voxmar",
        }
    }

    /// Its name in the settings, from lang.
    pub fn key(self) -> &'static str {
        match self {
            InterfaceFont::Ledger => "settings.font.ledger",
            InterfaceFont::Block => "settings.font.block",
            InterfaceFont::Voxmar => "settings.font.voxmar",
        }
    }

    fn file(self) -> &'static str {
        match self {
            InterfaceFont::Ledger => "ledger.txt",
            InterfaceFont::Block => "block.txt",
            InterfaceFont::Voxmar => "voxmar.txt",
        }
    }
}

/// Builds a font into the fixed handle every text uses, so changing it changes all text.
/// A font file that cannot be read leaves the font that was there.
pub fn set_font(choice: InterfaceFont, fonts: &mut Assets<Font>) {
    let dir = voxmar_server::assets_dir().join("ui/fonts");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
    let font = read(choice.file())
        .ok_or_else(|| format!("cannot read {}", choice.file()))
        .and_then(|text| PixelFont::parse_with(&text, read).map_err(|e| e.to_string()));
    match font {
        Ok(mut font) => {
            font.fill_from(fallback());
            let _ = fonts.insert(&FONT, Font::from_bytes(font.to_ttf(&format!("Voxmar {}", choice.label()))));
        }
        Err(e) => warn!("cannot build the interface font {}: {e}", dir.join(choice.file()).display()),
    }
}

/// Glyphs for what our fonts don't draw (Japanese, for one), from the pixel fonts listed in
/// `assets/ui/fonts/fallback.ron`, in order. Read once: thousands of kanji take a moment.
pub fn fallback() -> &'static PixelFont {
    static FALLBACK: std::sync::OnceLock<PixelFont> = std::sync::OnceLock::new();
    FALLBACK.get_or_init(|| read_fallback(&voxmar_server::assets_dir().join("ui/fonts")))
}

/// A font in `assets/ui/fonts/fallback.ron`.
#[derive(Deserialize)]
struct Fallback {
    /// A TrueType or OpenType file, relative to `assets/ui/fonts`.
    file: String,
    /// For a pixel-outline font, the pixels its em is drawn on: its glyphs are merged into
    /// ours. None for a smooth font, which text falls back to as it is, at the text's size.
    #[serde(default)]
    pixels_per_em: Option<u32>,
    /// For a pixel-outline font, how big its pixels are drawn, in ours: below 1, its glyphs
    /// keep all their detail and take less room.
    #[serde(default = "full_size")]
    scale: f32,
}

fn full_size() -> f32 {
    1.0
}

/// The fonts listed in the fonts directory `dir`, with their files' bytes, in order.
fn fallback_fonts(dir: &std::path::Path) -> Vec<(Fallback, Vec<u8>)> {
    let list = std::fs::read_to_string(dir.join("fallback.ron")).map_err(|e| e.to_string()).and_then(|source| {
        ron::from_str::<Vec<Fallback>>(&source).map_err(|e| e.to_string())
    });
    match list {
        Ok(list) => list
            .into_iter()
            .filter_map(|entry| match std::fs::read(dir.join(&entry.file)) {
                Ok(data) => Some((entry, data)),
                Err(e) => {
                    warn!("cannot read the fallback font {}: {e}", entry.file);
                    None
                }
            })
            .collect(),
        Err(e) => {
            warn!("cannot read {}: {e}", dir.join("fallback.ron").display());
            Vec::new()
        }
    }
}

/// The pixel fallback fonts' glyphs, merged in order, from the fonts directory `dir`.
pub fn read_fallback(dir: &std::path::Path) -> PixelFont {
    let mut merged = PixelFont::default();
    for (entry, data) in fallback_fonts(dir) {
        let Some(pixels_per_em) = entry.pixels_per_em else { continue };
        match voxmar_texgen::font::import(&data, pixels_per_em, entry.scale) {
            Ok(font) => merged.fill_from(&font),
            Err(e) => warn!("cannot read the fallback font {}: {e}", entry.file),
        }
    }
    merged
}

/// The smooth fallback fonts' files, in order, from the fonts directory `dir`.
pub fn smooth_fallbacks(dir: &std::path::Path) -> Vec<Vec<u8>> {
    fallback_fonts(dir).into_iter().filter(|(entry, _)| entry.pixels_per_em.is_none()).map(|(_, data)| data).collect()
}

/// Reads every piece from the texture packs into its fixed handle. A piece no pack draws
/// is a flat grey stand-in.
pub fn load(source: &mut Source, images: &mut Assets<Image>) {
    for &piece in Piece::ALL {
        let (name, (w, h), _) = piece.spec();
        let art = source.read(name).unwrap_or_else(|| {
            warn!("no texture pack draws {name}");
            Rgba { width: w, height: h, pixels: [70, 74, 90, 255].repeat((w * h) as usize) }
        });
        let _ = images.insert(&piece.handle(), ui_image(&art));
    }
}
