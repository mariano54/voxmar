//! The journal (J): everything there is to discover, a page for each kind (animals,
//! monsters, plants, fish, biomes, ores, drops and more), as an open book: what the page
//! holds on its left leaf, what is picked on its right. Each entry is a shape in brown ink
//! with a hint until the player finds it, then its picture and name (a creature's drawn from
//! its own body, `portraits`); studied, it adds where it lives; mastered, everything. The
//! server keeps what the player has found (`voxmar_engine::journal`, docs/journal.md); this
//! draws it.

use bevy::prelude::*;
use voxmar_engine::block::BlockId;
use voxmar_engine::creature::{CreatureId, Kind};
use voxmar_engine::journal::{Page, Stage};
use voxmar_engine::lang::{def_key, title_from_id};

use super::HudImages;
use super::screens::{GameScreen, mark_screen};
use crate::lang::{Locale, Localized, TightLine};
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::ui::skin::{PX, Piece};
use crate::portraits::Portrait;
use crate::ui::presence::{Presence, Wanted};
use crate::ui::widgets::{
    BODY, ButtonStyle, HoverShade, LARGE, MUTED, SCRIM, ScrollList, TEXT, UiFont, ink, panel, screen, shadowed, space, spawn_heading, spawn_scroll_more,
    text,
};

pub struct JournalPlugin;

impl Plugin for JournalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<JournalView>()
            .init_resource::<JournalDrawn>()
            .add_systems(PostStartup, (spawn, open_start_page))
            .add_systems(Update, (pick, draw).chain().after(crate::ui::presence::PresenceSystems).run_if(in_state(Screen::InGame)));
    }
}

/// The page open, and the entry picked on it.
#[derive(Resource, Default, Clone, PartialEq)]
pub struct JournalView {
    pub page: usize,
    pub picked: Option<String>,
}

/// The page last drawn, and in which language (for the gate, which reads each page once
/// it is there).
#[derive(Resource, Default)]
pub struct JournalDrawn(pub Option<(usize, String)>);

/// A page to open at startup, by its name (`--journal plants`, for captures), and an
/// entry to pick on it.
#[derive(Resource)]
pub struct StartPage(pub String);

/// `--journal PAGE[/ENTRY]`: the page, and the entry picked on it (`animals/base:deer`).
fn open_start_page(start: Option<Res<StartPage>>, mut view: ResMut<JournalView>, mut ui: ResMut<UiState>) {
    let Some(start) = start else { return };
    let (page, entry) = start.0.split_once('/').map_or((start.0.as_str(), None), |(page, entry)| (page, Some(entry)));
    if let Some(i) = Page::ALL.iter().position(|p| page_name(*p) == page) {
        view.page = i;
        view.picked = entry.map(str::to_owned);
        ui.journal_open = true;
    }
}

/// A page's name, as its words' keys know it.
pub fn page_name(page: Page) -> &'static str {
    match page {
        Page::Animals => "animals",
        Page::Monsters => "monsters",
        Page::Bosses => "bosses",
        Page::Breeds => "breeds",
        Page::Plants => "plants",
        Page::Fish => "fish",
        Page::Biomes => "biomes",
        Page::Places => "places",
        Page::Sky => "sky",
        Page::Ores => "ores",
        Page::Collection => "collection",
        Page::Music => "music",
        Page::Books => "books",
        Page::Discoveries => "discoveries",
    }
}

/// One thing to find: its content name, its item (for its picture), what it is called,
/// and a hint at where to look.
pub struct Findable {
    pub name: String,
    pub item: Option<BlockId>,
    /// The creature it is, whose portrait shows in place of an item.
    pub creature: Option<CreatureId>,
    pub title: String,
    pub hint: String,
    /// What it shows once studied: where it lives.
    pub studied: Option<String>,
}

/// A biome's name, or what the lands with a tag are called, in the player's language.
pub(crate) fn biome_words(locale: &Locale, name: &str) -> String {
    locale.get_or(&biome_key(name), &title_from_id(name.strip_prefix("tag:").unwrap_or(name))).to_owned()
}

/// Where a language names a biome (the base game's, if it does not say whose) or a tag.
fn biome_key(name: &str) -> String {
    match name.strip_prefix("tag:") {
        Some(tag) => format!("habitat.{tag}"),
        None if name.contains(':') => def_key("biome", name),
        None => format!("biome.base.{name}"),
    }
}

/// Where a creature lives: the biome its habitat likes best, if it has one.
pub(crate) fn creature_home(locale: &Locale, def: &voxmar_engine::creature::CreatureDef) -> Option<String> {
    def.habitat.biomes.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(biome, _)| biome_words(locale, biome))
}

