//! The shipped hands, held to what the fight and the eye ask of them.

use super::book::Clip;
use super::motion::{Doing, Motion, Swung};
use super::preview::on_screen;
use super::*;
use crate::render::models::ModelBank;

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn shipped() -> Handling {
    let source = std::fs::read_to_string(assets().join("packs/default").join(FILE)).expect("the default pack has a held.ron");
    Book::parse(&source).unwrap().finish().unwrap_or_else(|problems| panic!("{problems:#?}"))
}

/// Everything the hands are shown with, but the game.
pub struct Stage {
    pub handling: Handling,
    pub bank: ModelBank,
    pub catalog: Catalog,
    pub content: voxmar_engine::content::Content,
    palette: PaletteId,
}

pub fn stage() -> Stage {
    let handling = shipped();
    let content = voxmar_server::load_content(&assets()).unwrap();
    let mut bank = ModelBank::default();
    let catalog = Catalog::load(&handling, &content.blocks, &mut bank, |name| std::fs::read(assets().join(MODELS).join(format!("{name}.glb"))).ok());
    let people = People::load(&content.files).unwrap();
    let palette = bank.palette(handling.palette("hand", &own_colours(&people, "Player")));
    Stage { handling, bank, catalog, content, palette }
}

impl Stage {
    /// The best thing held as `kind` is: the last with a model of its own.
    fn item(&self, kind: &Kind) -> Option<BlockId> {
        let blocks = &self.content.blocks;
        let held = |id: &BlockId| {
            let def = blocks.def(*id);
            blocks.holdable(*id) && self.handling.kind_of(|t| def.has_tag(t), false, true).tag == kind.tag
        };
        blocks.ids().filter(held).filter(|&id| self.catalog.of(id).is_some()).last()
    }

    fn class(&self, kind: &Kind) -> voxmar_engine::combat::Timing {
        let combat = &self.content.combat;
        combat.timing(&combat.wielded(self.item(kind), |_| 99))
    }

    pub fn windup(&self, kind: &Kind) -> f32 {
        self.class(kind).windup
    }

    pub fn cooldown(&self, kind: &Kind) -> f32 {
        self.class(kind).cooldown
    }

    pub fn shown(&self, kind: &Kind, motion: &Motion, both: Both) -> Shown {
        self.bearing(kind, motion, both, None)
    }

    /// As [`Self::shown`], with an iron shield on the arm.
    pub fn shielded(&self, kind: &Kind, motion: &Motion, both: Both) -> Shown {
        self.bearing(kind, motion, both, self.content.blocks.id("base:iron_shield").and_then(|item| self.catalog.of(item)))
    }

    fn bearing(&self, kind: &Kind, motion: &Motion, both: Both, shield: Option<(ModelId, PaletteId)>) -> Shown {
        let (hand, arm) = self.catalog.hand.expect("the hand's models are read");
        let combat = &self.content.combat;
        let shot = combat.ammo(&combat.wielded(self.item(kind), |_| 99)).iter().find_map(|&item| self.catalog.of(item));
        let bearing = Bearing { shot, shield, thing: self.item(kind).and_then(|item| self.catalog.of(item)), held: kind.tag != "bare", light: [15, 0], ..Bearing::default() };
        pose(motion, both, kind, &self.handling, &self.bank, Limbs { hand, arm, palette: self.palette }, bearing)
    }

    /// Every corner drawn in front of the near plane, on screen.
    fn corners(&self, shown: &Shown, aspect: f32) -> Vec<Vec2> {
        shown.models.iter().flat_map(|m| self.bank.triangles(m)).flatten().filter(|(at, _)| at.z < -0.1).map(|(at, _)| on_screen(at, aspect)).collect()
    }
}

const FRAME: f32 = 1.0 / 60.0;

/// The hands `seconds` into resting.
fn rested(stage: &Stage, kind: &Kind, seconds: f32) -> (Motion, Both) {
    let (mut motion, mut both) = (Motion::default(), Both::default());
    let moves = stage.handling.moves_of(kind);
    for _ in 0..(seconds / FRAME) as usize {
        both = motion.step(Doing::default(), FRAME, &stage.handling.body, &moves, rest_of(kind));
    }
    (motion, both)
}

