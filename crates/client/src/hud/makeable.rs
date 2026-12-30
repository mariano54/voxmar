//! What the player can make, beside the inventory's slots: from what is in the pack (and,
//! standing in their home, its stores, as laying a recipe takes from them too), the
//! recipes ready to make now first, then those that want a crafting table, a level or a
//! station, then those nearly there (half or more of what they take is in the pack). A
//! click on one ready to make lays it in the grid (`core:lay`, Shift for as many sets as a
//! stack holds); on any other, the recipe viewer opens on it. Each says what it takes, what
//! is short in red, and shows where or at what level it is made; the line under the list
//! puts that in words for the one pointed at.
//!
//! It reads the recipe book (`voxmar_engine::recipe_book`), so a package's recipes show
//! here with no more work.

use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use rustc_hash::FxHashMap;
use voxmar_engine::block::BlockId;
use voxmar_engine::content::Content;
use voxmar_engine::craft::Recipe;
use voxmar_engine::recipe_book::{Method, RecipeBook};
use voxmar_engine::skill::SkillId;

use super::HudImages;
use crate::lang::{Locale, TightLine};
use crate::menu::Screen;
use crate::net::Net;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::ui::skin::{PX, Piece};
use crate::ui::sound::Silent;
use crate::ui::widgets::{BODY, ERROR, HoverLight, MUTED, SOFT, ScrollList, UiFont, shadowed, space, spawn_scroll_more, text};

pub struct MakeablePlugin;

impl Plugin for MakeablePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>().add_systems(Update, (draw, pick, say).chain().after(super::inventory::InventorySystems).run_if(in_state(Screen::InGame)));
    }
}

/// What stands between the player and making a thing, from what is in the pack.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reach {
    /// All it takes is here: a click lays it in the grid.
    Ready,
    /// All it takes is here, but it is made at a crafting table.
    Table,
    /// All it takes is here, but it wants this level in this skill.
    Level(SkillId, u8),
    /// All it takes is here, but it opens in a later age (`farm`), once that age's rite is
    /// done.
    Age(String),
    /// Cooked, fired or smelted at a station (blocks with this tag); what goes in is here.
    Station(String),
    /// Half or more of it is here; these are short, and by how many.
    Short(Vec<(BlockId, u32)>),
}

impl Reach {
    /// The order it is shown in: ready first, then wanting one thing, then short (fewest
    /// short first), and last what opens in a later age: nothing done now makes it, so it
    /// never crowds out what can be.
    pub(crate) fn rank(&self) -> u32 {
        match self {
            Reach::Ready => 0,
            Reach::Table => 1,
            Reach::Level(..) => 2,
            Reach::Station(_) => 3,
            Reach::Short(items) => 4 + items.iter().map(|&(_, n)| n).sum::<u32>(),
            Reach::Age(_) => u32::MAX,
        }
    }
}

/// A thing the player can make, or nearly: how, and what stands in the way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Makeable {
    pub output: BlockId,
    /// For a crafting way, its recipes: the first (in content order) and how many follow
    /// it, as the recipe book's entry has them.
    pub recipes: Option<(usize, usize)>,
    pub reach: Reach,
    /// What it takes by its nearest way: each item, how many, and whether they are here.
    pub needs: Vec<(BlockId, u32, bool)>,
}

/// What the pack holds, by item, for laying: its slots, its pouches, the crafting grid and
/// the pointer (both go back into the pack when a recipe is laid).
pub(crate) fn held(inventory: &voxmar_engine::inventory::Inventory) -> FxHashMap<BlockId, u32> {
    let mut have: FxHashMap<BlockId, u32> = FxHashMap::default();
    for stack in inventory.slots.iter().chain(inventory.craft.iter()).chain(std::iter::once(&inventory.cursor)).flatten() {
        *have.entry(stack.item).or_default() += stack.count as u32;
    }
    for &(item, n) in &inventory.pouched {
        *have.entry(item).or_default() += n as u32;
    }
    have
}