/// Everything there is to find on `page`, in the content's order.
pub fn findables(locale: &Locale, launch: &Launch, biomes: &[String], page: Page) -> Vec<Findable> {
    let content = &launch.content;
    let blocks = &content.blocks;
    let biome_name = |name: &str| biome_words(locale, name);
    // Bosses have their own page (`Page::Bosses`), whatever their kind.
    let creatures = |kinds: &[Kind], bosses: bool| -> Vec<Findable> {
        let registry = &content.creatures;
        (0..registry.len())
            .map(|i| (CreatureId(i as u16), registry.get(CreatureId(i as u16))))
            .filter(|(_, creature)| kinds.contains(&creature.def.kind) && creature.def.boss == bosses)
            .map(|(id, creature)| {
                let def = &creature.def;
                let home = creature_home(locale, def);
                let hint = match &home {
                    Some(home) => locale.format("journal.hint.lives_in", &[("biome", home)]),
                    None => locale.get(&format!("journal.hint.{}", page_name(page))).to_owned(),
                };
                let item = creature.loot.first().map(|drop| drop.item);
                Findable { name: def.name.clone(), item, creature: Some(id), title: locale.creature(def), hint, studied: home }
            })
            .collect()
    };
    let items = |ids: Vec<BlockId>| -> Vec<Findable> {
        let hint = locale.get(&format!("journal.hint.{}", page_name(page))).to_owned();
        let mut seen: Vec<BlockId> = Vec::new();
        ids.into_iter()
            .filter(|id| {
                let new = !seen.contains(id);
                seen.push(*id);
                new
            })
            .map(|id| {
                let def = blocks.def(id);
                Findable { name: def.name.clone(), item: Some(id), creature: None, title: locale.block(def), hint: hint.clone(), studied: None }
            })
            .collect()
    };
    let ids = || blocks.ids().filter(|&id| blocks.listed(id));
    match page {
        Page::Animals => creatures(&[Kind::Animal], false),
        Page::Monsters => creatures(&[Kind::Monster, Kind::Spirit], false),
        Page::Bosses => creatures(&[Kind::Animal, Kind::Monster, Kind::Spirit], true),
        Page::Fish => items(content.fishing.iter().map(|catch| catch.item).collect()),
        Page::Plants => {
            let wild = ids().filter(|&id| {
                let def = blocks.def(id);
                !blocks.info(id).solid && ["plant", "flower", "herb", "fungus"].iter().any(|tag| def.has_tag(tag))
            });
            let ripe = content.crops.iter().map(|(_, crop)| crop.ripe());
            items(wild.chain(ripe).collect())
        }
        Page::Ores => items(ids().filter(|&id| { let def = blocks.def(id); def.has_tag("ore") || def.has_tag("gem") || (def.has_tag("stone") && def.has_tag("natural")) }).collect()),
        Page::Collection => {
            let registry = &content.creatures;
            items((0..registry.len()).flat_map(|i| registry.get(CreatureId(i as u16)).loot.iter().map(|drop| drop.item)).collect())
        }
        Page::Biomes => {
            let hint = locale.get("journal.hint.biomes").to_owned();
            biomes.iter().map(|name| Findable { name: name.clone(), item: None, creature: None, title: biome_name(name), hint: hint.clone(), studied: None }).collect()
        }
        // Their finds come later (bosses, breeds, places, sky, music, books, discoveries).
        _ => Vec::new(),
    }
}

#[derive(Component)]
struct JournalScreen;
#[derive(Component)]
struct PageButton(usize);
#[derive(Component)]
struct PageCount(usize);
/// The page's name and how much of it is found, over its entries.
#[derive(Component)]
struct Head;
#[derive(Component)]
struct Entries;
#[derive(Component)]
struct EntryButton(String);
/// What the picked entry is, on the right leaf.
#[derive(Component)]
struct Detail;