#[test]
fn the_default_pack_holds_every_weapon_and_tool_as_its_own_kind_with_a_model() {
    let stage = stage();
    let blocks = &stage.content.blocks;
    assert!(stage.handling.unused(blocks).is_empty(), "{:?}", stage.handling.unused(blocks));
    let mut held = 0;
    for id in blocks.ids().filter(|&id| blocks.holdable(id)) {
        let def = blocks.def(id);
        if ["weapon", "tool"].iter().any(|family| def.has_tag(family)) {
            let kind = stage.handling.kind_of(|t| def.has_tag(t), false, stage.catalog.of(id).is_some());
            assert!(kind.tag != "sprite", "{} is held as a trinket", def.name);
            assert!(stage.catalog.of(id).is_some(), "{} has no model of its own", def.name);
            held += 1;
        }
    }
    assert!(held >= 30, "{held}");
    // And everything that shoots has something to loose.
    for class in stage.content.combat.classes().iter().filter(|class| class.ammo.is_some()) {
        assert!(stage.catalog.missile(&class.name).is_some(), "nothing flies from a {}", class.name);
    }
}

#[test]
fn at_rest_everything_held_is_low_and_right_and_clear_of_the_crosshair() {
    let stage = stage();
    for aspect in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0] {
        for kind in stage.handling.all_kinds() {
            let (motion, both) = rested(&stage, kind, 1.0);
            let shown = stage.shown(kind, &motion, both);
            let near = stage.corners(&shown, aspect).into_iter().map(|c| c * Vec2::new(aspect, 1.0)).map(|c| c.length()).fold(f32::MAX, f32::min);
            assert!(near > 0.12, "{} comes within {near:.3} of the crosshair at rest at {aspect:.2}", kind.tag);
            let seen = stage.corners(&shown, aspect).into_iter().filter(|c| c.x.abs() < 1.0 && c.y > -1.0 && c.y < -0.2).count();
            assert!(seen > 60, "{} hardly shows at rest at {aspect:.2}: {seen} corners", kind.tag);
        }
    }
}

/// The blow of every kind of weapon meets the middle of the view as it is judged, whatever
/// the frame rate and whichever of its blows it is.
#[test]
fn a_blow_crosses_the_crosshair_as_it_is_judged() {
    let stage = stage();
    for kind in stage.handling.all_kinds() {
        let moves = stage.handling.moves_of(kind);
        let connect = stage.windup(kind);
        let clips: Vec<(bool, &Clip)> = moves.attack.iter().map(|c| (false, c)).chain([(true, &moves.flourish)]).collect();
        for (n, (flourish, clip)) in clips.into_iter().enumerate() {
            if clip.trail.is_none() {
                continue;
            }
            for frame in [1.0 / 30.0, 1.0 / 240.0] {
                let (mut motion, _) = rested(&stage, kind, 1.0);
                // The blows before this one, on their beat.
                for before in 0..if flourish { 0 } else { n } {
                    let mut swung = Some(Swung { connect, flourish: false });
                    for _ in 0..(stage.cooldown(kind) / FRAME) as usize {
                        motion.step(Doing { swung: swung.take(), ..Doing::default() }, FRAME, &stage.handling.body, &moves, rest_of(kind));
                    }
                    assert!(motion.swing().is_some(), "{}: the hand was back at rest before blow {} could follow", kind.tag, before + 2);
                }
                let mut swung = Some(Swung { connect, flourish });
                let mut t = 0.0;
                let mut nearest = f32::MAX;
                while t < connect + 0.05 {
                    let both = motion.step(Doing { swung: swung.take(), ..Doing::default() }, frame, &stage.handling.body, &moves, rest_of(kind));
                    t += frame;
                    if (t - connect).abs() <= frame {
                        let shown = stage.shown(kind, &motion, both);
                        let (near, far, _) = *shown.swept.first().unwrap_or(&(Vec3::ZERO, Vec3::ZERO, 0.0));
                        // The edge as a line on screen, to the crosshair.
                        let (a, b) = (on_screen(near, 1.0), on_screen(far, 1.0));
                        let along = (-a).dot(b - a) / (b - a).length_squared().max(1e-6);
                        nearest = nearest.min((a + (b - a) * along.clamp(0.0, 1.0)).length());
                    }
                }
                let room = 0.45;
                assert!(nearest < room, "{}'s blow {} passes {nearest:.2} from the crosshair as it is judged", kind.tag, n + 1);
            }
        }
    }
}

