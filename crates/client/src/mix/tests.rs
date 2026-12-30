//! The loudness bands, as the tests of each kind of sound check them, and the mix's own
//! workings.

use super::*;
use voxmar_engine::content::ContentFile;

/// The base package's mix.
pub(crate) fn base() -> MixDef {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content/base/sounds.ron");
    let source = std::fs::read_to_string(path).unwrap();
    Recordings::load(&[ContentFile { package: "base".into(), name: "sounds.ron".into(), source }]).unwrap().mix
}

/// How loud a shipped clip is, `[at its loudest 50 ms, over all of it]`, both channels
/// together, from its asset path.
pub(crate) fn measure(path: &str) -> [f32; 2] {
    let [left, right] = crate::ambience::tests::decode(path);
    let stereo: Vec<f32> = left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]).collect();
    [crate::sfx::loudness(&stereo, 2), crate::sfx::mean_loudness(&stereo)]
}

/// Whether every sound `heard` (a name, and its loudness as played) is inside `category`'s
/// band, naming each that is not, and the quietest and loudest of them all.
pub(crate) fn within(category: Category, heard: impl IntoIterator<Item = (String, f32)>) -> Result<(), String> {
    let mix = base();
    let (low, high) = mix.bands[&category];
    let heard: Vec<(String, f32)> = heard.into_iter().map(|(name, level)| (name, db(level))).collect();
    assert!(!heard.is_empty(), "nothing {category:?} measured");
    let outside: Vec<String> =
        heard.iter().filter(|(_, d)| !(low..=high).contains(d)).map(|(name, d)| format!("  {name}: {d:.1} dB")).collect();
    // VOXMAR_MIX_LIST=1 lists every sound measured, for tuning.
    if std::env::var_os("VOXMAR_MIX_LIST").is_some() {
        for (name, d) in &heard {
            println!("mix {category:?} {d:.1} {name}");
        }
    }
    let quietest = heard.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let loudest = heard.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    println!("{category:?}: {} sounds from {:.1} dB ({}) to {:.1} dB ({}), band {low} to {high}", heard.len(), quietest.1, quietest.0, loudest.1, loudest.0);
    if outside.is_empty() {
        Ok(())
    } else {
        Err(format!("{category:?} sounds outside their band ({low} to {high} dB):\n{}", outside.join("\n")))
    }
}