/// What laying a recipe can take from: the pack (`held`) and, while the player stands in
/// their home, what its stores hold, as the server sends it (`Vitals::home_stores`).
pub(crate) fn within_reach(player: &LocalPlayer) -> FxHashMap<BlockId, u32> {
    let mut have = held(&player.inventory);
    for &(item, n) in &player.vitals.home_stores {
        *have.entry(item).or_default() += n;
    }
    have
}

/// How near one crafting recipe is, or None when too little of it is here to show.
/// `lacks` says what else a recipe wants that the player does not have, if anything: a
/// later age (`Reach::Age`) or a level (`Reach::Level`).
pub(crate) fn reach(recipe: &Recipe, have: &FxHashMap<BlockId, u32>, at_table: bool, lacks: &dyn Fn(&Recipe) -> Option<Reach>) -> Option<Reach> {
    let short = recipe.short(have);
    let cells = recipe.alternatives().iter().flatten().count() as u32;
    let missing: u32 = short.iter().map(|&(_, n)| n).sum();
    if 2 * missing > cells {
        return None;
    }
    // A later age stands before any table or shortage: nothing gathered makes it yet.
    Some(match lacks(recipe) {
        Some(age @ Reach::Age(_)) => age,
        _ if !short.is_empty() => Reach::Short(short),
        _ if recipe.needs_table() && !at_table => Reach::Table,
        Some(wanted) => wanted,
        None => Reach::Ready,
    })
}

/// What `recipe` takes from `have`: what is here first, then what is short.
fn needs(recipe: &Recipe, have: &FxHashMap<BlockId, u32>) -> Vec<(BlockId, u32, bool)> {
    let mut left = have.clone();
    let mut here: Vec<(BlockId, u32, bool)> = Vec::new();
    for accepts in recipe.alternatives().into_iter().flatten() {
        let Some(&item) = accepts.iter().find(|item| left.get(item).copied().unwrap_or(0) > 0) else { continue };
        *left.get_mut(&item).expect("found with some left") -= 1;
        match here.iter_mut().find(|(known, ..)| *known == item) {
            Some((_, n, _)) => *n += 1,
            None => here.push((item, 1, true)),
        }
    }
    here.into_iter().chain(recipe.short(have).into_iter().map(|(item, n)| (item, n, false))).collect()
}

/// Everything the player can make or nearly, from the book and what they hold, in the
/// order it is shown; each thing once, by its nearest way.
#[cfg(test)]
pub(crate) fn plan(content: &Content, book: &RecipeBook, have: &FxHashMap<BlockId, u32>, at_table: bool, lacks: &dyn Fn(&Recipe) -> Option<Reach>) -> Vec<Makeable> {
    plan_cooking_from(content, book, have, have, at_table, lacks)
}

/// As `plan`, with what a fire or stove cooks counted from `cooks` alone: a fire cooks
/// what is in hand, never what lies in the home's stores, so raw meat only in the barrel is
/// not shown as cooked at a campfire.
pub(crate) fn plan_cooking_from(content: &Content, book: &RecipeBook, have: &FxHashMap<BlockId, u32>, cooks: &FxHashMap<BlockId, u32>, at_table: bool, lacks: &dyn Fn(&Recipe) -> Option<Reach>) -> Vec<Makeable> {
    let recipes: Vec<&Recipe> = content.recipes.iter().collect();
    let mut found: Vec<Makeable> = Vec::new();
    for entry in book.entries() {
        let near = match &entry.method {
            // Its `ways` recipes, not one for each of the variants it shows (a tag cell shows
            // each item it takes in turn).
            Method::Craft { first, ways, .. } => recipes
                .iter()
                .skip(*first)
                .take(*ways)
                .filter_map(|recipe| reach(recipe, have, at_table, lacks).map(|reach| (reach, recipe)))
                .min_by_key(|(reach, _)| reach.rank())
                .map(|(reach, recipe)| Makeable { output: entry.output, recipes: Some((*first, *ways)), reach, needs: needs(recipe, have) }),
            // Cooked: from what is in hand, as many as one go takes, with what else it takes
            // (three copper ingots and a tin ore make bronze), or short of those.
            Method::Cook { input, uses, with, station, .. } if cooks.get(input).is_some_and(|&n| n > 0) => {
                let count = |item: &BlockId| cooks.get(item).copied().unwrap_or(0);
                let needs = std::iter::once((*input, *uses)).chain(with.iter().copied()).map(|(item, n)| (item, n as u32, count(&item) >= n as u32)).collect();
                let short: Vec<(BlockId, u32)> = std::iter::once((*input, *uses))
                    .chain(with.iter().copied())
                    .filter_map(|(item, n)| (count(&item) < n as u32).then(|| (item, n as u32 - count(&item))))
                    .collect();
                let reach = if short.is_empty() { Reach::Station(station.clone()) } else { Reach::Short(short) };
                Some(Makeable { output: entry.output, recipes: None, reach, needs })
            }
            _ => None,
        };
        let Some(near) = near else { continue };
        match found.iter_mut().find(|m| m.output == near.output) {
            Some(seen) if near.reach.rank() < seen.reach.rank() => *seen = near,
            Some(_) => {}
            None => found.push(near),
        }
    }
    // Stable: within a rank, in the order the content gives them.
    found.sort_by_key(|m| m.reach.rank());
    found
}