#[test]
fn a_swing_is_nearest_its_blow_as_it_is_judged_and_comes_back_to_rest() {
    let stage = stage();
    for kind in stage.handling.all_kinds() {
        let moves = stage.handling.moves_of(kind);
        let connect = stage.windup(kind);
        for frame in [1.0 / 20.0, 1.0 / 60.0, 1.0 / 480.0] {
            let (mut motion, rest) = rested(&stage, kind, 1.0);
            let mut swung = Some(Swung { connect, flourish: false });
            let (mut best, mut ended) = ((0.0, 0.0), None);
            for i in 1..(4.0 / frame) as usize {
                let both = motion.step(Doing { swung: swung.take(), ..Doing::default() }, frame, &stage.handling.body, &moves, rest_of(kind));
                match motion.swing() {
                    Some((t, judged, near)) => {
                        assert_eq!(judged, connect);
                        if near > best.1 {
                            best = (t, near);
                        }
                    }
                    None => {
                        ended = Some((i, both));
                        break;
                    }
                }
            }
            assert!((best.0 - connect).abs() <= frame, "{}: nearest {:.3} s in, judged at {connect:.3}", kind.tag, best.0);
            let (_, both) = ended.expect("the swing ends");
            assert!(both.main.at.distance(rest.main.at) < 1e-3 && both.main.turn.angle_between(rest.main.turn) < 0.01, "{} does not come back to rest", kind.tag);
        }
    }
}

#[test]
fn a_landed_blow_holds_the_swing_and_a_blade_drags_through_what_it_meets() {
    let stage = stage();
    let kind = stage.handling.all_kinds().find(|k| k.tag == "sword").unwrap();
    let moves = stage.handling.moves_of(kind);
    let run = |doing: Doing| {
        let (mut motion, _) = rested(&stage, kind, 1.0);
        motion.step(Doing { swung: Some(Swung { connect: 0.1, flourish: false }), ..Doing::default() }, 0.1, &stage.handling.body, &moves, rest_of(kind));
        for _ in 0..3 {
            motion.step(doing, 0.01, &stage.handling.body, &moves, rest_of(kind));
        }
        motion.swing().unwrap().0
    };
    let free = run(Doing::default());
    assert!((free - 0.13).abs() < 1e-4);
    assert!((run(Doing { frozen: true, ..Doing::default() }) - 0.1).abs() < 1e-4);
    // Told before it is shown, it is shown at once.
    let (mut motion, _) = rested(&stage, kind, 1.0);
    motion.step(Doing { swung: Some(Swung { connect: 0.1, flourish: false }), ..Doing::default() }, 0.02, &stage.handling.body, &moves, rest_of(kind));
    motion.step(Doing { answered: true, frozen: true, ..Doing::default() }, 0.01, &stage.handling.body, &moves, rest_of(kind));
    assert_eq!(motion.swing().unwrap(), (0.1, 0.1, 1.0));
    let dragged = run(Doing { meets: true, ..Doing::default() });
    assert!(dragged > 0.1 && dragged < 0.115, "{dragged}");
}

#[test]
fn blows_follow_one_another_and_start_over_after_a_rest() {
    let stage = stage();
    let kind = stage.handling.all_kinds().find(|k| k.tag == "sword").unwrap();
    let (body, moves) = (&stage.handling.body, stage.handling.moves_of(kind));
    let blow = |motion: &mut Motion, flourish: bool| {
        let mut swung = Some(Swung { connect: 0.1, flourish });
        let mut at = Vec3::ZERO;
        for _ in 0..15 {
            at = motion.step(Doing { swung: swung.take(), ..Doing::default() }, 0.01, body, &moves, rest_of(kind)).main.at;
        }
        at.x
    };
    let (mut motion, _) = rested(&stage, kind, 1.0);
    let first = blow(&mut motion, false);
    let second = blow(&mut motion, false);
    assert!(first < 0.0 && second > 0.1, "a slash to the left ({first}) and one back to the right ({second})");
    assert!(blow(&mut motion, false) < 0.0);
    for _ in 0..200 {
        motion.step(Doing::default(), 0.01, body, &moves, rest_of(kind));
    }
    assert!((blow(&mut motion, false) - first).abs() < 0.03, "rested, it starts over");
}