/// The panel's width, and the column of pages down its left.
const WIDTH: f32 = 580.0 * PX;
const PAGES: f32 = 108.0 * PX;
/// The leaves' height: the same whatever the page, so the panel never jumps.
const HEIGHT: f32 = 236.0 * PX;
/// The right leaf's width.
const LEAF: f32 = 158.0 * PX;
/// Pictures across the left leaf, of creatures and of items.
const CREATURES: u16 = 5;
const ITEMS: u16 = 10;

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let font = &font.0;
    commands.spawn((JournalScreen, Presence::new(Wanted::Journal), screen(SCRIM), GlobalZIndex(1))).with_children(|root| {
        root.spawn(panel(WIDTH)).with_children(|card| {
            spawn_heading(card, font, "screen.journal");
            card.spawn(Node { height: Val::Px(HEIGHT), column_gap: Val::Px(space::INNER), ..default() }).with_children(|columns| {
                let side = Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, width: Val::Px(PAGES), flex_shrink: 0.0, ..default() };
                columns.spawn(side).with_children(|side| {
                    for (i, page) in Page::ALL.into_iter().enumerate() {
                        let node = Node {
                            height: Val::Px(16.0 * PX),
                            flex_shrink: 0.0,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(Val::Px(space::INNER)),
                            ..default()
                        };
                        let style = ButtonStyle::Secondary;
                        side.spawn((Button, style, node, style.pieces()[0].image(), PageButton(i))).with_children(|button| {
                            button.spawn((Localized(page_key(page)), shadowed(font, "", BODY, TEXT), TightLine));
                            button.spawn((text(font, "", BODY, MUTED), TightLine, PageCount(i)));
                        });
                    }
                });
                // The two leaves, a shadow between them where the book folds.
                let leaf = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::INNER), padding: UiRect::all(Val::Px(space::GAP + PX)), min_width: Val::ZERO, height: Val::Percent(100.0), ..default() };
                columns.spawn(Node { flex_grow: 1.0, min_width: Val::ZERO, ..default() }).with_children(|book| {
                    let left = Node { flex_grow: 1.0, flex_basis: Val::ZERO, ..leaf.clone() };
                    book.spawn((left, Piece::Page.image())).with_children(|leaf| {
                        leaf.spawn((Head, Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), flex_shrink: 0.0, ..default() }));
                        let list = Node { flex_grow: 1.0, flex_basis: Val::ZERO, min_height: Val::ZERO, flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), overflow: Overflow::scroll_y(), ..default() };
                        let list = leaf.spawn((Entries, ScrollList, list)).id();
                        spawn_scroll_more(leaf, font, list);
                    });
                    let right = Node { width: Val::Px(LEAF), flex_shrink: 0.0, ..leaf };
                    book.spawn((right, Piece::Page.image())).with_children(|leaf| {
                        leaf.spawn((Detail, Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), flex_grow: 1.0, ..default() }));
                        leaf.spawn((Node { position_type: PositionType::Absolute, left: Val::ZERO, top: Val::Px(PX), bottom: Val::Px(PX), width: Val::Px(9.0 * PX), ..default() }, fold(true)));
                    });
                });
            });
        });
        mark_screen(root, GameScreen::Journal);
    });
}

/// The shade a leaf falls into toward the fold, at its left or its right.
fn fold(left: bool) -> BackgroundGradient {
    let (dark, clear) = (ink::TEXT.with_alpha(0.34), ink::TEXT.with_alpha(0.0));
    let (from, to) = if left { (dark, clear) } else { (clear, dark) };
    BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(from, 0.0), ColorStop::percent(to, 100.0)]))
}

fn page_key(page: Page) -> &'static str {
    match page {
        Page::Animals => "journal.page.animals",
        Page::Monsters => "journal.page.monsters",
        Page::Bosses => "journal.page.bosses",
        Page::Breeds => "journal.page.breeds",
        Page::Plants => "journal.page.plants",
        Page::Fish => "journal.page.fish",
        Page::Biomes => "journal.page.biomes",
        Page::Places => "journal.page.places",
        Page::Sky => "journal.page.sky",
        Page::Ores => "journal.page.ores",
        Page::Collection => "journal.page.collection",
        Page::Music => "journal.page.music",
        Page::Books => "journal.page.books",
        Page::Discoveries => "journal.page.discoveries",
    }
}

fn pick(pages: Query<(&PageButton, &Interaction), Changed<Interaction>>, entries: Query<(&EntryButton, &Interaction), Changed<Interaction>>, mut view: ResMut<JournalView>) {
    for (page, interaction) in &pages {
        if *interaction == Interaction::Pressed && view.page != page.0 {
            view.page = page.0;
            view.picked = None;
        }
    }
    for (entry, interaction) in &entries {
        if *interaction == Interaction::Pressed {
            view.picked = Some(entry.0.clone());
        }
    }
}

/// The world's biomes by name, from the generator's content.
fn biome_names(generator: &crate::render::lod::WorldGenerator) -> Vec<String> {
    generator.content().biomes.iter().map(|biome| biome.name.clone()).collect()
}