/// Fails with every band's complaint at once.
pub(crate) fn all(results: impl IntoIterator<Item = Result<(), String>>) {
    let errors: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// The base mix has a band and a cap for every kind, and a later package replaces those
/// it names.
#[test]
fn the_mix_is_whole_and_a_later_package_replaces_its_numbers() {
    let mix = base();
    mix.check().unwrap();
    let file = |package: &str, source: &str| ContentFile { package: package.into(), name: "sounds.ron".into(), source: source.into() };
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content/base/sounds.ron");
    let base_file = file("base", &std::fs::read_to_string(path).unwrap());
    let both = Recordings::load(&[base_file.clone(), file("mod", "(mix: (bands: {Ui: (-40, -30)}, voices: {Ui: 1}))")]).unwrap().mix;
    assert_eq!((both.bands[&Category::Ui], both.cap(Category::Ui)), ((-40.0, -30.0), 1));
    assert_eq!(both.bands[&Category::Music], mix.bands[&Category::Music]);
    assert_eq!(both.presses.len(), mix.presses.len());
    for wrong in [
        "(mix: (bands: {Ui: (-10, -20)}))",
        "(mix: (voices: {Ui: 0}))",
        "(mix: (presses: [(by: [Combat], under: [Music], to: 1.5, over: -20, fall: 0.1, rise: 1)]))",
        "(mix: (presses: [(by: [Combat], under: [Combat], to: 0.5, over: -20, fall: 0.1, rise: 1)]))",
        "(mix: (presses: [(by: [], under: [Music], to: 0.5, over: -20, fall: 0.1, rise: 1)]))",
        "(mix: (spaces: {Cavern: (wet: 3.0, seconds: 2.0, bright: 4000)}))",
    ] {
        let mix = Recordings::load(&[base_file.clone(), file("mod", wrong)]).unwrap().mix;
        assert!(mix.check().is_err(), "{wrong}");
    }
    let mut missing = mix.clone();
    missing.bands.remove(&Category::Combat);
    assert!(missing.check().is_err());
    let mut missing = mix.clone();
    missing.spaces.remove(&Place::Tunnel);
    assert!(missing.check().is_err());
}

/// Things the player can walk up to fade alike: whole up close, half as loud about a
/// third of the way out, ever more gently to nothing at their reach and beyond.
#[test]
fn sounds_in_the_world_fade_along_one_curve() {
    assert_eq!(falloff(0.0, 16.0), 1.0);
    assert!((falloff(16.0 * (1.0 - 0.5f32.sqrt()), 16.0) - 0.5).abs() < 1e-5);
    assert_eq!(falloff(16.0, 16.0), 0.0);
    assert_eq!(falloff(40.0, 16.0), 0.0);
    // The same distance, as a share of the reach, is as loud whatever the reach.
    assert!((falloff(7.0, 14.0) - falloff(28.0, 56.0)).abs() < 1e-6);
    let mut last = 1.0;
    for step in 1..=32 {
        let now = falloff(step as f32 * 0.5, 16.0);
        assert!(now < last, "louder farther off at {}", step as f32 * 0.5);
        last = now;
    }
}

/// The music dips under a jingle, a boss's voice and a blow, the ambience under a blow only,
/// each back more slowly than it dipped; a click presses nothing.
#[test]
fn the_music_makes_room() {
    let presses: Vec<Press> = base().presses.iter().map(PressDef::press).collect();
    let under = |by: Category, dips: Category| presses.iter().any(|p| p.by[by as usize] && p.under[dips as usize]);
    assert!(under(Category::Jingles, Category::Music) && under(Category::Combat, Category::Music) && under(Category::Combat, Category::Ambience));
    assert!(!under(Category::Jingles, Category::Ambience) && Category::ALL.iter().all(|&dips| !under(Category::Ui, dips)));
    assert!(presses.iter().any(|p| p.keyed && p.under[Category::Music as usize]), "nor under a boss");
    assert!(presses.iter().all(|p| p.rise > p.fall));
}

/// An app with the mix and a listener at the origin.
fn mixing() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(Mix(base())).add_systems(PostUpdate, (number, make_room).chain());
    app.world_mut().spawn((Camera3d::default(), GlobalTransform::default()));
    app
}

fn voice(category: Category) -> Voice {
    Voice::new(category, Handle::default(), 1.0)
}

/// Past a kind's cap, the voice heard least makes room (the farthest, or the softest), then
/// the oldest; other kinds are let be, and so is what is steady.
#[test]
fn past_its_cap_the_voice_heard_least_makes_room() {
    let mut app = mixing();
    let cap = base().cap(Category::Creatures);
    let far = app.world_mut().spawn(voice(Category::Creatures).at(Vec3::X * 30.0, 56.0)).id();
    let near: Vec<Entity> = (0..cap).map(|i| app.world_mut().spawn(voice(Category::Creatures).at(Vec3::X * (1.0 + i as f32 * 0.01), 56.0)).id()).collect();
    let ui = app.world_mut().spawn(voice(Category::Ui)).id();
    app.update();
    app.update();
    assert!(app.world().get_entity(far).is_err(), "the farthest creature still plays");
    assert!(near.iter().all(|&e| app.world().get_entity(e).is_ok()) && app.world().get_entity(ui).is_ok());

    // At one distance, the oldest goes first.
    let ui_cap = base().cap(Category::Ui);
    let mut clicks = mixing();
    let all: Vec<Entity> = (0..=ui_cap)
        .map(|_| {
            let e = clicks.world_mut().spawn(voice(Category::Ui)).id();
            clicks.update();
            e
        })
        .collect();
    clicks.update();
    assert!(clicks.world().get_entity(all[0]).is_err(), "the oldest click still plays");
    assert!(all[1..].iter().all(|&e| clicks.world().get_entity(e).is_ok()));
}