/// A stroke at a block meets each tap of the mining, one stroke a tap.
#[test]
fn a_stroke_at_a_block_meets_its_tap() {
    let stage = stage();
    let kind = stage.handling.all_kinds().find(|k| k.tag == "pickaxe").unwrap_or(&stage.handling.sprite);
    let moves = stage.handling.moves_of(kind);
    let (mut motion, _) = rested(&stage, kind, 1.0);
    let struck = moves.dig.keys.iter().find(|k| k.t == 0.0).expect("a dig has a key as it lands").frame();
    let every = 1.0 / 3.0;
    let dt = 1.0 / 240.0;
    let mut met = 0;
    for i in 0..(3.0f32 / dt) as usize {
        let since = (i as f32 * dt) % every;
        let both = motion.step(Doing { digging: true, tap: Some(every - since), ..Doing::default() }, dt, &stage.handling.body, &moves, rest_of(kind));
        if every - since <= dt * 1.5 {
            met += (both.main.at.distance(struck.at) < 0.03) as usize;
        }
    }
    assert!(met >= 8, "{met} of 9 taps were met by a stroke");
}

#[test]
fn a_thing_put_away_goes_down_before_another_comes_up() {
    let body = shipped().body;
    let mut motion = Motion::default();
    let (sword, stone) = (Some(BlockId(7)), Some(BlockId(9)));
    assert_eq!(motion.take(sword, &body, true, 0.01), sword);
    assert_eq!(motion.take(stone, &body, false, body.lower_seconds * 0.5), sword);
    assert_eq!(motion.take(stone, &body, false, body.lower_seconds), stone);
    // A swing with the new thing brings it up at once.
    assert_eq!(motion.take(sword, &body, true, 0.001), sword);
}

#[test]
fn a_turning_view_leaves_the_hand_behind_and_it_settles() {
    let stage = stage();
    let kind = stage.handling.all_kinds().find(|k| k.tag == "sword").unwrap();
    let (body, moves) = (&stage.handling.body, stage.handling.moves_of(kind));
    let (mut motion, rest) = rested(&stage, kind, 1.0);
    let still = motion.laid(rest.main, &moves, body, Vec3::ZERO, false).at.x;
    // Turning left (yaw grows) leaves it to the right.
    let mut yaw = 0.0;
    for _ in 0..12 {
        yaw += 0.06;
        motion.step(Doing { look: Vec2::new(yaw, 0.0), ..Doing::default() }, FRAME, body, &moves, rest_of(kind));
    }
    let behind = motion.laid(rest.main, &moves, body, Vec3::ZERO, false).at.x;
    assert!(behind > still + 0.02, "{behind} against {still}");
    for _ in 0..90 {
        motion.step(Doing { look: Vec2::new(yaw, 0.0), ..Doing::default() }, FRAME, body, &moves, rest_of(kind));
    }
    assert!((motion.laid(rest.main, &moves, body, Vec3::ZERO, false).at.x - still).abs() < 0.01);
}

#[test]
fn a_dodge_leans_to_its_side_and_a_blow_taken_knocks_the_hand() {
    let stage = stage();
    let kind = stage.handling.all_kinds().find(|k| k.tag == "sword").unwrap();
    let (body, moves) = (&stage.handling.body, stage.handling.moves_of(kind));
    let after = |doing: Doing| {
        let (mut motion, rest) = rested(&stage, kind, 1.0);
        motion.step(doing, 0.08, body, &moves, rest_of(kind));
        motion.laid(rest.main, &moves, body, Vec3::ZERO, false).at
    };
    let still = after(Doing::default());
    assert!(after(Doing { dodged: Some(1.0), ..Doing::default() }).x < still.x - 0.03);
    assert!(after(Doing { dodged: Some(-1.0), ..Doing::default() }).x > still.x + 0.03);
    assert!(after(Doing { flinched: true, ..Doing::default() }).y < still.y - 0.02);
}

