//! What came into the pack, at the bottom right: each thing's picture, how many and its
//! name in its rarity's colour, sliding in and fading a moment later. More of the same
//! before then adds to its line, which starts its moment again; so felling a tree reads as
//! one line counting up, not a dozen. It watches the pack itself, so whatever fills it shows
//! (a drop, a harvest, a reward), but not what the player moves about with a screen open.

use bevy::prelude::*;
use voxmar_engine::block::{BlockId, Rarity};
use voxmar_engine::inventory::Inventory;

use super::HudImages;
use crate::lang::{Locale, TightLine};
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::ui::motion::{Arrive, Bounce};
use crate::ui::skin::PX;
use crate::ui::widgets::{BODY, SHADOW, UiFont, rarity_color, shadowed, space};

/// Seconds a line stays after the last of its things came, the last of them fading.
const SECONDS: f32 = 2.6;
const FADE: f32 = 0.5;
/// Rarer things stay this many times as long.
const RARE_STAYS: f32 = 2.0;
/// Lines at once; the oldest makes way.
const LINES: usize = 6;

pub struct FeedPlugin;

impl Plugin for FeedPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Feed>()
            .add_systems(PostStartup, spawn)
            .add_systems(Update, ((watch, draw).chain(), clear_of_tips).run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut feed: ResMut<Feed>, mut lines: Query<&mut Visibility, With<Line>>| {
                *feed = Feed::default();
                lines.iter_mut().for_each(|mut shown| *shown = Visibility::Hidden);
            });
    }
}

/// Something that came in: how many since its line appeared, and when the last did.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Got {
    item: BlockId,
    count: u32,
    at: f32,
}

#[derive(Resource, Default)]
struct Feed {
    lines: Vec<Got>,
    /// The pack when last looked at, while the feed was watching; none once a screen opened.
    pack: Option<Inventory>,
}

impl Feed {
    fn add(&mut self, item: BlockId, count: u32, now: f32) {
        if let Some(got) = self.lines.iter_mut().find(|got| got.item == item) {
            (got.count, got.at) = (got.count + count, now);
            return;
        }
        if self.lines.len() == LINES {
            self.lines.remove(0);
        }
        self.lines.push(Got { item, count, at: now });
    }
}

/// How many of each thing `now` holds that `before` did not.
fn gained(before: &Inventory, now: &Inventory) -> Vec<(BlockId, u32)> {
    let count = |pack: &Inventory, item: BlockId| pack.count(item) + pack.pouched(item) as u32;
    let mut found: Vec<(BlockId, u32)> = Vec::new();
    for item in now.slots.iter().flatten().map(|stack| stack.item).chain(now.pouched.iter().map(|&(item, _)| item)) {
        if found.iter().any(|(known, _)| *known == item) {
            continue;
        }
        let (was, is) = (count(before, item), count(now, item));
        found.push((item, is.saturating_sub(was)));
    }
    found.retain(|(_, more)| *more > 0);
    found
}

fn watch(time: Res<Time>, ui: Res<UiState>, player: Res<LocalPlayer>, launch: Res<Launch>, mut feed: ResMut<Feed>) {
    // The first of the server's word is what they already had; a creative hand fills itself.
    if !player.joined || player.states == 0 || ui.inventory_open || ui.menu_open || player.dead {
        if feed.pack.is_some() {
            feed.pack = None;
        }
        return;
    }
    let same = feed.pack.as_ref().is_some_and(|pack| pack.slots == player.inventory.slots && pack.pouched == player.inventory.pouched);
    let now = time.elapsed_secs();
    let stays = |got: &Got| if launch.content.blocks.def(got.item).rarity == Rarity::Common { SECONDS } else { SECONDS * RARE_STAYS };
    if feed.lines.iter().any(|got| now - got.at >= stays(got)) {
        feed.lines.retain(|got| now - got.at < stays(got));
    }
    if same {
        return;
    }
    if let Some(before) = feed.pack.replace(player.inventory.clone()) {
        for (item, count) in gained(&before, &player.inventory) {
            feed.add(item, count, now);
        }
    }
}

#[derive(Component)]
struct Line(usize);
#[derive(Component)]
struct LineIcon(usize);
#[derive(Component)]
struct LineWords(usize);

/// The lines together, over a tip while one shows in their corner.
#[derive(Component)]
struct Column;