/// Music and the ambience's beds are never cut off, however many play.
#[test]
fn what_is_steady_stays() {
    let mut app = mixing();
    let beds: Vec<Entity> = (0..VOICES_MOST).map(|_| app.world_mut().spawn(voice(Category::Ambience).steady()).id()).collect();
    app.update();
    app.update();
    assert!(beds.iter().all(|&e| app.world().get_entity(e).is_ok()));
}

/// Walls between dull a sound and quieten it, more of them more; an open door, or a low wall
/// to hear over, does not; nor does the block that is itself the sound.
#[test]
fn walls_between_are_found() {
    let ear = Vec3::new(0.5, 1.6, 0.5);
    let wall = |high: i32, thick: i32| move |c: IVec3| (4..4 + thick).contains(&c.x) && (0..high).contains(&c.y);
    let far = Vec3::new(9.5, 1.0, 0.5);
    assert_eq!(Walls::between(ear, far, |_| false), 0);
    assert_eq!(Walls::between(ear, far, wall(12, 1)), 1);
    assert_eq!(Walls::between(ear, far, wall(12, 2)), 2);
    assert_eq!(Walls::between(ear, far, wall(12, 9)), Walls::MOST);
    assert_eq!(Walls::between(ear, far, wall(2, 1)), 0, "heard over a low wall");
    let door = |c: IVec3| wall(12, 1)(c) && c.z != 0;
    assert_eq!(Walls::between(ear, far, door), 0, "through a door");
    let block = IVec3::new(3, 0, 0);
    assert_eq!(Walls::between(ear, block.as_vec3() + 0.5, |c| c == block || c.y < 0), 0, "a block broken before the eyes");
    let heard = |walls: f32| Walls { found: walls, heard: walls, next: 0.0 }.keep();
    assert_eq!(heard(0.0), (1.0, f32::INFINITY));
    for (fewer, more) in [(0.5, 1.0), (1.0, 2.0), (2.0, 3.0)] {
        assert!(heard(more).0 < heard(fewer).0 && heard(more).1 < heard(fewer).1);
    }
}

/// The air dulls what is far, and leaves what is near.
#[test]
fn the_air_dulls_what_is_far() {
    assert!(through_air(2.0) > 16_000.0);
    assert!(through_air(16.0) < 11_000.0 && through_air(48.0) < 5_000.0 && through_air(48.0) > 1_500.0);
}

/// A place echoes as what it is made of: a cavern long and from far, a room close and short,
/// a wood hardly, open land not at all; and half of each is between them.
#[test]
fn places_echo_as_they_are() {
    let spaces = base().spaces;
    let only = |place: Place, part: f32| space(&spaces, Place::ALL.map(|p| (p, if p == place { part } else { 0.0 })));
    let (open, wood, room, tunnel, cavern) = (only(Place::Wood, 0.0), only(Place::Wood, 1.0), only(Place::Indoors, 1.0), only(Place::Tunnel, 1.0), only(Place::Cavern, 1.0));
    assert_eq!((open.room, open.hall), (0.0, 0.0));
    assert!(cavern.hall > wood.hall && cavern.hall_seconds > 1.5 && cavern.room == 0.0);
    assert!(room.room > 0.0 && room.hall == 0.0 && room.room_seconds < tunnel.room_seconds && tunnel.room > room.room);
    assert!(only(Place::Cavern, 0.5).hall < cavern.hall);
    let mixed = space(&spaces, [(Place::Wood, 0.0), (Place::Indoors, 0.0), (Place::Tunnel, 0.5), (Place::Cavern, 0.5)]);
    assert!(mixed.room > 0.0 && mixed.hall > 0.0 && (mixed.hall_seconds - cavern.hall_seconds).abs() < 1e-4);
}

