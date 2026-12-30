//! The character screen (C): the player on the left with their health and how warm they
//! feel; on the right every skill with its level and how far to the next, over the effects
//! on them. Clicking a skill opens its guide, a page of parchment over the skills: what it
//! opens up at each level, from the skill's own guide in skills.ron and every crop that
//! needs it, marked as reached or not.

use bevy::prelude::*;
use voxmar_engine::block::BlockId;
use voxmar_engine::skill::{SkillId, SkillRegistry};

use super::screens::{GameScreen, mark_screen};
use super::skills::xp_text;
use crate::lang::{Locale, Localized};
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::ui::skin::{PX, Piece};
use crate::ui::presence::{Presence, Wanted};
use crate::ui::widgets::{
    ACCENT, BODY, ButtonStyle, GOLD, HoverShade, LARGE, MUTED, Meter, SCRIM, SOFT, ScrollList, TEXT, UiFont, ink, panel, screen, set_meter, shadowed,
    space, spawn_button, spawn_heading, spawn_meter, spawn_scroll_more, spawn_section, text,
};

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Guide>()
            .init_resource::<GuideView>()
            .add_systems(PostStartup, (spawn, open_start_guide))
            .add_systems(
                Update,
                ((leave_guide, pick_skill, draw_skills, draw_guide).chain(), draw_condition, draw_combat).after(crate::ui::presence::PresenceSystems).run_if(in_state(Screen::InGame)),
            )
            .add_systems(OnExit(Screen::InGame), |mut guide: ResMut<Guide>, mut view: ResMut<GuideView>| {
                guide.0 = None;
                *view = GuideView::default();
            });
    }
}

/// The skill whose guide is open, if any.
#[derive(Resource, Default)]
pub struct Guide(pub Option<SkillId>);

/// For the gate: how many skills there are, how many tiles the screen has for them, and
/// how many of those lie wholly on screen.
pub fn skill_tiles(world: &mut World) -> (usize, usize, usize) {
    let skills = world.resource::<Launch>().content.skills.ids().count();
    let screen = world.query_filtered::<&ComputedNode, With<CharacterScreen>>().iter(world).next().map(ComputedNode::size);
    let mut tiles = world.query::<(&SkillRow, &ComputedNode, &bevy::ui::UiGlobalTransform, &InheritedVisibility)>();
    let (mut shown, mut inside) = (0, 0);
    for (_, node, place, visible) in tiles.iter(world) {
        if !visible.get() {
            continue;
        }
        shown += 1;
        let (low, high) = (place.translation - node.size() / 2.0, place.translation + node.size() / 2.0);
        if screen.is_some_and(|screen| low.min_element() >= 0.0 && high.x <= screen.x && high.y <= screen.y) {
            inside += 1;
        }
    }
    (skills, shown, inside)
}

/// Within an open guide: the kind of line shown (all when none), and the line whose page
/// is open, by its place in the guide.
#[derive(Resource, Default, Clone, PartialEq, Eq, Debug)]
pub struct GuideView {
    pub category: Option<String>,
    pub entry: Option<usize>,
}

/// A button choosing which kind of guide line shows (all of them for none).
#[derive(Component)]
struct CategoryButton(Option<String>);
/// A guide line, which opens its page.
#[derive(Component)]
struct EntryButton(usize);

/// How many guide lines and kinds of line the open guide shows (for the gate).
pub fn guide_buttons(world: &mut World) -> (usize, usize) {
    let lines = world.query_filtered::<(), With<EntryButton>>().iter(world).count();
    let kinds = world.query_filtered::<(), With<CategoryButton>>().iter(world).count();
    (lines, kinds)
}

/// A skill guide to open at startup, by the skill's name (`--guide`, for captures), with
/// the kind of line and the line's page to show.
#[derive(Resource)]
pub struct StartGuide(pub String);

/// `--guide SKILL[/KIND[/LINE]]`: the skill, then the kind of line shown and the line whose
/// page is open, by its place in the guide (`farming/planting/2`).
fn open_start_guide(start: Option<Res<StartGuide>>, launch: Res<Launch>, mut guide: ResMut<Guide>, mut view: ResMut<GuideView>) {
    let skills = &launch.content.skills;
    let Some(start) = start else { return };
    let mut parts = start.0.split('/');
    let skill = parts.next().unwrap_or_default();
    if let Some(id) = skills.ids().find(|&id| skills.get(id).name.ends_with(skill) || skills.get(id).title.eq_ignore_ascii_case(skill)) {
        guide.0 = Some(id);
        view.category = parts.next().filter(|kind| !kind.is_empty() && *kind != "all").map(str::to_owned);
        view.entry = parts.next().and_then(|line| line.parse().ok());
    }
}