/// What a recipe wants that `player` lacks, as the server judges it: a later age whose rite
/// they have not done (`closed`), else a level (`short_of`).
pub(crate) fn lacks<'a>(content: &'a Content, player: &'a LocalPlayer) -> impl Fn(&Recipe) -> Option<Reach> + 'a {
    move |recipe: &Recipe| closed(content, player, recipe).map(Reach::Age).or_else(|| short_of(content, player, recipe).map(|(skill, level)| Reach::Level(skill, level)))
}

/// The later age a recipe opens in, while `player` has not done its rite (the quests they
/// are told are done, as the server counts them).
pub(crate) fn closed(content: &Content, player: &LocalPlayer, recipe: &Recipe) -> Option<String> {
    let done = |quest: &str| player.quests.iter().any(|s| s.done && s.name == quest);
    recipe.age.clone().filter(|age| !content.quests.opened(age, &done))
}

/// The level a recipe wants that `player` lacks, as the server judges it (boosts and
/// schematics counted).
pub(crate) fn short_of(content: &Content, player: &LocalPlayer, recipe: &Recipe) -> Option<(SkillId, u8)> {
    let (skills, effects, blocks) = (&content.skills, &content.effects, &content.blocks);
    recipe
        .skill
        .filter(|&skill| {
            let boosted = voxmar_engine::level::check_level(skills, effects, &player.skills, &player.vitals.effects, skill);
            !voxmar_engine::level::meets_recipe(recipe, skills.level(player.skills.xp(skill)), boosted, &player.inventory, blocks)
        })
        .map(|skill| (skill, recipe.level))
}

/// The words for what stands in the way of `output` ("Stone Axe: still needs 1 Stick").
pub(crate) fn words(locale: &Locale, content: &Content, output: BlockId, reach: &Reach) -> String {
    let item = locale.block(content.blocks.def(output));
    let block = |tag: &str| content.blocks.tagged(tag).next().map_or_else(|| tag.to_owned(), |b| locale.block(content.blocks.def(b)));
    match reach {
        Reach::Ready => locale.format("make.ready", &[("item", &item)]),
        Reach::Table => locale.format("make.table", &[("item", &item), ("table", &block("crafting_table"))]),
        Reach::Level(skill, level) => locale.format("make.level", &[("item", &item), ("skill", &locale.skill(content.skills.get(*skill))), ("level", level)]),
        Reach::Age(age) => locale.format("make.age", &[("item", &item), ("age", &locale.get(&format!("quest.age.{age}")))]),
        Reach::Station(station) => locale.format("make.station", &[("item", &item), ("station", &block(station))]),
        Reach::Short(short) => {
            let items: Vec<String> = short.iter().map(|&(i, n)| locale.format("multiblock.fuel_stack", &[("count", &n), ("item", &locale.block(content.blocks.def(i)))])).collect();
            locale.format("make.short", &[("item", &item), ("items", &items.join(locale.get("language.comma")))])
        }
    }
}