/// The shipped mix passes its check; a category given no voices, or more than
/// [`VOICES_MOST`], fails it.
#[test]
fn voices_are_bounded() {
    let mix = base();
    assert_eq!(mix.check(), Ok(()));
    for (n, bad) in [(0, true), (VOICES_MOST, false), (VOICES_MOST + 1, true)] {
        let mut changed = mix.clone();
        changed.voices.insert(Category::Creatures, n);
        assert_eq!(changed.check().is_err(), bad, "{n} voices");
    }
}

/// A clip of ours as an asset.
fn shipped(path: &str) -> AudioSource {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(path);
    AudioSource { bytes: std::fs::read(&file).unwrap_or_else(|e| panic!("{path}: {e}")).into() }
}

/// The whole way from a voice spawned to what leaves the desk, but for the speakers: it is
/// heard, from its side, softer as the player goes; stops when despawned; and is gone when it
/// has played.
#[test]
fn a_voice_spawned_is_heard_until_it_ends() {
    let mut app = App::new();
    let (orders, taken) = unbounded();
    let (finished, done) = unbounded();
    let mut desk = Desk::new(taken, finished);
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<AudioSource>()
        .insert_resource(Mix(base()))
        .insert_resource(Link { orders, done, space: Space::default() })
        .init_resource::<Surroundings>()
        .add_systems(PostUpdate, (number, make_room, end, play, steer, echo).chain());
    let camera = app.world_mut().spawn((Camera3d::default(), GlobalTransform::default())).id();
    let clip = app.world_mut().resource_mut::<Assets<AudioSource>>().add(shipped("content/base/sounds/ambience/seep_1.ogg"));
    let voice = app.world_mut().spawn(Voice::new(Category::Creatures, clip.clone(), 1.0).at(Vec3::X * 6.0, 40.0)).id();
    app.update();
    let mut hear = |seconds: f32| -> [f32; 2] {
        let both: Vec<f32> = desk.by_ref().take((seconds * RATE as f32) as usize * 2).collect();
        [0, 1].map(|ear| crate::sfx::mean_loudness(&both.iter().skip(ear).step_by(2).copied().collect::<Vec<_>>()))
    };
    hear(1.5);
    let [left, right] = hear(0.5);
    assert!(right > 0.01 && right > left * 1.5, "from the right: {left} {right}");
    // The player walks off: softer. (The camera looks along -Z.)
    *app.world_mut().get_mut::<GlobalTransform>(camera).unwrap() = GlobalTransform::from_translation(Vec3::X * -20.0);
    app.update();
    hear(0.2);
    let [_, farther] = hear(0.5);
    assert!(farther < right * 0.5 && farther > 0.0, "{farther} against {right}");
    app.world_mut().entity_mut(voice).despawn();
    hear(0.2);
    assert!(hear(0.2)[1] < 1e-4, "still heard");
    // Left to play, one ends itself.
    let short = app.world_mut().resource_mut::<Assets<AudioSource>>().add(shipped("content/base/sounds/pickup_1.ogg"));
    let voice = app.world_mut().spawn(Voice::new(Category::Everyday, short, 1.0)).id();
    app.update();
    hear(0.6);
    app.update();
    app.update();
    assert!(app.world().get_entity(voice).is_err(), "played and still there");
    // In a silent run there is no desk, and voices go as they come.
    app.world_mut().remove_resource::<Link>();
    let voice = app.world_mut().spawn(Voice::new(Category::Everyday, clip, 1.0)).id();
    app.update();
    app.update();
    assert!(app.world().get_entity(voice).is_err());
}