#[derive(Component)]
struct CharacterScreen;
/// The list of skills, shown while no guide is open.
#[derive(Component)]
struct SkillList;
/// A skill's row in the list.
#[derive(Component)]
struct SkillRow(SkillId);
/// The guide, shown in place of the list.
#[derive(Component)]
struct GuidePage;
#[derive(Component)]
struct BackToSkills;
#[derive(Component)]
struct HealthMeter;

const WIDTH: f32 = 560.0 * PX;
const LEFT: f32 = 128.0 * PX;
const FIGURE: f32 = 123.0 * PX;
/// Skill tiles across: three, so fifteen skills stand in five rows with no scrolling.
const COLUMNS: u16 = 3;
/// The line under the skills: what can be done here, or how far the skill pointed at is.
#[derive(Component)]
struct CharacterHint;
/// The player's combat level, under their figure.
#[derive(Component)]
struct CombatLine;
/// Every skill's levels together, at the head of the skills.
#[derive(Component)]
struct TotalLine;
/// The player and how they are, put away while a guide takes the whole panel.
#[derive(Component)]
struct ConditionColumn;

fn spawn(mut commands: Commands, font: Res<UiFont>, launch: Res<Launch>) {
    let font = &font.0;
    commands.spawn((CharacterScreen, Presence::new(Wanted::Character), screen(SCRIM), GlobalZIndex(1))).with_children(|root| {
        root.spawn(panel(WIDTH)).with_children(|card| {
            spawn_heading(card, font, "screen.character");
            card.spawn(Node { column_gap: Val::Px(space::SECTION), ..default() }).with_children(|columns| {
                let left = Node { width: Val::Px(LEFT), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: Val::Px(space::INNER), ..default() };
                columns.spawn((left, ConditionColumn)).with_children(|left| {
                    // The player, as others see them, over their name and combat level.
                    let pane = Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(space::HAIR + PX)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() };
                    left.spawn((pane, Piece::Tray.image())).with_children(|pane| {
                        // The air over their head and under their feet is cut a little, or the
                        // panel would stand under the bar in a small window.
                        pane.spawn(Node { flex_grow: 1.0, height: Val::Px(FIGURE), width: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, overflow: Overflow::clip(), ..default() }).with_children(super::doll::spawn);
                        pane.spawn(shadowed(font, launch.name.clone(), BODY, TEXT));
                        pane.spawn((shadowed(font, "", BODY, GOLD), CombatLine));
                    });
                    spawn_condition(left, font);
                    super::prayers::spawn_open_button(left, font);
                });
                // Skills and effects, or one skill's guide laid over them: they set the
                // height, so the panel keeps its size whichever shows, in either language.
                let right = Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, min_width: Val::ZERO, ..default() };
                columns.spawn(right).with_children(|right| {
                    let under = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::INNER), ..default() };
                    right.spawn((under, SkillPage)).with_children(|under| {
                        under.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(space::GAP), ..default() }).with_children(|head| {
                            head.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, ..default() }).with_children(|line| spawn_section(line, font, "character.skills"));
                            head.spawn((shadowed(font, "", BODY, SOFT), crate::lang::TightLine, TotalLine));
                        });
                        let list = Node {
                            display: Display::Grid,
                            grid_template_columns: RepeatedGridTrack::flex(COLUMNS, 1.0),
                            row_gap: Val::Px(space::HAIR),
                            column_gap: Val::Px(space::HAIR),
                            align_content: AlignContent::Start,
                            margin: UiRect::bottom(Val::Px(space::INNER)),
                            ..default()
                        };
                        under.spawn((SkillList, list));
                        under.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(space::GAP), ..default() }).with_children(|head| {
                            head.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, ..default() }).with_children(|line| spawn_section(line, font, "character.effects"));
                            head.spawn((text(font, "", BODY, MUTED), crate::lang::TightLine, CharacterHint));
                        });
                        let effects = Node {
                            display: Display::Grid,
                            grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                            column_gap: Val::Px(space::GAP),
                            row_gap: Val::Px(space::INNER),
                            height: Val::Px(31.0 * PX),
                            align_content: AlignContent::Start,
                            overflow: Overflow::scroll_y(),
                            ..default()
                        };
                        let effects = under.spawn((EffectList, ScrollList, effects)).id();
                        spawn_scroll_more(under, font, effects);
                    });
                    let page = Node {
                        position_type: PositionType::Absolute,
                        top: Val::ZERO,
                        bottom: Val::ZERO,
                        left: Val::ZERO,
                        right: Val::ZERO,
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(space::INNER),
                        padding: UiRect::axes(Val::Px(space::OUTER), Val::Px(space::SECTION)),
                        overflow: Overflow::scroll_y(),
                        display: Display::None,
                        ..default()
                    };
                    let page = right.spawn((GuidePage, ScrollList, page, Piece::Page.image())).id();
                    spawn_scroll_more(right, font, page);
                });
            });
        });
        mark_screen(root, GameScreen::Character);
    });
}