/// A picture `side` interface pixels across, dark until found.
fn item_picture(image: Handle<Image>, side: f32, found: bool) -> (Node, ImageNode) {
    let tint = if found { Color::WHITE } else { Color::srgba(0.20, 0.15, 0.11, 0.85) };
    (Node { width: Val::Px(side), height: Val::Px(side), flex_shrink: 0.0, ..default() }, ImageNode::new(image).with_color(tint))
}

/// Draws the open page, again when the player finds something or picks an entry.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    ui: Res<UiState>,
    view: Res<JournalView>,
    player: Res<LocalPlayer>,
    launch: Res<Launch>,
    locale: Res<Locale>,
    font: Res<UiFont>,
    images: Res<HudImages>,
    generator: Res<crate::render::lod::WorldGenerator>,
    (head, entries, detail): (Query<Entity, With<Head>>, Query<Entity, With<Entries>>, Query<Entity, With<Detail>>),
    mut scroll: Query<&mut ScrollPosition, With<Entries>>,
    mut buttons: Query<(Entity, &PageButton, Has<crate::ui::widgets::Selected>)>,
    mut counts: Query<(&PageCount, &mut Text)>,
    mut drawn: Local<Option<(JournalView, usize)>>,
    mut done: ResMut<JournalDrawn>,
) {
    if !ui.journal_open {
        *drawn = None;
        return;
    }
    let found_total = player.journal.entries().count();
    let wanted = (view.clone(), found_total);
    if drawn.as_ref() == Some(&wanted) && !locale.is_changed() {
        return;
    }
    let before = drawn.replace(wanted);
    if before.is_none_or(|(was, _)| was.page != view.page)
        && let Ok(mut scroll) = scroll.single_mut()
    {
        scroll.0 = Vec2::ZERO;
    }
    done.0 = Some((view.page, locale.code().to_owned()));
    let biomes = biome_names(&generator);
    // Each page's count: found of how many.
    for (count, mut text) in &mut counts {
        let page = Page::ALL[count.0];
        let all = findables(&locale, &launch, &biomes, page).len();
        let found = player.journal.found(page);
        let words = if all == 0 { String::new() } else { format!("{found}/{all}") };
        if text.0 != words {
            text.0 = words;
        }
    }
    for (entity, button, selected) in &mut buttons {
        match (button.0 == view.page, selected) {
            (true, false) => {
                commands.entity(entity).insert(crate::ui::widgets::Selected);
            }
            (false, true) => {
                commands.entity(entity).remove::<crate::ui::widgets::Selected>();
            }
            _ => {}
        }
    }
    let page = Page::ALL[view.page];
    let things = findables(&locale, &launch, &biomes, page);
    let font = &font.0;
    let icon_of = |item: Option<BlockId>| item.and_then(|item| images.icons.get(item.0 as usize).cloned()).unwrap_or_default();
    if let Ok(head) = head.single() {
        let found = player.journal.found(page);
        commands.entity(head).despawn_children().with_children(|head| {
            head.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|line| {
                line.spawn((Localized(page_key(page)), text(font, "", LARGE, ink::HEAD), TightLine));
                if !things.is_empty() {
                    line.spawn((text(font, format!("{found}/{}", things.len()), BODY, ink::SOFT), TightLine));
                }
            });
            // How much of the page is found, as a line of ink.
            let share = found as f32 / things.len().max(1) as f32;
            let track = Node { height: Val::Px(2.0 * PX), ..default() };
            head.spawn((track, BackgroundColor(ink::MUTED.with_alpha(0.3)))).with_child((Node { width: Val::Percent(share * 100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ink::HEAD)));
        });
    }
    if let Ok(list) = entries.single() {
        commands.entity(list).despawn_children().with_children(|list| {
            if things.is_empty() {
                list.spawn((Localized("journal.empty"), text(font, "", BODY, ink::MUTED)));
                return;
            }
            // Creatures large, items small, and what has no picture by its name.
            let columns = if things.iter().any(|t| t.creature.is_some()) { CREATURES } else if things.iter().any(|t| t.item.is_some()) { ITEMS } else { 2 };
            let grid = Node { display: Display::Grid, grid_template_columns: RepeatedGridTrack::flex(columns, 1.0), row_gap: Val::Px(PX), column_gap: Val::Px(PX), flex_shrink: 0.0, ..default() };
            list.spawn(grid).with_children(|grid| {
                for thing in &things {
                    let found = player.journal.get(page, &thing.name).is_some();
                    let picked = view.picked.as_deref() == Some(thing.name.as_str());
                    let node = Node {
                        min_height: Val::Px(14.0 * PX),
                        padding: UiRect::all(Val::Px(PX)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(PX)),
                        min_width: Val::ZERO,
                        ..default()
                    };
                    let edge = if picked { ink::HEAD } else { Color::NONE };
                    grid.spawn((Button, HoverShade(ink::SHADE), EntryButton(thing.name.clone()), node, BorderColor::all(edge))).with_children(|cell| match (thing.creature, thing.item) {
                        (Some(creature), _) => {
                            cell.spawn(Portrait { creature, known: found, large: false }.framed());
                        }
                        (None, Some(item)) => {
                            cell.spawn(item_picture(icon_of(Some(item)), 16.0 * PX, found));
                        }
                        (None, None) => {
                            let words = if found { thing.title.clone() } else { locale.get("journal.blank").to_owned() };
                            cell.spawn((text(font, words, BODY, if found { ink::TEXT } else { ink::MUTED.with_alpha(0.6) }), TightLine));
                        }
                    });
                }
            });
        });
    }
    // The picked entry: its picture, its name and how well it is known once found, else a hint.
    if let Ok(detail) = detail.single() {
        commands.entity(detail).despawn_children().with_children(|detail| {
            let Some(thing) = view.picked.as_deref().and_then(|name| things.iter().find(|t| t.name == name)) else {
                detail.spawn((Localized("journal.pick"), text(font, "", BODY, ink::MUTED)));
                return;
            };
            let entry = player.journal.get(page, &thing.name);
            let frame = Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, padding: UiRect::vertical(Val::Px(space::HAIR)), min_height: Val::Px(40.0 * PX), ..default() };
            // A wash of light behind it, as if the page were painted there.
            let wash = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::ClosestSide, vec![ColorStop::percent(Color::srgba(1.0, 0.97, 0.88, 0.75), 0.0), ColorStop::percent(Color::srgba(1.0, 0.97, 0.88, 0.0), 100.0)]);
            detail.spawn((frame, BackgroundGradient::from(wash))).with_children(|frame| match (thing.creature, thing.item) {
                (Some(creature), _) => {
                    frame.spawn(Portrait { creature, known: entry.is_some(), large: true }.framed());
                }
                (None, Some(item)) => {
                    frame.spawn(item_picture(icon_of(Some(item)), 32.0 * PX, entry.is_some()));
                }
                (None, None) => {
                    frame.spawn(text(font, if entry.is_some() { "◆" } else { "?" }, LARGE, ink::MUTED));
                }
            });
            let Some(entry) = entry else {
                detail.spawn(text(font, locale.get("journal.unknown").to_owned(), LARGE, ink::MUTED));
                detail.spawn(text(font, thing.hint.clone(), BODY, ink::SOFT));
                return;
            };
            detail.spawn(text(font, thing.title.clone(), LARGE, ink::HEAD));
            // The three steps of knowing it, those taken ticked.
            for (stage, words) in [(Stage::Seen, "journal.stage.seen"), (Stage::Studied, "journal.stage.studied"), (Stage::Mastered, "journal.stage.mastered")] {
                let reached = entry.stage >= stage;
                detail.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(space::INNER), ..default() }).with_children(|step| {
                    let tick = if reached { Piece::CheckOn } else { Piece::Check };
                    step.spawn((Node { width: Val::Px(9.0 * PX), height: Val::Px(9.0 * PX), flex_shrink: 0.0, ..default() }, tick.image()));
                    step.spawn((Localized(words), text(font, "", BODY, if reached { ink::TEXT } else { ink::MUTED })));
                });
            }
            if entry.count > 0 {
                detail.spawn(text(font, locale.format("journal.count", &[("count", &entry.count)]), BODY, ink::SOFT));
            }
            if entry.stage >= Stage::Studied
                && let Some(home) = &thing.studied
            {
                detail.spawn(text(font, locale.format("journal.hint.lives_in", &[("biome", home)]), BODY, ink::TEXT));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where every creature lives has its words in both languages, whether a biome or the
    /// lands with a tag.
    #[test]
    fn every_creatures_home_has_words() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let content = voxmar_server::load_content(&assets).unwrap();
        for code in ["en", "ja"] {
            let locale = Locale::load(&assets.join("content"), code);
            for (_, species) in content.creatures.iter() {
                for (biome, _) in &species.def.habitat.biomes {
                    let key = biome_key(biome);
                    assert!(locale.find(&key).is_some(), "{code}: no {key}, where {} lives", species.def.name);
                }
            }
        }
    }
}