fn clear_of_tips(tip: Query<(&Visibility, &ComputedNode), With<super::tips::TipPlate>>, mut column: Query<&mut Node, With<Column>>) {
    let over = tip.single().ok().filter(|(shown, _)| **shown != Visibility::Hidden).map_or(0.0, |(_, tip)| tip.size().y * tip.inverse_scale_factor() + space::GAP);
    let Ok(mut node) = column.single_mut() else { return };
    let bottom = Val::Px(space::SECTION + over);
    if node.bottom != bottom {
        node.bottom = bottom;
    }
}

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let column = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(space::SECTION),
        bottom: Val::Px(space::SECTION),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexEnd,
        row_gap: Val::Px(PX),
        ..default()
    };
    commands.spawn((column, Column, GlobalZIndex(0))).with_children(|column| {
        for i in 0..LINES {
            let line = Node { align_items: AlignItems::Center, column_gap: Val::Px(space::INNER), ..default() };
            column.spawn((line, Line(i), Visibility::Hidden)).with_children(|line| {
                line.spawn((shadowed(&font.0, "", BODY, Color::WHITE), TightLine, LineWords(i)));
                line.spawn((Node { width: Val::Px(16.0 * PX), height: Val::Px(16.0 * PX), ..default() }, ImageNode::default(), LineIcon(i)));
            });
        }
    });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    launch: Res<Launch>,
    locale: Res<Locale>,
    images: Res<HudImages>,
    feed: Res<Feed>,
    mut lines: Query<(Entity, &Line, &mut Visibility, &mut Node)>,
    mut icons: Query<(Entity, &LineIcon, &mut ImageNode)>,
    mut words: Query<(&LineWords, &mut Text, &mut TextColor, &mut TextShadow)>,
    mut drawn: Local<Vec<Got>>,
) {
    if feed.lines.is_empty() && drawn.is_empty() {
        return;
    }
    let now = time.elapsed_secs();
    let blocks = &launch.content.blocks;
    let alpha = |got: &Got| {
        let stays = if blocks.def(got.item).rarity == Rarity::Common { SECONDS } else { SECONDS * RARE_STAYS };
        ((got.at + stays - now) / FADE).clamp(0.0, 1.0)
    };
    for (entity, line, mut shown, mut node) in &mut lines {
        let got = feed.lines.get(line.0);
        shown.set_if_neq(if got.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let display = if got.is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        if got.is_some_and(|got| !drawn.iter().any(|was| was.item == got.item)) {
            commands.entity(entity).insert(Arrive::slide(Vec2::new(70.0, 0.0)));
        }
    }
    for (entity, icon, mut image) in &mut icons {
        let Some(got) = feed.lines.get(icon.0) else { continue };
        let picture = images.icons.get(got.item.0 as usize).cloned().unwrap_or_default();
        if image.image != picture {
            image.image = picture;
        }
        image.color = Color::WHITE.with_alpha(alpha(got));
        if drawn.iter().any(|was| was.item == got.item && was.count < got.count) {
            commands.entity(entity).insert(Bounce::by(0.3));
        }
    }
    for (line, mut text, mut color, mut shadow) in &mut words {
        let Some(got) = feed.lines.get(line.0) else { continue };
        let def = blocks.def(got.item);
        let value = locale.format("hud.got", &[("count", &got.count), ("item", &locale.block(def))]);
        if text.0 != value {
            text.0 = value;
        }
        let alpha = alpha(got);
        color.set_if_neq(TextColor(rarity_color(def.rarity).with_alpha(alpha)));
        shadow.color = SHADOW.with_alpha(SHADOW.alpha() * alpha);
    }
    drawn.clone_from(&feed.lines);
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxmar_engine::inventory::ItemStack;

    fn pack(stacks: &[(u16, u8)]) -> Inventory {
        let mut pack = Inventory::default();
        for (slot, &(item, count)) in pack.slots.iter_mut().zip(stacks) {
            *slot = Some(ItemStack::new(BlockId(item), count));
        }
        pack
    }

    #[test]
    fn only_what_came_in_is_news() {
        let (before, now) = (pack(&[(1, 5), (2, 3)]), pack(&[(2, 3), (1, 7), (3, 1)]));
        let mut news = gained(&before, &now);
        news.sort();
        assert_eq!(news, [(BlockId(1), 2), (BlockId(3), 1)], "moved about, a stack is not news");
        assert!(gained(&now, &before).is_empty(), "nor is what was used");
    }

    #[test]
    fn more_of_the_same_adds_to_its_line() {
        let mut feed = Feed::default();
        feed.add(BlockId(1), 1, 0.0);
        feed.add(BlockId(2), 1, 0.5);
        feed.add(BlockId(1), 2, 1.0);
        assert_eq!(feed.lines, [Got { item: BlockId(1), count: 3, at: 1.0 }, Got { item: BlockId(2), count: 1, at: 0.5 }]);
        (3..20).for_each(|item| feed.add(BlockId(item), 1, 2.0));
        assert_eq!(feed.lines.len(), LINES);
        assert_eq!(feed.lines.last().unwrap().item, BlockId(19), "the oldest make way");
    }
}