/// The skills and effects, shown while no guide is open.
#[derive(Component)]
struct SkillPage;

/// Closing the screen closes the guide on it.
fn leave_guide(ui: Res<UiState>, mut guide: ResMut<Guide>, mut was_open: Local<bool>) {
    if *was_open && !ui.character_open {
        guide.0 = None;
    }
    *was_open = ui.character_open;
}

fn pick_skill(
    rows: Query<(&SkillRow, &Interaction), Changed<Interaction>>,
    back: Query<&Interaction, (Changed<Interaction>, With<BackToSkills>)>,
    categories: Query<(&CategoryButton, &Interaction), Changed<Interaction>>,
    lines: Query<(&EntryButton, &Interaction), Changed<Interaction>>,
    mut guide: ResMut<Guide>,
    mut view: ResMut<GuideView>,
) {
    for (row, interaction) in &rows {
        if *interaction == Interaction::Pressed {
            guide.0 = Some(row.0);
            *view = GuideView::default();
        }
    }
    for (category, interaction) in &categories {
        if *interaction == Interaction::Pressed {
            view.category.clone_from(&category.0);
        }
    }
    for (line, interaction) in &lines {
        if *interaction == Interaction::Pressed {
            view.entry = Some(line.0);
        }
    }
    // Back from a line's page to the guide, and from the guide to the skills.
    if back.iter().any(|i| *i == Interaction::Pressed) {
        if view.entry.is_some() {
            view.entry = None;
        } else {
            guide.0 = None;
            *view = GuideView::default();
        }
    }
}

/// A skill's level and the share of the way to the next, and the text over its meter.
fn standing(locale: &Locale, skills: &SkillRegistry, xp: u32) -> (u8, f32, String) {
    let level = skills.level(xp);
    if level >= skills.max_level() {
        return (level, 1.0, locale.format("character.xp", &[("xp", &xp_text(xp))]));
    }
    let next = skills.xp_for(level + 1);
    (level, skills.progress(xp), locale.format("character.xp_of", &[("xp", &xp_text(xp)), ("next", &xp_text(next))]))
}