/// Things side by side on the list.
const COLUMNS: u16 = 2;
/// Ingredients a thing shows at most.
const NEEDS: usize = 5;

/// The section: the list, then the line saying what the one pointed at wants.
#[derive(Component)]
pub(super) struct MakeSection;
#[derive(Component)]
pub(crate) struct MakeList;
#[derive(Component)]
pub(crate) struct MakeLine;
/// A thing on the list, by its place in the plan drawn.
#[derive(Component)]
pub(crate) struct MakeCell(pub usize);

/// The plan drawn last, for the clicks and the line.
#[derive(Resource, Default)]
pub(crate) struct Drawn(pub Vec<Makeable>);

/// The section, taking what room `parent` leaves it.
pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    let section = Node { flex_grow: 1.0, min_height: Val::ZERO, flex_direction: FlexDirection::Column, row_gap: Val::Px(space::GAP), ..default() };
    parent.spawn((section, MakeSection)).with_children(|section| {
        let tray = Node { flex_grow: 1.0, flex_basis: Val::ZERO, min_height: Val::ZERO, padding: UiRect::all(Val::Px(space::HAIR + PX)), ..default() };
        section.spawn((tray, Piece::Tray.image())).with_children(|tray| {
            let list = Node {
                display: Display::Grid,
                width: Val::Percent(100.0),
                grid_template_columns: RepeatedGridTrack::flex(COLUMNS, 1.0),
                // As tall as its words, however little room the list has: it scrolls.
                grid_auto_rows: vec![GridTrack::max_content()],
                align_content: AlignContent::Start,
                row_gap: Val::Px(PX),
                column_gap: Val::Px(PX),
                overflow: Overflow::scroll_y(),
                ..default()
            };
            let list = tray.spawn((list, MakeList, ScrollList)).id();
            spawn_scroll_more(tray, font, list);
        });
        // Two lines' room, so the list above stands still whatever is said.
        section.spawn((Node { height: Val::Px(20.0 * PX), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },)).with_child((MakeLine, text(font, "", BODY, MUTED)));
    });
}