/// `cargo test --profile iter -p voxmar_client sound_preview -- --ignored` plays the game's
/// sounds on its own desk, as loud as the game plays them, into `target/sound_preview/`: a
/// walk over every ground, work with each tool to its break, and a fight in the open, in a
/// wood and in a cavern over music and ambience.
#[test]
#[ignore]
fn sound_preview() {
    use crate::ambience::tests::decode;
    use crate::fight_fx::{resolve, style::FightLook};
    use crate::sfx::{Cue, MASTER, Turns};
    use voxmar_engine::block::Sound;
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let content = voxmar_server::load_content(&assets).unwrap();
    let recorded = Recordings::load(&content.files).unwrap();
    let look = FightLook::load(&content.files).unwrap();
    let presses: Vec<Press> = base().presses.iter().map(PressDef::press).collect();
    // A sound at a time: which clips, how loud, how fast, on which bus.
    type Timeline = Vec<(f32, Vec<String>, f32, f32, Category)>;
    let play = |file: &str, seconds: f32, place: [f32; 4], beds: &[(&str, f32, Category)], timeline: Timeline| {
        let (orders, taken) = unbounded();
        let mut desk = Desk::new(taken, unbounded().0);
        let mut turns = Turns::default();
        let mut sources = Assets::<AudioSource>::default();
        let mut handles: std::collections::HashMap<String, Handle<AudioSource>> = Default::default();
        orders.send(Order::Presses(presses.clone())).unwrap();
        orders.send(Order::Space(space(&base().spaces, std::array::from_fn(|i| (Place::ALL[i], place[i]))))).unwrap();
        let tape = |path: &str| {
            let [left, right] = decode(path);
            Tape { samples: Box::new(left.into_iter().zip(right).flat_map(|(l, r)| [l, r]).collect::<Vec<_>>().into_iter()), channels: 2, rate: RATE }
        };
        let mut events: Vec<(f32, Order)> = Vec::new();
        let mut id = 0;
        for &(path, gain, category) in beds {
            let long = decode(path)[0].len() as f32 / RATE as f32;
            let mut at = 0.0;
            while at < seconds {
                id += 1;
                events.push((at, Order::Start { id, tape: tape(path), bus: category as usize, key: false, level: Level { gain, ..Level::default() } }));
                at += if long < 10.0 { 6.5 } else { long };
            }
        }
        for (at, clips, gain, speed, category) in timeline {
            let takes: Vec<(String, Handle<AudioSource>)> = clips
                .iter()
                .map(|path| (path.clone(), handles.entry(path.clone()).or_insert_with(|| sources.add(AudioSource { bytes: Vec::new().into() })).clone()))
                .collect();
            let path = turns.take(&takes, |take| &take.1).unwrap().0.clone();
            id += 1;
            let gain = gain * MASTER * turns.between(0.92, 1.06);
            events.push((at, Order::Start { id, tape: tape(&path), bus: category as usize, key: false, level: Level { gain, speed: speed * turns.between(0.95, 1.05), send: gain, ..Level::default() } }));
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut left, mut right, mut now) = (Vec::new(), Vec::new(), 0.0);
        for (at, order) in events {
            let frames = ((at - now).max(0.0) * RATE as f32) as usize;
            for frame in desk.by_ref().take(frames * 2).collect::<Vec<_>>().chunks(2) {
                left.push(frame[0]);
                right.push(frame[1]);
            }
            now = at.max(now);
            orders.send(order).unwrap();
        }
        for frame in desk.by_ref().take(((seconds - now + 2.0).max(0.0) * RATE as f32) as usize * 2).collect::<Vec<_>>().chunks(2) {
            left.push(frame[0]);
            right.push(frame[1]);
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/sound_preview");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{file}.wav")), crate::sfx::wav_stereo(&left, &right)).unwrap();
        let peak = left.iter().chain(&right).fold(0.0f32, |m, s| m.max(s.abs()));
        println!("{file}: {:.0} s, peak {peak:.2}, loudest 50 ms {:.1} dB", left.len() as f32 / RATE as f32, db(crate::sfx::loudness(&left, 1)));
    };
    let block = |sound: Sound, cue: Cue, at: f32| {
        let (paths, gain, speed) = recorded.families[&sound].clips(cue).unwrap();
        (at, paths.to_vec(), gain * cue.gain(), speed, Category::Everyday)
    };
    let mut walk = Timeline::new();
    let mut work = Timeline::new();
    for (i, sound) in Sound::ALL.into_iter().enumerate() {
        let at = i as f32 * 7.0;
        (0..5).for_each(|n| walk.push(block(sound, Cue::Step, at + n as f32 * 0.42)));
        (0..7).for_each(|n| walk.push(block(sound, Cue::Run, at + 2.4 + n as f32 * 0.32)));
        walk.extend([block(sound, Cue::Jump, at + 4.9), block(sound, Cue::Land, at + 5.5)]);
        let at = i as f32 * 4.5;
        (0..7).for_each(|n| work.push(block(sound, Cue::Hit, at + n as f32 * 0.25)));
        work.extend([block(sound, Cue::Break, at + 1.75), block(sound, Cue::Place, at + 3.2)]);
    }
    play("walk", 84.0, [0.0; 4], &[], walk);
    play("work", 54.0, [0.0; 4], &[], work);
    let blow = |at: f32, name: &str| {
        let sound = &look.sounds[resolve(&look, name).unwrap()];
        (at, sound.takes.clone(), sound.gain, 1.0, Category::Combat)
    };
    let mut fight = Timeline::new();
    // Each: a combo of three on the beat with a flourish, a guard and a perfect block answered,
    // a blow taken, and the kill.
    for (k, (class, style, body, windup, every)) in [("sword", "slash", "hide", 0.1, 0.6), ("mace", "crush", "shell", 0.18, 0.87), ("dagger", "stab", "flesh", 0.06, 0.4), ("axe", "slash", "wood", 0.15, 0.8), ("fist", "crush", "flesh", 0.08, 0.6)].into_iter().enumerate() {
        let start = 0.5 + k as f32 * 9.0;
        for n in 0..4 {
            let at = start + n as f32 * every;
            fight.push(blow(at, &format!("swing.{class}")));
            fight.extend([blow(at + windup, &format!("hit.{style}")), blow(at + windup, &format!("hit.{body}"))]);
            if n > 0 {
                fight.push(blow(at + windup, "beat"));
            }
            if n == 3 {
                fight.push(blow(at + windup, "flourish"));
            }
        }
        let at = start + 4.2;
        fight.extend([blow(at - 0.45, "tell.snarl"), blow(at - 0.2, "guard"), blow(at, "perfect"), blow(at + 0.4, &format!("swing.{class}")), blow(at + 0.4 + windup, &format!("hit.{style}")), blow(at + 0.4 + windup, "counter")]);
        fight.extend([blow(at + 1.3, "tell.growl"), blow(at + 1.6, "hurt"), blow(at + 2.4, &format!("swing.{class}")), blow(at + 2.4 + windup, &format!("hit.{style}")), blow(at + 2.4 + windup, "kill")]);
    }
    fight.extend([blow(46.0, "draw.bow"), blow(46.45, "swing.bow"), blow(46.6, "shot.thock"), blow(47.5, "draw.sling"), blow(47.75, "swing.sling"), blow(47.95, "shot.clatter"), blow(48.6, "dodge"), blow(48.75, "miss")]);
    let music = std::fs::read_dir(assets.join("music/lyria")).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|e| e == "mp3" || e == "ogg")).unwrap();
    let music = music.strip_prefix(&assets).unwrap().to_string_lossy().into_owned();
    let bed = |name: &str| ambience(&content.files, name);
    let (breeze, birds, cave) = (bed("breeze"), bed("birds_far"), bed("dry_cave"));
    play("fight_in_a_wood", 50.0, [1.0, 0.0, 0.0, 0.0], &[(&music, 0.25, Category::Music), (&breeze.0, breeze.1, Category::Ambience), (&birds.0, birds.1, Category::Ambience)], fight.clone());
    play("fight_in_a_cavern", 50.0, [0.0, 0.0, 0.0, 1.0], &[(&cave.0, cave.1, Category::Ambience)], fight);
}

/// A bed's first segment and how loud the game plays it.
fn ambience(files: &[ContentFile], name: &str) -> (String, f32) {
    let ambience = crate::ambience::defs::Ambience::load(files).unwrap();
    let bed = ambience.beds.iter().find(|bed| bed.name.ends_with(&format!(":{name}"))).unwrap();
    (bed.segments[0].clone(), bed.volume * 0.65 * crate::sfx::MASTER)
}
