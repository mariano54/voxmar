//! Which screens are up: the one place that opens and closes them. Each screen's root
//! carries a [`Presence`] naming when it is wanted; from that come its visibility, its
//! short rise as it opens and fall as it closes, and its scrim's fade.
//!
//! A closed screen costs nothing: its whole tree is [`Disabled`], so Bevy's layout,
//! stacking, clipping, focus and drawing pass over it, and so do our own systems, whose
//! queries leave disabled entities out. (Hidden alone, the screens' few thousand nodes were
//! laid out and walked every frame of play.) It is enabled again the moment it is wanted, in
//! [`PresenceSystems`], which every system that draws a screen runs after, so a screen opens
//! complete on the frame its key is pressed. When the language, the settings or the window
//! change, closed screens are enabled for a moment to take the change in.

use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::query::Allow;
use bevy::prelude::*;
use bevy::ui::UiTransform;
use bevy::window::WindowResized;

use super::motion::{ease_out, moved};
use crate::hud::prayers::PrayerBook;
use crate::hud::screens::ScreenSystems;
use crate::lang::Locale;
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::settings::{Rebinding, Settings};

/// Frames a closed screen stays enabled after a change it has to take in.
const SETTLE_FRAMES: u8 = 3;
/// Seconds a screen takes to come up, and to go.
const OPEN_SECONDS: f32 = 0.16;
const CLOSE_SECONDS: f32 = 0.09;
/// How far a card rises into place (screen pixels) and what it grows from.
const RISE: f32 = 16.0;
const GROWS_FROM: f32 = 0.96;

/// What opens a screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wanted {
    Menu,
    Inventory,
    Quests,
    Journal,
    Character,
    Prayers,
    Recipes,
    Death,
    /// The bar of the screens' keys, with any screen but the recipe viewer.
    HotkeyBar,
}

impl Wanted {
    fn now(self, screen: Screen, ui: &UiState, player: &LocalPlayer, book: bool) -> bool {
        // The settings menu serves the title screen too.
        if self == Wanted::Menu {
            return (screen == Screen::InGame && ui.menu_open) || screen == Screen::Settings;
        }
        // The recipe viewer takes the place of the screen it was opened from.
        let clear = !ui.recipes_open;
        screen == Screen::InGame
            && match self {
                Wanted::Menu => unreachable!("answered above"),
                Wanted::Inventory => ui.inventory_open && clear,
                Wanted::Quests => ui.quests_open && clear,
                Wanted::Journal => ui.journal_open && clear,
                Wanted::Character => ui.character_open && clear && !book,
                Wanted::Prayers => ui.character_open && clear && book,
                Wanted::Recipes => ui.recipes_open,
                Wanted::Death => player.dead && !ui.menu_open,
                Wanted::HotkeyBar => ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.menu_open,
            }
    }

    /// Where it comes from: a card rises from below; a panel along an edge slides out of it.
    fn enters(self) -> Enters {
        match self {
            Wanted::HotkeyBar => Enters::From(Vec2::new(0.0, -34.0)),
            _ => Enters::Rising,
        }
    }
}

enum Enters {
    /// The root is a scrim: it fades, and what lies on it rises into place.
    Rising,
    /// The root itself slides in from this far off its place (screen pixels).
    From(Vec2),
}

/// A screen's root: when it is up, and how far it has come.
#[derive(Component)]
pub struct Presence {
    wanted: Wanted,
    /// How far open it is, 0 to 1, eased when drawn.
    shown: f32,
    /// Its backdrop's colour once open.
    scrim: Option<Color>,
    /// Frames until it is disabled, once closed.
    settle: u8,
}

impl Presence {
    /// A root for `wanted`, closed until then: spawn it hidden.
    pub fn new(wanted: Wanted) -> (Self, Visibility) {
        (Self { wanted, shown: 0.0, scrim: None, settle: SETTLE_FRAMES }, Visibility::Hidden)
    }

    /// Whether it is up or on its way.
    pub fn is_up(&self) -> bool {
        self.shown > 0.0
    }
}

/// On a child of a rising screen's root that stays where it is while the rest comes up:
/// what the pointer holds.
#[derive(Component)]
pub struct StandsStill;

/// Enables a screen just opened, after the keys that open it and before anything draws it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct PresenceSystems;

pub struct PresencePlugin;

impl Plugin for PresencePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, open.in_set(PresenceSystems).after(ScreenSystems)).add_systems(
            PostUpdate,
            // Again after everything in the frame that may have opened or closed a screen.
            (open, settle)
                .chain()
                .before(bevy::ui::UiSystems::Prepare)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}