/// Draws the list again when what can be made changes.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    launch: Res<Launch>,
    (images, font, locale): (Res<HudImages>, Res<UiFont>, Res<Locale>),
    viewer: Res<super::recipes::RecipeViewer>,
    list: Query<Entity, With<MakeList>>,
    mut drawn: ResMut<Drawn>,
) {
    let (Some(book), Ok(list)) = (viewer.book(), list.single()) else { return };
    if !ui.inventory_open {
        return;
    }
    let content = &launch.content;
    let lacks = lacks(content, &player);
    let plan = plan_cooking_from(content, book, &within_reach(&player), &held(&player.inventory), player.station.is_some(), &lacks);
    if drawn.0 == plan && !locale.is_changed() {
        return;
    }
    let icon = |item: BlockId| images.icons.get(item.0 as usize).cloned().unwrap_or_default();
    let font = &font.0;
    commands.entity(list).despawn_children().with_children(|list| {
        for (i, makeable) in plan.iter().enumerate() {
            let ready = makeable.reach == Reach::Ready;
            let row = Node {
                min_height: Val::Px(26.0 * PX),
                align_items: AlignItems::Center,
                column_gap: Val::Px(space::INNER),
                padding: UiRect::all(Val::Px(space::INNER)),
                min_width: Val::ZERO,
                ..default()
            };
            let piece = if ready { Piece::SlotReady } else { Piece::Slot };
            list.spawn((Button, Silent, MakeCell(i), RelativeCursorPosition::default(), HoverLight, row, piece.image())).with_children(|row| {
                let side = Val::Px(16.0 * PX);
                // Not ready, faint: there, but not yet.
                let tint = if ready { Color::WHITE } else { Color::srgba(1.0, 1.0, 1.0, 0.55) };
                row.spawn((Node { width: side, height: side, flex_shrink: 0.0, ..default() }, ImageNode::new(icon(makeable.output)).with_color(tint)));
                let words = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(PX), min_width: Val::ZERO, flex_basis: Val::ZERO, flex_grow: 1.0, ..default() };
                row.spawn(words).with_children(|words| {
                    let def = content.blocks.def(makeable.output);
                    let color = if ready { crate::ui::widgets::rarity_color(def.rarity) } else { SOFT };
                    words.spawn(shadowed(font, locale.block(def), BODY, color));
                    words.spawn(Node { flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, column_gap: Val::Px(space::HAIR), row_gap: Val::Px(PX), ..default() }).with_children(|needs| {
                        for &(item, count, here) in makeable.needs.iter().take(NEEDS) {
                            spawn_small(needs, icon(item));
                            needs.spawn((text(font, count.to_string(), BODY, if here { MUTED } else { ERROR }), TightLine));
                        }
                        // Where it is made, or the level it wants.
                        match &makeable.reach {
                            Reach::Table | Reach::Station(_) => {
                                let tag = if let Reach::Station(tag) = &makeable.reach { tag } else { "crafting_table" };
                                if let Some(station) = content.blocks.tagged(tag).next() {
                                    needs.spawn((text(font, "·", BODY, MUTED), TightLine));
                                    spawn_small(needs, icon(station));
                                }
                            }
                            Reach::Level(skill, level) => {
                                needs.spawn((text(font, "·", BODY, MUTED), TightLine));
                                spawn_small(needs, images.skills.get(skill.0 as usize).cloned().unwrap_or_default());
                                needs.spawn((text(font, level.to_string(), BODY, ERROR), TightLine));
                            }
                            Reach::Age(_) => {
                                needs.spawn((Node { width: Val::Px(8.0 * PX), height: Val::Px(8.0 * PX), flex_shrink: 0.0, ..default() }, Piece::QuestLocked.image()));
                            }
                            Reach::Ready | Reach::Short(_) => {}
                        }
                    });
                });
            });
        }
    });
    drawn.0 = plan;
}

/// A picture half a slot across, beside its count.
fn spawn_small(parent: &mut ChildSpawnerCommands, image: Handle<Image>) {
    let side = Val::Px(8.0 * PX);
    parent.spawn((Node { width: side, height: side, flex_shrink: 0.0, ..default() }, ImageNode::new(image)));
}

/// A click on one ready lays it in the grid (Shift: as many sets as a stack holds); on any
/// other, the recipe viewer opens on it.
fn pick(
    cells: Query<(&MakeCell, &Interaction), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    drawn: Res<Drawn>,
    player: Res<LocalPlayer>,
    net: Res<Net>,
    actions: Res<crate::Actions>,
    mut viewer: ResMut<super::recipes::RecipeViewer>,
    mut ui: ResMut<UiState>,
) {
    if !ui.inventory_open || ui.recipes_open || player.inventory.cursor.is_some() {
        return;
    }
    for (cell, interaction) in &cells {
        let (Interaction::Pressed, Some(makeable)) = (interaction, drawn.0.get(cell.0)) else { continue };
        match (&makeable.reach, makeable.recipes, actions.0.id("core:lay")) {
            (Reach::Ready, Some((first, ways)), Some(lay)) => {
                let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
                let count = if shift { voxmar_engine::inventory::MAX_STACK } else { 1 };
                let target = voxmar_engine::action::ActionTarget::Recipe { first: first as u16, ways: ways.min(u8::MAX as usize) as u8, count };
                net.propose_from(&player, lay, target);
            }
            _ => {
                viewer.open(makeable.output, false);
                ui.recipes_open = true;
            }
        }
    }
}