#[test]
fn a_later_pack_replaces_what_it_gives_and_no_more() {
    let source = std::fs::read_to_string(assets().join("packs/default").join(FILE)).unwrap();
    let mut book = Book::parse(&source).unwrap();
    let later = Book::parse(r#"(kinds: [(tag: "sword", rest: (at: (0.1, -0.3, 0.5), tip: (0, 1, 0), edge: (0, 0, 1)))], ramps: {"iron": (colours: [(0, 0, 0), (9, 9, 9)])})"#).unwrap();
    let mut told = Vec::new();
    let before = book.kinds.len();
    book.overlay(later, &mut |what| told.push(what));
    assert_eq!((told, book.kinds.len()), (vec!["how a sword is held".to_owned()], before));
    let handling = book.finish().unwrap();
    assert_eq!(handling.kinds.iter().find(|k| k.tag == "sword").unwrap().rest.at, [0.1, -0.3, 0.5]);
    assert_eq!(handling.palette("iron", &BTreeMap::new())[7], [9, 9, 9, 0]);
}

#[test]
fn a_book_that_cannot_be_used_is_refused_in_words() {
    let source = std::fs::read_to_string(assets().join("packs/default").join(FILE)).unwrap();
    let broken = |change: &dyn Fn(&mut Book)| {
        let mut book = Book::parse(&source).unwrap();
        change(&mut book);
        book.finish().unwrap_err().join("; ")
    };
    assert!(broken(&|b| b.body = None).contains("no body"));
    assert!(broken(&|b| b.kinds[0].rest.edge = b.kinds[0].rest.tip).contains("one way"));
    assert!(broken(&|b| b.moves.dig.as_mut().unwrap().keys[1].t = -0.9).contains("forward in time"));
    assert!(broken(&|b| b.drawn[0].palette = "gold".into()).contains("gold"));
    assert!(broken(&|b| b.body.as_mut().unwrap().raise_seconds = 0.0).contains("raise_seconds"));
}

/// An arm follows its hand anywhere: from the wrist, whole, and never bent back on itself.
#[test]
fn an_arm_runs_from_its_wrist_toward_its_elbow() {
    let stage = stage();
    let body = &stage.handling.body;
    let wrist = Vec3::new(0.029, -0.001, 0.08);
    for kind in stage.handling.all_kinds() {
        let moves = stage.handling.moves_of(kind);
        for key in moves.attack.iter().chain([&moves.flourish, &moves.dig]).flat_map(|c| &c.keys) {
            for left in [false, true] {
                let hand = key.frame();
                let (arm, longer) = rig::forearm(hand, wrist, left, body);
                assert!((1.0..=2.2).contains(&longer) && arm.turn.is_normalized());
                // Never forward of the knuckles, nor far to either side of the grip.
                let way = hand.turn.inverse() * (arm.turn * Vec3::Z);
                assert!(way.x.abs() <= rig::BEND.to_radians().sin() + 1e-3 && way.z > -0.5, "{}: the wrist is broken: {way}", kind.tag);
            }
        }
    }
}

#[test]
fn light_follows_and_swings_and_whiffs_are_seen_once() {
    let mut motion = Motion::default();
    assert_eq!(motion.light([15, 0], 0.016, 8.0), [15, 0]);
    let dim = motion.light([0, 0], 0.1, 8.0)[0];
    assert!(dim > 0 && dim < 15);
    assert!(motion.swing_began(Some(1.0)) && !motion.swing_began(Some(1.0)) && !motion.swing_began(None) && motion.swing_began(Some(1.6)));
    assert!(motion.whiff_began(1) && !motion.whiff_began(1));
    assert_eq!((motion.dodge_began(Some(Vec3::NEG_X), Vec3::X), motion.dodge_began(Some(Vec3::NEG_X), Vec3::X)), (Some(-1.0), None));
}

/// Every blow that says how it is heard goes that way, by where its edge is just after it
/// lands; and a weapon that swings both ways says so.
#[test]
fn a_blow_is_heard_going_the_way_it_goes() {
    let handling = shipped();
    for kind in handling.all_kinds() {
        let moves = handling.moves_of(kind);
        for (n, clip) in moves.attack.iter().chain([&moves.flourish]).enumerate() {
            let Some(heard) = clip.heard.as_deref() else { continue };
            let far = |t: f32| clip.keys.iter().find(|k| k.t >= t).map(|k| k.frame().point(Vec3::Y * 0.5)).unwrap();
            let goes = far(0.01) - far(0.0);
            let right = match heard {
                "left" => goes.x < -0.05,
                "right" => goes.x > 0.05,
                "overhead" => goes.y < -0.05,
                other => panic!("{}'s blow {} is heard as `{other}`", kind.tag, n + 1),
            };
            assert!(right, "{}'s blow {} is heard going {heard}, and goes {goes}", kind.tag, n + 1);
        }
    }
    let sword = handling.all_kinds().find(|k| k.tag == "sword").unwrap();
    assert_eq!(handling.moves_of(sword).attack.iter().map(|c| c.heard.as_deref()).collect::<Vec<_>>(), [Some("left"), Some("right")]);
}