/// What says whether a screen is wanted.
#[derive(bevy::ecs::system::SystemParam)]
struct Wants<'w> {
    screen: Res<'w, State<Screen>>,
    ui: Res<'w, UiState>,
    player: Res<'w, LocalPlayer>,
    book: Res<'w, PrayerBook>,
}

impl Wants<'_> {
    fn has(&self, wanted: Wanted) -> bool {
        wanted.now(*self.screen.get(), &self.ui, &self.player, self.book.0)
    }
}

/// Every root, closed ones too.
type Roots<'w, 's, D> = Query<'w, 's, D, Allow<Disabled>>;

/// Every node of a tree, closed or not.
fn tree(root: Entity, children: &Query<&Children, Allow<Disabled>>) -> Vec<Entity> {
    let mut found = vec![root];
    let mut at = 0;
    while at < found.len() {
        if let Ok(children) = children.get(found[at]) {
            found.extend(children.iter());
        }
        at += 1;
    }
    found
}

/// Enables and shows every screen that is wanted and is not up, and enables every one for a
/// moment when something they all take in changes.
#[allow(clippy::type_complexity)]
fn open(
    mut commands: Commands,
    wants: Wants,
    (locale, settings, rebinding, scale): (Res<Locale>, Res<Settings>, Res<Rebinding>, Res<UiScale>),
    mut resized: MessageReader<WindowResized>,
    mut roots: Roots<(Entity, &mut Presence, &mut Visibility, Has<Disabled>)>,
    children: Query<&Children, Allow<Disabled>>,
    mut nodes: Query<(&mut Node, Option<&mut Text>), Allow<Disabled>>,
) {
    let changed = locale.is_changed() || settings.is_changed() || rebinding.is_changed() || scale.is_changed() || wants.screen.is_changed() || resized.read().next().is_some();
    for (root, mut presence, mut visibility, disabled) in &mut roots {
        let wanted = wants.has(presence.wanted);
        if changed {
            presence.settle = SETTLE_FRAMES;
        }
        if disabled && (wanted || changed) {
            for entity in tree(root, &children) {
                commands.entity(entity).remove::<Disabled>();
                // Laid out and measured again: what changed meanwhile passed it by.
                if let Ok((mut node, text)) = nodes.get_mut(entity) {
                    node.set_changed();
                    if let Some(mut text) = text {
                        text.set_changed();
                    }
                }
            }
        }
        if wanted {
            visibility.set_if_neq(Visibility::Inherited);
        }
    }
}