/// Fills the skill list when the screen opens or the guide closes, and keeps the levels
/// current while it shows.
#[allow(clippy::too_many_arguments)]
fn draw_skills(
    mut commands: Commands,
    ui: Res<UiState>,
    guide: Res<Guide>,
    launch: Res<Launch>,
    player: Res<LocalPlayer>,
    font: Res<UiFont>,
    images: Res<super::HudImages>,
    locale: Res<Locale>,
    mut page: Query<&mut Visibility, With<SkillPage>>,
    list: Query<(Entity, Option<&Children>), With<SkillList>>,
    mut progress: Query<(&SkillProgress, &mut Node), Without<SkillList>>,
    mut hint: Query<&mut Text, (With<CharacterHint>, Without<TotalLine>)>,
    (mut total, tiles): (Query<&mut Text, (With<TotalLine>, Without<CharacterHint>)>, Query<(&SkillRow, &Interaction)>),
    mut condition: Query<&mut Node, (With<ConditionColumn>, Without<SkillProgress>)>,
) {
    let Ok((entity, rows)) = list.single() else { return };
    if locale.is_changed()
        && let Some(rows) = rows
    {
        // Written again in the new language.
        for &row in rows {
            commands.entity(row).despawn();
        }
        return;
    }
    // Hidden under an open guide, but still there: its tiles give the guide its height.
    let shown = ui.character_open;
    if let Ok(mut visibility) = page.single_mut() {
        visibility.set_if_neq(if guide.0.is_none() { Visibility::Inherited } else { Visibility::Hidden });
    }
    // A guide takes the whole panel; the list shares it with how you are.
    if let Ok(mut node) = condition.single_mut() {
        let display = if guide.0.is_some() { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    if !shown {
        return;
    }
    let skills = &launch.content.skills;
    // The skill pointed at says how far it has come; else what to do here.
    let pointed = tiles.iter().find(|(_, i)| **i != Interaction::None).map(|(row, _)| row.0).filter(|_| guide.0.is_none());
    let words = match pointed {
        Some(id) => format!("{}{}{}", locale.skill(skills.get(id)), locale.get("language.dot"), standing(&locale, skills, player.skills.xp(id)).2),
        None => locale.get("character.hint").to_owned(),
    };
    if let Ok(mut text) = hint.single_mut()
        && text.0 != words
    {
        text.0 = words;
    }
    let levels: u32 = skills.ids().map(|id| skills.level(player.skills.xp(id)) as u32).sum();
    let words = locale.format("character.total", &[("level", &levels)]);
    if let Ok(mut text) = total.single_mut()
        && text.0 != words
    {
        text.0 = words;
    }
    if rows.is_none_or(|rows| rows.is_empty()) {
        // A tile per skill: its icon, its name over a line of progress, and its level large.
        commands.entity(entity).with_children(|list| {
            for id in skills.ids() {
                let tile = Node { align_items: AlignItems::Center, column_gap: Val::Px(space::INNER), padding: UiRect::new(Val::Px(space::HAIR), Val::Px(space::INNER), Val::Px(space::HAIR), Val::Px(space::INNER)), min_width: Val::ZERO, ..default() };
                let button = spawn_button(list, &font.0, "", ButtonStyle::Secondary, SkillRow(id));
                list.commands().entity(button).insert(tile).despawn_children().with_children(|tile| {
                    let icon = images.skills.get(id.0 as usize).cloned().unwrap_or_default();
                    let slot = Node { width: Val::Px(super::SLOT), height: Val::Px(super::SLOT), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() };
                    tile.spawn((slot, Piece::Slot.image())).with_child((Node { width: Val::Px(16.0 * PX), height: Val::Px(16.0 * PX), ..default() }, ImageNode::new(icon)));
                    tile.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), flex_grow: 1.0, flex_basis: Val::ZERO, min_width: Val::ZERO, ..default() }).with_children(|words| {
                        words.spawn((shadowed(&font.0, locale.skill(skills.get(id)), BODY, TEXT), crate::lang::TightLine));
                        let track = Node { height: Val::Px(5.0 * PX), padding: UiRect::all(Val::Px(PX)), ..default() };
                        words.spawn((track, Piece::Well.image())).with_child((
                            Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
                            Piece::BarGold.image(),
                            SkillProgress(id),
                        ));
                    });
                    tile.spawn((Node { min_width: Val::Px(18.0 * PX), justify_content: JustifyContent::FlexEnd, ..default() },)).with_child((shadowed(&font.0, "", LARGE, GOLD), crate::lang::TightLine, SkillLevel(id)));
                });
            }
        });
        return;
    }
    for (bar, mut node) in &mut progress {
        let (_, share, _) = standing(&locale, skills, player.skills.xp(bar.0));
        let width = Val::Percent(share * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

/// The thin line of progress to a skill's next level.
#[derive(Component)]
struct SkillProgress(SkillId);

/// A skill's level in its row.
#[derive(Component)]
struct SkillLevel(SkillId);

/// Writes each skill's level on its tile.
fn draw_levels(launch: &Launch, player: &LocalPlayer, levels: &mut Query<(&SkillLevel, &mut Text)>) {
    for (level, mut text) in levels.iter_mut() {
        let value = launch.content.skills.level(player.skills.xp(level.0)).to_string();
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// Fills the guide when one opens, and again for another kind of line or a line's page.
#[allow(clippy::too_many_arguments)]
fn draw_guide(
    mut commands: Commands,
    guide: Res<Guide>,
    view: Res<GuideView>,
    launch: Res<Launch>,
    player: Res<LocalPlayer>,
    font: Res<UiFont>,
    locale: Res<Locale>,
    mut page: Query<(Entity, &mut Node, &mut ScrollPosition), With<GuidePage>>,
    mut levels: Query<(&SkillLevel, &mut Text)>,
    mut drawn: Local<Option<(SkillId, GuideView, u8)>>,
    images: Res<super::HudImages>,
) {
    draw_levels(&launch, &player, &mut levels);
    let Ok((entity, mut node, mut scroll)) = page.single_mut() else { return };
    let display = if guide.0.is_some() { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    // Drawn again when the level changes, too: the lines reached light up as it rises.
    let wanted = guide.0.map(|id| (id, view.clone(), launch.content.skills.level(player.skills.xp(id))));
    if *drawn == wanted && !locale.is_changed() {
        return;
    }
    *drawn = wanted;
    commands.entity(entity).despawn_children();
    scroll.0 = Vec2::ZERO;
    let Some(id) = guide.0 else { return };
    let skills = &launch.content.skills;
    let def = skills.get(id);
    let (level, share, progress) = standing(&locale, skills, player.skills.xp(id));
    let entries = super::guide::entries(&locale, &launch, id);
    let font = &font.0;
    let fallback = images.skills.get(id.0 as usize).cloned().unwrap_or_default();
    let icon_of = |item: Option<BlockId>| item.and_then(|item| images.icons.get(item.0 as usize).cloned()).unwrap_or_else(|| fallback.clone());
    // A guide line: its mark, the level it opens at and its words, faint until reached.
    let spawn_line = |list: &mut ChildSpawnerCommands, i: usize| {
        let entry = &entries[i];
        let reached = level >= entry.level;
        // A grid, so the line's words wrap to exactly the width their column gets.
        let row = Node {
            display: Display::Grid,
            grid_template_columns: vec![GridTrack::px(16.0 * PX), GridTrack::px(18.0 * PX), GridTrack::flex(1.0)],
            column_gap: Val::Px(space::GAP),
            align_items: AlignItems::Start,
            padding: UiRect::axes(Val::Px(space::HAIR), Val::Px(PX)),
            flex_shrink: 0.0,
            border: UiRect::bottom(Val::Px(PX)),
            ..default()
        };
        list.spawn((Button, EntryButton(i), HoverShade(ink::SHADE), row, BorderColor::all(ink::MUTED.with_alpha(0.22)))).with_children(|row| {
            let tint = if reached { Color::WHITE } else { Color::srgba(1.0, 1.0, 1.0, 0.45) };
            row.spawn((Node { width: Val::Px(16.0 * PX), height: Val::Px(16.0 * PX), ..default() }, ImageNode::new(icon_of(entry.icon)).with_color(tint)));
            // One line's words stand level with the middle of the picture.
            let down = UiRect::top(Val::Px(4.0 * PX));
            row.spawn((Node { margin: down, ..default() }, text(font, format!("{}", entry.level), BODY, if reached { ink::GOOD } else { ink::BAD })));
            row.spawn((Node { min_width: Val::ZERO, margin: down, ..default() }, text(font, entry.words.clone(), BODY, if reached { ink::TEXT } else { ink::MUTED })));
        });
    };
    commands.entity(entity).with_children(|page| {
        let open = view.entry.filter(|&i| i < entries.len());
        let top = Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: Val::Px(space::GAP), flex_shrink: 0.0, ..default() };
        page.spawn(top).with_children(|top| {
            let title = Node { align_items: AlignItems::Center, column_gap: Val::Px(space::GAP), flex_grow: 1.0, flex_basis: Val::ZERO, min_width: Val::ZERO, ..default() };
            top.spawn(title).with_children(|title| {
                // A line's page is headed by the line itself, the guide by its skill.
                let (icon, side, words, size) = match open {
                    Some(i) => (icon_of(entries[i].icon), 16.0, entries[i].words.clone(), BODY),
                    None => (fallback.clone(), 32.0, locale.skill(def), LARGE),
                };
                title.spawn((Node { width: Val::Px(side * PX), height: Val::Px(side * PX), flex_shrink: 0.0, ..default() }, ImageNode::new(icon)));
                title.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), flex_grow: 1.0, flex_basis: Val::ZERO, min_width: Val::ZERO, ..default() }).with_children(|lines| {
                    lines.spawn(text(font, words, size, ink::HEAD));
                    if open.is_none() {
                        lines.spawn(text(font, locale.skill_description(def), BODY, ink::SOFT));
                    }
                });
            });
            top.spawn(Node { width: Val::Px(40.0 * PX), flex_shrink: 0.0, ..default() }).with_children(|cell| {
                spawn_button(cell, font, "character.back", ButtonStyle::Secondary, BackToSkills);
            });
        });
        if let Some(i) = open {
            let (parts, near) = super::guide::page(&locale, &launch, id, &entries, i);
            for part in parts {
                match part {
                    super::guide::Part::Heading(words) => {
                        page.spawn((Node { flex_shrink: 0.0, margin: UiRect::top(Val::Px(space::INNER)), ..default() }, text(font, words, BODY, ink::HEAD)));
                    }
                    super::guide::Part::Line(words) => {
                        page.spawn((Node { flex_shrink: 0.0, ..default() }, text(font, words, BODY, ink::TEXT)));
                    }
                    super::guide::Part::Items(items) => {
                        let row = Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(space::GAP), row_gap: Val::Px(space::HAIR), flex_shrink: 0.0, ..default() };
                        page.spawn(row).with_children(|row| {
                            for item in items {
                                row.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(space::INNER), ..default() }).with_children(|chip| {
                                    chip.spawn((Node { width: Val::Px(16.0 * PX), height: Val::Px(16.0 * PX), flex_shrink: 0.0, ..default() }, ImageNode::new(icon_of(Some(item)))));
                                    chip.spawn(text(font, locale.block(launch.content.blocks.def(item)), BODY, ink::TEXT));
                                });
                            }
                        });
                    }
                }
            }
            if !near.is_empty() {
                page.spawn((Node { flex_shrink: 0.0, margin: UiRect::top(Val::Px(space::INNER)), ..default() }, Localized("guide.related"), text(font, "", BODY, ink::HEAD)));
                for i in near {
                    spawn_line(page, i);
                }
            }
            return;
        }
        // How far the skill has come: its level, and the way to the next.
        let way = Node { align_items: AlignItems::Center, column_gap: Val::Px(space::GAP), margin: UiRect::bottom(Val::Px(space::HAIR)), flex_shrink: 0.0, ..default() };
        page.spawn(way).with_children(|way| {
            way.spawn((text(font, locale.format("character.level", &[("level", &level)]), BODY, ink::HEAD), crate::lang::TightLine));
            let track = Node { height: Val::Px(8.0 * PX), flex_grow: 1.0, padding: UiRect::all(Val::Px(2.0 * PX)), ..default() };
            way.spawn((track, Piece::Meter.image())).with_child((Node { width: Val::Percent(share * 100.0), height: Val::Percent(100.0), ..default() }, Piece::BarGold.image()));
            way.spawn((text(font, progress, BODY, ink::SOFT), crate::lang::TightLine));
        });
        if entries.is_empty() {
            page.spawn((Node { flex_shrink: 0.0, ..default() }, Localized("character.untrained"), text(font, "", BODY, ink::MUTED)));
        }
        let categories = super::guide::categories(&entries);
        let shown: Vec<usize> = (0..entries.len()).filter(|&i| view.category.as_ref().is_none_or(|c| &entries[i].category == c)).collect();
        // With kinds to sort by, they stand down the left, the lines beside them.
        page.spawn(Node { column_gap: Val::Px(space::GAP), align_items: AlignItems::Start, flex_shrink: 0.0, ..default() }).with_children(|split| {
            if !categories.is_empty() {
                let side = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), width: Val::Px(CATEGORIES), flex_shrink: 0.0, ..default() };
                split.spawn(side).with_children(|side| {
                    let all = [(None, locale.get("guide.category.all").to_owned())];
                    for (category, words) in all.into_iter().chain(categories.iter().map(|c| (Some(c.clone()), super::guide::category_name(&locale, c)))) {
                        let node = Node {
                            min_height: Val::Px(BUTTON_SMALL),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(space::INNER), Val::Px(space::HAIR)),
                            ..default()
                        };
                        let style = ButtonStyle::Secondary;
                        let mut button = side.spawn((Button, style, node, style.pieces()[0].image(), CategoryButton(category.clone())));
                        if view.category == category {
                            button.insert(crate::ui::widgets::Selected);
                        }
                        button.with_child((shadowed(font, words, BODY, TEXT), crate::lang::TightLine));
                    }
                });
            }
            split.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, min_width: Val::ZERO, ..default() }).with_children(|list| {
                for i in shown {
                    spawn_line(list, i);
                }
            });
        });
    });
}