/// The line under the cells: what the one pointed at wants, or how many are ready.
fn say(ui: Res<UiState>, launch: Res<Launch>, locale: Res<Locale>, drawn: Res<Drawn>, cells: Query<(&MakeCell, &RelativeCursorPosition)>, mut line: Query<&mut Text, With<MakeLine>>) {
    if !ui.inventory_open {
        return;
    }
    let Ok(mut line) = line.single_mut() else { return };
    let pointed = cells.iter().find(|(_, cursor)| cursor.cursor_over()).and_then(|(cell, _)| drawn.0.get(cell.0));
    let words = match pointed {
        Some(makeable) => words(&locale, &launch.content, makeable.output, &makeable.reach),
        None if drawn.0.is_empty() => locale.get("make.none").to_owned(),
        None => {
            let ready = drawn.0.iter().filter(|m| m.reach == Reach::Ready).count();
            locale.format("make.summary", &[("ready", &ready)])
        }
    };
    if line.0 != words {
        line.0 = words;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap()
    }

    fn have(content: &Content, items: &[(&str, u32)]) -> FxHashMap<BlockId, u32> {
        items.iter().map(|&(name, n)| (content.blocks.id(name).unwrap_or_else(|| panic!("no {name}")), n)).collect()
    }

    fn find<'a>(plan: &'a [Makeable], content: &Content, name: &str) -> Option<&'a Makeable> {
        let id = content.blocks.id(name)?;
        plan.iter().find(|m| m.output == id)
    }

    /// Standing in their home, what its stores hold counts as within reach, as the
    /// server lays from it: four planks in the barrel and none in the pack make a table.
    #[test]
    fn the_home_stores_count_toward_what_can_be_made() {
        let content = content();
        let book = RecipeBook::new(&content);
        let none = |_: &Recipe| None;
        let mut player = LocalPlayer::default();
        let planks = content.blocks.id("base:oak_planks").unwrap();
        player.vitals.home_stores = vec![(planks, 4)];
        player.inventory.slots[0] = Some(voxmar_engine::inventory::ItemStack::new(planks, 1));
        assert_eq!(within_reach(&player).get(&planks), Some(&5), "the pack's and the stores' together");
        let made = plan(&content, &book, &within_reach(&player), false, &none);
        assert_eq!(find(&made, &content, "base:crafting_table").map(|m| &m.reach), Some(&Reach::Ready));
        player.vitals.home_stores.clear();
        let away = plan(&content, &book, &within_reach(&player), false, &none);
        assert_ne!(find(&away, &content, "base:crafting_table").map(|m| &m.reach), Some(&Reach::Ready), "one plank alone is not a table");
    }

    /// A later age's recipe says so before what it is short of or where it is made: a
    /// Nomad player is not sent gathering for it.
    #[test]
    fn a_later_age_is_said_before_a_shortage() {
        let content = content();
        let book = RecipeBook::new(&content);
        let pit_kiln = content.recipes.iter().find(|r| content.blocks.def(r.output).name == "base:pit_kiln").unwrap();
        let closed = |r: &Recipe| r.age.clone().map(Reach::Age);
        let three = have(&content, &[("base:cobblestone", 3)]);
        assert_eq!(reach(pit_kiln, &three, false, &closed), Some(Reach::Age("farm".into())), "three of five held, the age first");
        let made = plan(&content, &book, &three, false, &closed);
        assert_eq!(find(&made, &content, "base:pit_kiln").map(|m| &m.reach), Some(&Reach::Age("farm".into())));
        assert!(reach(pit_kiln, &FxHashMap::default(), false, &closed).is_none(), "too little held to show at all");
        // Shown after everything short: the later age never crowds out the top rows.
        let pack = have(&content, &[("base:cobblestone", 3), ("base:oak_planks", 3), ("base:stick", 1), ("base:fired_clay", 4)]);
        let made = plan(&content, &book, &pack, false, &closed);
        let first_age = made.iter().position(|m| matches!(m.reach, Reach::Age(_))).expect("a later age's station shown");
        let last_short = made.iter().rposition(|m| matches!(m.reach, Reach::Short(_))).expect("something short shown");
        assert!(last_short < first_age, "a later age comes after every shortage: {:?}", made.iter().map(|m| m.reach.rank()).collect::<Vec<_>>());
    }

    /// A log in an empty pack makes planks at once; with planks, sticks and a crafting
    /// table are ready, ahead of anything wanting a table; what is too far off is not
    /// shown, and each thing shows once.
    #[test]
    fn what_can_be_made_comes_first_and_what_is_far_off_is_not_shown() {
        let content = content();
        let book = RecipeBook::new(&content);
        let none = |_: &Recipe| None;
        assert!(plan(&content, &book, &FxHashMap::default(), false, &none).is_empty(), "an empty pack makes nothing");
        let plan_log = plan(&content, &book, &have(&content, &[("base:oak_log", 1)]), false, &none);
        assert_eq!(find(&plan_log, &content, "base:oak_planks").map(|m| &m.reach), Some(&Reach::Ready));
        assert_eq!(plan_log[0].reach, Reach::Ready);
        let planks = plan(&content, &book, &have(&content, &[("base:oak_planks", 4), ("base:stone_head", 3), ("base:stick", 2)]), false, &none);
        for name in ["base:stick", "base:crafting_table"] {
            assert_eq!(find(&planks, &content, name).map(|m| &m.reach), Some(&Reach::Ready), "{name}");
        }
        assert_eq!(find(&planks, &content, "base:stone_pickaxe").map(|m| &m.reach), Some(&Reach::Table), "three by three wants a table");
        let first_table = planks.iter().position(|m| m.reach == Reach::Table).unwrap();
        assert!(planks[..first_table].iter().all(|m| m.reach == Reach::Ready), "ready ones first");
        // At a table, it is ready.
        let at_table = plan(&content, &book, &have(&content, &[("base:stone_head", 3), ("base:stick", 2)]), true, &none);
        assert_eq!(find(&at_table, &content, "base:stone_pickaxe").map(|m| &m.reach), Some(&Reach::Ready));
        let mut outputs: Vec<BlockId> = planks.iter().map(|m| m.output).collect();
        outputs.sort();
        outputs.dedup();
        assert_eq!(outputs.len(), planks.len(), "each thing once");
        // One stick of a pickaxe's five: too far off to show.
        let stick = plan(&content, &book, &have(&content, &[("base:stick", 1)]), true, &none);
        assert!(find(&stick, &content, "base:stone_pickaxe").is_none());
    }

    /// Short of a little, it says what and how many; wanting a level, which; cooked, where.
    /// A crafted entry is made by its `ways` recipes from `first`, each making it, however
    /// many variants a tag cell gives it (a stone head shows each toolstone in turn): two
    /// planks make sticks, not a chopping block, and a stone head and a stick no grindstone.
    #[test]
    fn a_craft_entry_reaches_only_its_own_recipes() {
        let content = content();
        let book = RecipeBook::new(&content);
        let none = |_: &Recipe| None;
        let recipes: Vec<&Recipe> = content.recipes.iter().collect();
        for entry in book.entries() {
            let Method::Craft { first, ways, .. } = &entry.method else { continue };
            for recipe in &recipes[*first..*first + *ways] {
                assert_eq!(recipe.output, entry.output, "{}'s recipes from {first} for {ways}", content.blocks.def(entry.output).name);
            }
        }
        let planks = plan(&content, &book, &have(&content, &[("base:oak_planks", 2)]), false, &none);
        assert_eq!(find(&planks, &content, "base:stick").map(|m| &m.reach), Some(&Reach::Ready));
        assert_ne!(find(&planks, &content, "base:chopping_block").map(|m| &m.reach), Some(&Reach::Ready), "two planks are no chopping block");
        let head = plan(&content, &book, &have(&content, &[("base:stone_head", 1), ("base:stick", 1)]), false, &none);
        for name in ["base:grindstone", "base:stone_head"] {
            assert_ne!(find(&head, &content, name).map(|m| &m.reach), Some(&Reach::Ready), "{name} from a stone head and a stick");
        }
        for made in planks.iter().chain(&head) {
            if let Some((first, ways)) = made.recipes {
                assert!(recipes[first..first + ways].iter().all(|r| r.output == made.output), "{}", content.blocks.def(made.output).name);
            }
        }
    }

    #[test]
    fn what_stands_in_the_way_is_named() {
        let content = content();
        let book = RecipeBook::new(&content);
        let none = |_: &Recipe| None;
        let plan_short = plan(&content, &book, &have(&content, &[("base:stone_head", 3), ("base:stick", 1)]), true, &none);
        let stick = content.blocks.id("base:stick").unwrap();
        assert_eq!(find(&plan_short, &content, "base:stone_pickaxe").map(|m| &m.reach), Some(&Reach::Short(vec![(stick, 1)])));
        let engineering = content.skills.id("core:engineering").unwrap();
        let lacking = |r: &Recipe| r.skill.filter(|&s| s == engineering && r.level > 0).map(|s| Reach::Level(s, r.level));
        let level = plan(&content, &book, &have(&content, &[("base:stone_head", 3), ("base:stick", 2)]), true, &lacking);
        assert_eq!(find(&level, &content, "base:stone_pickaxe").map(|m| &m.reach), Some(&Reach::Level(engineering, 1)));
        let locale = Locale::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content"), "en");
        let line = words(&locale, &content, content.blocks.id("base:stone_pickaxe").unwrap(), &Reach::Short(vec![(stick, 1)]));
        assert!(line.contains("Stone Pickaxe") && line.contains("1 Stick"), "{line}");
        let table = words(&locale, &content, content.blocks.id("base:stone_pickaxe").unwrap(), &Reach::Table);
        assert!(table.contains("Crafting Table"), "{table}");
        // Something cooked, from what goes in it.
        let (input, cooked) = content.player_cooking().next().map(|(input, recipe)| (input, recipe.output)).unwrap();
        let cook = plan(&content, &book, &[(content.blocks.item_of(input), 1)].into_iter().collect(), false, &none);
        let found = cook.iter().find(|m| m.output == cooked).expect("the cooked thing shows");
        // What a crucible takes besides what is held counts: three copper ingots alone are
        // a tin ore short of bronze, and with one carried, bronze is cooked.
        let (bronze, tin) = (content.blocks.id("base:bronze_ingot").unwrap(), content.blocks.id("base:tin_ore").unwrap());
        let copper = plan(&content, &book, &have(&content, &[("base:copper_ingot", 3)]), false, &none);
        assert_eq!(find(&copper, &content, "base:bronze_ingot").map(|m| &m.reach), Some(&Reach::Short(vec![(tin, 1)])));
        let alloy = plan(&content, &book, &have(&content, &[("base:copper_ingot", 3), ("base:tin_ore", 1)]), false, &none);
        assert!(matches!(alloy.iter().find(|m| m.output == bronze).map(|m| &m.reach), Some(Reach::Station(_))), "{alloy:?}");
        let one = plan(&content, &book, &have(&content, &[("base:copper_ingot", 1), ("base:tin_ore", 1)]), false, &none);
        let copper_ingot = content.blocks.id("base:copper_ingot").unwrap();
        assert_eq!(find(&one, &content, "base:bronze_ingot").map(|m| &m.reach), Some(&Reach::Short(vec![(copper_ingot, 2)])), "one go takes three");
        // Only in the home's stores, it is not shown cooked: a fire cooks from the hand.
        let stored: FxHashMap<BlockId, u32> = [(content.blocks.item_of(input), 1)].into_iter().collect();
        let from_stores = plan_cooking_from(&content, &book, &stored, &FxHashMap::default(), false, &none);
        assert!(from_stores.iter().all(|m| m.output != cooked), "what lies only in the stores is not cooked at a fire");
        let Reach::Station(station) = &found.reach else { panic!("{found:?}") };
        let line = words(&locale, &content, cooked, &found.reach);
        assert!(!line.contains(station.as_str()) || content.blocks.tagged(station).next().is_none(), "the station is named, not its tag: {line}");
        for code in ["en", "ja"] {
            let locale = Locale::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content"), code);
            for key in ["make.title", "make.none", "make.summary", "make.ready", "make.table", "make.level", "make.age", "make.station", "make.short"] {
                assert!(locale.find(key).is_some(), "{code} lacks {key}");
            }
        }
    }
}