/// Moves each screen up or down by the frame's time, draws it as far as it has come, and
/// disables it once it is closed and settled.
#[allow(clippy::type_complexity)]
fn settle(
    mut commands: Commands,
    time: Res<Time<Real>>,
    wants: Wants,
    settings: Res<Settings>,
    mut roots: Query<(Entity, &mut Presence, &mut Visibility, &mut BackgroundColor)>,
    children: Query<&Children, Allow<Disabled>>,
    mut transforms: Query<&mut UiTransform, Without<StandsStill>>,
    mut interactions: Query<&mut Interaction>,
) {
    let rises = |presence: &Presence| matches!(presence.wanted.enters(), Enters::Rising);
    // One screen in place of another takes over its scrim where it stands, and the other
    // goes at once rather than falling away behind it.
    let taking_over = roots.iter().any(|(_, presence, ..)| rises(presence) && wants.has(presence.wanted));
    let leaving = roots.iter().filter(|(_, p, ..)| rises(p) && p.is_up() && !wants.has(p.wanted)).count() > 0;
    for (root, mut presence, mut visibility, mut background) in &mut roots {
        let wanted = wants.has(presence.wanted);
        let rising = rises(&presence);
        let at_once = settings.reduce_motion || (!wanted && rising && taking_over);
        let scrim = *presence.scrim.get_or_insert(background.0);
        let target = if wanted { 1.0 } else { 0.0 };
        if presence.shown != target {
            let step = if wanted { time.delta_secs() / OPEN_SECONDS } else { -time.delta_secs() / CLOSE_SECONDS };
            // The frame it opens on already shows something of it, whatever that frame took.
            let step = if wanted { step.clamp(0.2, 0.5) } else { step };
            presence.shown = if at_once { target } else { (presence.shown + step).clamp(0.0, 1.0) };
            let eased = ease_out(presence.shown);
            if rising {
                let fade = if wanted && leaving { 1.0 } else { eased };
                background.0 = scrim.with_alpha(scrim.alpha() * fade);
                for child in children.get(root).into_iter().flatten() {
                    if let Ok(mut transform) = transforms.get_mut(*child) {
                        *transform = moved(Vec2::new(0.0, RISE * (1.0 - eased)), GROWS_FROM + (1.0 - GROWS_FROM) * eased);
                    }
                }
            } else if let (Enters::From(from), Ok(mut transform)) = (presence.wanted.enters(), transforms.get_mut(root)) {
                *transform = moved(from * (1.0 - eased), 1.0);
            }
        }
        if wanted {
            presence.settle = 1;
        } else if !presence.is_up() {
            visibility.set_if_neq(Visibility::Hidden);
            if presence.settle > 0 {
                presence.settle -= 1;
                continue;
            }
            for entity in tree(root, &children) {
                // Nothing on it stays lit or pressed for when it opens again.
                if let Ok(mut interaction) = interactions.get_mut(entity) {
                    interaction.set_if_neq(Interaction::None);
                }
                commands.entity(entity).insert(Disabled);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Drawn(u32);

    fn app() -> (App, Entity) {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .insert_state(Screen::InGame)
            .init_resource::<UiState>()
            .init_resource::<LocalPlayer>()
            .init_resource::<PrayerBook>()
            .init_resource::<Rebinding>()
            .init_resource::<Drawn>()
            .insert_resource(UiScale(1.0))
            .insert_resource(Settings::default())
            .insert_resource(Locale::load(&assets, "en"))
            .init_resource::<Time<Real>>()
            .add_message::<WindowResized>()
            .add_plugins(PresencePlugin)
            // Stands for a screen's own system, which finds its parts only while it is up.
            .add_systems(Update, (|parts: Query<&Text>, mut drawn: ResMut<Drawn>| drawn.0 = parts.iter().count() as u32).after(PresenceSystems));
        let root = app.world_mut().spawn((Presence::new(Wanted::Journal), Node::default(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)))).id();
        let card = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
        app.world_mut().spawn((Text::new("deer"), Interaction::Pressed, ChildOf(card)));
        (app, root)
    }

    fn frame(app: &mut App) {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_millis(16));
        app.update();
    }

    fn set_open(app: &mut App, open: bool) {
        app.world_mut().resource_mut::<UiState>().journal_open = open;
    }

    #[test]
    fn a_screen_opens_complete_on_its_frame_and_costs_nothing_closed() {
        let (mut app, root) = app();
        (0..6).for_each(|_| frame(&mut app));
        assert!(app.world().get::<Disabled>(root).is_some(), "closed, it settles and is disabled");
        assert_eq!(app.world().resource::<Drawn>().0, 0, "no system sees a closed screen");

        set_open(&mut app, true);
        frame(&mut app);
        assert_eq!(app.world().resource::<Drawn>().0, 1, "its own systems see it the frame it opens");
        assert_eq!(*app.world().get::<Visibility>(root).unwrap(), Visibility::Inherited);
        assert!(app.world().get::<Presence>(root).unwrap().is_up());

        (0..30).for_each(|_| frame(&mut app));
        assert_eq!(app.world().get::<Presence>(root).unwrap().shown, 1.0);
        assert_eq!(app.world().get::<BackgroundColor>(root).unwrap().0.alpha(), 0.5, "the scrim is as it was made");

        set_open(&mut app, false);
        (0..30).for_each(|_| frame(&mut app));
        assert_eq!(*app.world().get::<Visibility>(root).unwrap(), Visibility::Hidden);
        assert!(app.world().get::<Disabled>(root).is_some());
        let lit = app.world_mut().query_filtered::<&Interaction, With<Disabled>>().iter(app.world()).filter(|i| **i != Interaction::None).count();
        assert_eq!(lit, 0, "nothing stays pressed");
    }

    #[test]
    fn closed_screens_take_in_a_change_of_settings() {
        let (mut app, root) = app();
        (0..6).for_each(|_| frame(&mut app));
        app.world_mut().resource_mut::<Settings>().set_changed();
        frame(&mut app);
        assert!(app.world().get::<Disabled>(root).is_none(), "enabled to take it in");
        assert_eq!(app.world().resource::<Drawn>().0, 1);
        assert_eq!(*app.world().get::<Visibility>(root).unwrap(), Visibility::Hidden, "but not shown");
        (0..6).for_each(|_| frame(&mut app));
        assert!(app.world().get::<Disabled>(root).is_some());
    }

    #[test]
    fn reduced_motion_opens_and_closes_at_once() {
        let (mut app, root) = app();
        app.world_mut().resource_mut::<Settings>().reduce_motion = true;
        frame(&mut app);
        set_open(&mut app, true);
        frame(&mut app);
        assert_eq!(app.world().get::<Presence>(root).unwrap().shown, 1.0);
        set_open(&mut app, false);
        frame(&mut app);
        assert_eq!(*app.world().get::<Visibility>(root).unwrap(), Visibility::Hidden);
    }
}