/// The width of a guide's column of kinds, and the least height of their buttons.
const CATEGORIES: f32 = 56.0 * PX;
const BUTTON_SMALL: f32 = 16.0 * PX;

/// How you are, under your figure: your health and how warm you feel.
#[derive(Component)]
pub struct Condition;
/// Every effect on you with what it does, under the skills.
#[derive(Component)]
struct EffectList;
#[derive(Component)]
struct FeltLine;

/// Room for a meter's label: six letters of the monospace fonts.
const LABEL: f32 = 38.0 * PX;

/// A condition panel, filling its parent's width.
pub fn spawn_condition(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    let column = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::INNER), width: Val::Percent(100.0), ..default() };
    parent.spawn((Condition, column)).with_children(|panel| {
        let row = || Node { column_gap: Val::Px(space::INNER), align_items: AlignItems::Center, ..default() };
        panel.spawn(row()).with_children(|row| {
            row.spawn((Node { width: Val::Px(LABEL), flex_shrink: 0.0, ..default() }, Localized("character.health"), text(font, "", BODY, MUTED), TextLayout::no_wrap()));
            spawn_meter(row, font, Piece::BarHealth, Val::Percent(100.0), HealthMeter);
        });
        panel.spawn((FeltLine, text(font, "", BODY, SOFT)));
    });
}

/// Writes the combat level under the condition, once the server has told our skills.
fn draw_combat(player: Res<LocalPlayer>, launch: Res<Launch>, locale: Res<Locale>, mut line: Query<&mut Text, With<CombatLine>>) {
    if !player.is_changed() && !locale.is_changed() {
        return;
    }
    let words = if player.skills_known {
        locale.format("character.combat_level", &[("level", &launch.content.skills.combat_level(&player.skills))])
    } else {
        String::new()
    };
    for mut text in &mut line {
        if text.0 != words {
            text.0.clone_from(&words);
        }
    }
}

/// Keeps every condition panel current.
#[allow(clippy::too_many_arguments)]
fn draw_condition(
    mut commands: Commands,
    player: Res<LocalPlayer>,
    font: Res<UiFont>,
    health: Query<&Meter, With<HealthMeter>>,
    mut felt: Query<&mut Text, With<FeltLine>>,
    lists: Query<(Entity, Ref<EffectList>)>,
    mut nodes: Query<&mut Node>,
    children: Query<&Children>,
    mut texts: Query<&mut Text, Without<FeltLine>>,
    mut shown: Local<Option<Vec<voxmar_engine::effect::ActiveEffect>>>,
    (locale, launch, images): (Res<Locale>, Res<Launch>, Res<super::HudImages>),
) {
    let most = player.max_health.max(1);
    for meter in &health {
        set_meter(meter, player.health as f32 / most as f32, &format!("{}/{most}", player.health), &mut nodes, &children, &mut texts);
    }
    let line = locale.format("character.feels_like", &[("temperature", &format!("{:.0}", player.vitals.felt))]);
    for mut text in &mut felt {
        if text.0 != line {
            text.0.clone_from(&line);
        }
    }
    let effects = &player.vitals.effects;
    let fresh = lists.iter().any(|(_, list)| list.is_added());
    if !fresh && !locale.is_changed() && shown.as_ref() == Some(effects) {
        return;
    }
    *shown = Some(effects.clone());
    for (entity, _) in &lists {
        commands.entity(entity).despawn_children().with_children(|list| {
            if effects.is_empty() {
                list.spawn((Localized("character.no_effects"), text(&font.0, "", BODY, MUTED)));
            }
            for active in effects {
                let def = launch.content.effects.get(active.effect);
                let buff = def.kind == voxmar_engine::effect::Kind::Buff;
                // Its icon and name, what it does under them; hover it for the details.
                let row = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(space::HAIR), ..default() };
                list.spawn((row, Button, super::effects::EffectHover(active.effect), bevy::ui::RelativeCursorPosition::default())).with_children(|row| {
                    let color = if buff { ACCENT } else { crate::ui::widgets::ERROR };
                    row.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(space::INNER), ..default() }).with_children(|line| {
                        line.spawn(super::effect_icon(&images, active.effect));
                        line.spawn(shadowed(&font.0, locale.effect(def), BODY, color));
                        if active.seconds_left.is_some() {
                            line.spawn((text(&font.0, "", BODY, SOFT), super::EffectTimer(active.effect)));
                        }
                    });
                    row.spawn(text(&font.0, locale.effect_description(def), BODY, MUTED));
                });
            }
        });
    }
}
