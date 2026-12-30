//! Quests (the progression plan's quest engine, P20): content (each package's
//! `quests.ron`), checked against what a player has already done, so a quest completes the
//! moment its tasks hold, however long ago they were done. Quests point the way and reward
//! the walk with experience, items and knowledge; one thing only is locked behind them: an
//! age's rite (`opens`), done, opens the recipes that name that age (`age` in recipes.ron),
//! the next age's stations.
//!
//! A quest has tasks, any one of which completes it (the routes: craft it, or find it), and
//! may need other quests first (`"a|b"` for either). Each task is a few goals that must all
//! hold. Goals read the player's state: their journal (kills, catches, plants picked, ores
//! mined, biomes stood in), their tallies of things made and cooked, their skills, what they
//! carry, and whether they have a home.
//!
//! Finishing a quest does not pay it: the rewards wait for the player to claim them in the
//! quest screen (`QuestState::claimed`), unless the quest pays nothing.

use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};

use crate::block::{BlockId, BlockRegistry, RegistryError};
use crate::creature::CreatureRegistry;
use crate::fishing::FishingRegistry;
use crate::journal::{Journal, Page};
use crate::multiblock::MultiblockRegistry;
use crate::skill::SkillRegistry;

/// Something a player must have done.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Goal {
    /// Made this many of an item (or of anything with a tag, `tag:TAG`) at a crafting grid.
    Craft(String, u32),
    /// Cooked this many of an item, or of anything with a tag.
    Cook(String, u32),
    /// Successfully cooked this many of an item at a station with this tag.
    CookAt(String, String, u32),
    /// Caught this many fish (of one kind, or `any`), or this many kinds (`Kinds`).
    Catch(String, u32),
    /// Killed this many of a creature (or `any`).
    Kill(String, u32),
    /// Tamed this many of a creature (or `any`).
    Tame(String, u32),
    /// Drew this many wild creatures (a creature, or `any`) up close by holding their
    /// favourite food: each creature counts once.
    Lured(String, u32),
    /// Picked or harvested this many of a plant (or `any`).
    Pick(String, u32),
    /// Mined this many of an ore or rock (or `any`).
    Mine(String, u32),
    /// Stood in this many different biomes.
    Visit(u32),
    /// Found this many entries on a journal page.
    Discover(Page, u32),
    /// Done this many different kinds of a journal page's entries at least once each (killed,
    /// caught, picked, mined; only seen does not count), among `any`, a `tag:TAG` or one
    /// name: `Kinds(Plants, "any", 5)` is five different plants picked.
    Kinds(Page, String, u32),
    /// Reached a level in a skill.
    Level(String, u8),
    /// Carries this many of an item, or of anything with a tag.
    Have(String, u32),
    /// Has a home (a lit hearth).
    Home,
    /// Built a standing multiblock this many times.
    Built(String, u32),
    /// Lit a standing multiblock, with its required fuel, this many times.
    Lit(String, u32),
    /// Looked an item up in the recipe viewer (the item may be `any` or `tag:TAG`).
    LookUp(String),
    /// Keeps this many animals at once whose condition is at least this percent (a newly
    /// tamed one starts at 60; only food, water, room and shelter raise it). What they
    /// keep now, not a count of what was done.
    Thriving(u32, u8),
    /// Had dealings with this many parties of a wandering kind (or `any`), or with this many
    /// different kinds (`Kinds`): a line said that gave or took something, a show watched, a
    /// share of a hunt, a captive's or a guided one's thanks, a lure followed to its end. A
    /// greeting alone is no dealing.
    Met(String, u32),
    /// Had this many dealings with one line of a wandering kind, by the line's name in
    /// wandering.ron (`Dealt("herb_gatherer", "roots", 1)`): as `Met` counts, but that line
    /// only, for a lesson one line alone teaches. Load-checked: the kind has that line.
    Dealt(String, String, u32),
    /// Turned a prayer (or `any`) on this many times.
    Prayed(String, u32),
    /// Offered this many of an item (or `any`, or a `tag:TAG`) at an altar.
    Offered(String, u32),
    /// Opened this many locked chests (a chest block, `any`, or a `tag:TAG`) by picking the lock.
    Opened(String, u32),
    /// Grew this many crops by spreading a fertiliser on them (an item, `any`, or a
    /// `tag:TAG`): one compost on three crops is three.
    Fertilised(String, u32),
    /// Ate this many of a food (an item, `any`, or a `tag:TAG`).
    Ate(String, u32),
    /// Was under an effect (by name) at least once, whatever gave it: a food, smoke, a
    /// home's comfort.
    Felt(String),
    /// Laid a recipe for this item (or `any`, or a `tag:TAG`) into the crafting grid this
    /// many times with the recipe viewer's Lay, taking from a store in the home.
    Laid(String, u32),
    /// Put this many of an item (or `any`, or a `tag:TAG`) away into a home's stores with the
    /// Put away key (`base:put_away`); a move into an open store by hand is `Stocked`'s.
    PutAway(String, u32),
    /// Mended this many worn tools or weapons (one, `any`, or a `tag:TAG`) at the crafting
    /// grid, by the block each is mended at.
    Mended(String, u32),
    /// Set down this many blocks that water crops (a block, `any` or a `tag:TAG`, such as a
    /// well) by tilled ground, near enough to keep it moist.
    Watering(String, u32),
    /// Set down this many of a block (an item, `any` or a `tag:TAG`) from the hand.
    Placed(String, u32),
    /// Has this many of an item (or `any`, or a `tag:TAG`) put into stores of one kind (a
    /// store block, or a `tag:TAG` some store has) and left there: what is taken back out
    /// again counts against it.
    Stocked(String, String, u32),
    /// Made this many of an item (or a `tag:TAG`) by a recipe made near a block with this
    /// tag (`near` in recipes.ron), such as planks split on a chopping block.
    CraftNear(String, String, u32),
    /// Took this many creatures (one a trap catches, or `any`) from a sprung trap.
    Trapped(String, u32),
    /// Dodged this many creatures' blows as they came down (a dash through one, not a step
    /// out of its reach).
    Dodged(u32),
    /// Took this many creatures' blows on a raised guard, perfectly or not.
    Blocked(u32),
    /// Finished this many quests of an age (`nomad`), its capstones among them: an age's
    /// rite asks for a share of its book. Counted by the registry (`QuestRegistry::measure`).
    QuestsDone(String, u32),
    /// Finished this many of an age's capstones (`capstone: true`, a path's last quest).
    Capstones(String, u32),
}

impl Goal {
    /// The item (a name, `tag:TAG` or `any`) a goal asks the player to make, carry, get or
    /// use, if it asks for one.
    pub fn item(&self) -> Option<&str> {
        match self {
            Goal::Catch(item, _) if item == "Kinds" => None,
            Goal::Craft(item, _)
            | Goal::Cook(item, _)
            | Goal::CookAt(item, _, _)
            | Goal::Catch(item, _)
            | Goal::Pick(item, _)
            | Goal::Mine(item, _)
            | Goal::Have(item, _)
            | Goal::LookUp(item)
            | Goal::Offered(item, _)
            | Goal::Ate(item, _)
            | Goal::Laid(item, _)
            | Goal::PutAway(item, _)
            | Goal::Mended(item, _)
            | Goal::Watering(item, _)
            | Goal::Fertilised(item, _) => Some(item),
            _ => None,
        }
    }
}

/// The quests with a goal that names `item` (by name, short name or one of its tags; a
/// goal for `any` names nothing), in the book's order: what the recipe viewer lists as
/// asking for it.
pub fn asking<'a>(quests: &'a QuestRegistry, blocks: &crate::block::BlockRegistry, item: crate::block::BlockId) -> Vec<&'a QuestDef> {
    let def = blocks.def(item);
    let names = |want: &str| match want.strip_prefix("tag:") {
        Some(tag) => def.has_tag(tag),
        None => def.name == want || def.name.rsplit(':').next() == Some(want),
    };
    quests.iter().filter(|quest| quest.tasks.iter().flatten().filter_map(Goal::item).any(names)).collect()
}

/// One way to finish a quest: every goal must hold.
pub type Task = Vec<Goal>;

/// What finishing a quest gives.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Reward {
    /// Experience in a skill.
    Xp(String, f32),
    /// Items.
    Item(String, u8),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestDef {
    pub name: String,
    /// The age's chapter it belongs to (`nomad`, `farm`) and its branch in it (`main`,
    /// `hunter`, `fishing`...).
    pub age: String,
    pub branch: String,
    pub title: String,
    /// Why it is worth doing: the reason and what it brings, shown first.
    pub why: String,
    /// Any one of these finishes it.
    pub tasks: Vec<Task>,
    /// Quests that come before it; `"a|b"` takes either.
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub rewards: Vec<Reward>,
    /// The last quest of its path, which pays something useful at that point: an age's
    /// rite asks for some of these (`Capstones`).
    #[serde(default)]
    pub capstone: bool,
    /// A side quest of its path, which its capstone need not wait on: every other quest of
    /// the path (but the age's rite) is in the capstone's `after` chain, load-checked.
    #[serde(default)]
    pub side: bool,
    /// The age this quest, done, opens: its rite. Recipes that name the age (`age` in
    /// recipes.ron) are refused until it is done. One rite to an age, load-checked.
    #[serde(default)]
    pub opens: Option<String>,
    /// Quests its text names to do while it waits (a load firing, a clamp smouldering):
    /// each opens while this one is open and has its title in brackets in `why`, load-checked.
    #[serde(default)]
    pub meanwhile: Vec<String>,
    /// Quests to follow on screen in its place once it is done, first in order, whether they
    /// wait on it or not: the way on for one who does what the tracker says (the interface's
    /// follow-on). Load-checked to exist.
    #[serde(default)]
    pub then: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct QuestFile {
    #[serde(default)]
    pub quests: Vec<QuestDef>,
    /// How the interface follows pinned quests (`core/quests.ron`); a later package
    /// changes what it gives, field by field.
    #[serde(default)]
    pub tracker: Option<TrackerPatch>,
    /// What the quests' experience rewards are worth (`core/quests.ron`); a later package
    /// changes it field by field.
    #[serde(default)]
    pub pays: Option<PaysPatch>,
    /// Where it was read from, `package/file`, for the load checks to name.
    #[serde(skip)]
    pub source: String,
}

/// What a package changes of how pinned quests are followed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackerPatch {
    #[serde(default)]
    pub pins: Option<usize>,
    /// Quests pinned for a player whose book is new (nothing done, nothing pinned).
    #[serde(default)]
    pub start_pins: Option<Vec<String>>,
    #[serde(default)]
    pub done_stays: Option<f32>,
    #[serde(default)]
    pub backing_alpha: Option<f32>,
    #[serde(default)]
    pub follow_on: Option<bool>,
    #[serde(default)]
    pub ways: Option<usize>,
    #[serde(default)]
    pub book_key: Option<bool>,
}

/// What a package changes of what quests pay.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaysPatch {
    #[serde(default)]
    pub xp: Option<f32>,
    #[serde(default)]
    pub capstone_xp: Option<f32>,
}

/// What the quests' experience rewards are worth: each `Xp` a quest file writes is paid,
/// shown and counted times `xp`, and a capstone's times `capstone_xp` again, so a whole
/// book's rewards move with one setting. Applied as the quests load, so everything that
/// reads a quest's rewards (the server paying them, the book and tracker showing them,
/// the walks counting them) reads the same number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pays {
    pub xp: f32,
    pub capstone_xp: f32,
}

impl Default for Pays {
    fn default() -> Self {
        Self { xp: 1.0, capstone_xp: 1.0 }
    }
}

impl Pays {
    /// The most either scale may be: more would make a book's numbers meaningless.
    pub const MOST: f32 = 10.0;

    /// What one experience written in `quest`'s rewards is worth.
    pub fn of(&self, quest: &QuestDef) -> f32 {
        if quest.capstone { self.xp * self.capstone_xp } else { self.xp }
    }
}

/// How the interface follows pinned quests on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracker {
    /// Quests pinned at once, at most.
    pub pins: usize,
    /// Seconds a done quest stays on screen, ticked, before it drops off.
    pub done_stays: f32,
    /// How opaque the backing behind each pinned quest is, 0 to 1.
    pub backing_alpha: f32,
    /// Whether a pinned quest that drops off done leaves the quests it opens pinned in its
    /// place, so what to do next is always on screen.
    pub follow_on: bool,
    /// How many pinned quests, from the top, show a way to meet their next goal under it.
    pub ways: usize,
    /// Whether the tracker names the key that opens the quest book at the quest.
    pub book_key: bool,
}

impl Default for Tracker {
    fn default() -> Self {
        Self { pins: 3, done_stays: 5.0, backing_alpha: 0.5, follow_on: true, ways: 1, book_key: true }
    }
}

/// Every quest, in the order packages list them.
#[derive(Debug, Default)]
pub struct QuestRegistry {
    quests: Vec<QuestDef>,
    tracker: Tracker,
    pays: Pays,
    start_pins: Vec<String>,
    /// Each quest's `Placed` goals, by the quest's name and what it wants set down (a name,
    /// `any` or `tag:`), gathered once the content is named (`resolve`).
    placing: Vec<(String, String)>,
}

/// What a player has done, as quests read it.
pub struct Progress<'a> {
    pub journal: &'a Journal,
    /// Tallies by key: `crafted:<item>`, `cooked:<item>`, `tamed:<creature>`, `met:<event>`,
    /// `prayed:<prayer>`, `offered:<item>`.
    pub tallies: &'a FxHashMap<String, u32>,
    /// Their level in a skill, by name.
    pub level: &'a dyn Fn(&str) -> u8,
    /// How many of an item (or of anything with a tag, `tag:TAG`) they carry.
    pub carried: &'a dyn Fn(&str) -> u32,
    /// Whether an item name matches a goal's `tag:TAG`.
    pub has_tag: &'a dyn Fn(&str, &str) -> bool,
    /// What breaking a block (by name) gives, if anything: a Mine goal counts every block
    /// that drops its ore (deepslate copper and copper samples for copper).
    pub drops: &'a dyn Fn(&str) -> Option<String>,
    /// How many animals they keep with a condition of at least this percent.
    pub thriving: &'a dyn Fn(u8) -> u32,
    pub home: bool,
}

impl Progress<'_> {
    /// How far a goal has got, out of what it asks.
    pub fn goal(&self, goal: &Goal) -> (u32, u32) {
        let matches = |want: &str, name: &str| match want.strip_prefix("tag:") {
            Some(tag) => (self.has_tag)(name, tag),
            None => want == "any" || want == name || name.rsplit(':').next() == Some(want),
        };
        let journal = |page: Page, want: &str| self.journal.entries().filter(|e| e.page == page && matches(want, &e.name)).map(|e| e.count).sum::<u32>();
        // A full name (as `resolve` leaves every name) is one key; `any` and a tag look at
        // every key of the kind.
        let tally = |kind: &str, want: &str| {
            if want != "any" && !want.starts_with("tag:") && want.contains(':') {
                return self.tallies.get(&format!("{kind}:{want}")).copied().unwrap_or(0);
            }
            self.tallies.iter().filter_map(|(key, &n)| Some((key.strip_prefix(kind)?.strip_prefix(':')?, n))).filter(|(name, _)| matches(want, name)).map(|(_, n)| n).sum::<u32>()
        };
        match goal {
            Goal::Craft(item, n) => (tally("crafted", item), *n),
            Goal::Cook(item, n) => (tally("cooked", item), *n),
            Goal::CookAt(item, station, n) => (tally(&format!("cooked_at:{station}"), item), *n),
            Goal::Catch(fish, n) if fish == "Kinds" => (self.journal.found(Page::Fish) as u32, *n),
            Goal::Catch(fish, n) => (journal(Page::Fish, fish), *n),
            Goal::Kill(creature, n) => (journal(Page::Animals, creature) + journal(Page::Monsters, creature) + journal(Page::Bosses, creature), *n),
            Goal::Tame(creature, n) => (tally("tamed", creature), *n),
            Goal::Lured(creature, n) => (tally("lured", creature), *n),
            Goal::Pick(plant, n) => (journal(Page::Plants, plant), *n),
            Goal::Mine(ore, n) => {
                let mined = self.journal.entries().filter(|e| e.page == Page::Ores && (matches(ore, &e.name) || (self.drops)(&e.name).is_some_and(|d| matches(ore, &d))));
                (mined.map(|e| e.count).sum(), *n)
            }
            Goal::Visit(n) => (self.journal.found(Page::Biomes) as u32, *n),
            Goal::Discover(page, n) => (self.journal.found(*page) as u32, *n),
            Goal::Kinds(page, want, n) => (self.journal.entries().filter(|e| e.page == *page && e.count > 0 && matches(want, &e.name)).count() as u32, *n),
            Goal::Level(skill, n) => ((self.level)(skill) as u32, *n as u32),
            Goal::Have(item, n) => ((self.carried)(item), *n),
            Goal::Home => (u32::from(self.home), 1),
            Goal::Built(structure, n) => (tally("built", structure), *n),
            Goal::Lit(structure, n) => (tally("lit", structure), *n),
            Goal::LookUp(item) => (tally("lookedup", item).min(1), 1),
            Goal::Thriving(n, percent) => ((self.thriving)(*percent), *n),
            Goal::Met(kind, n) if kind == "Kinds" => (self.tallies.iter().filter(|&(key, &times)| times > 0 && key.starts_with("met:")).count() as u32, *n),
            Goal::Met(kind, n) => (tally("met", kind), *n),
            Goal::Dealt(kind, line, n) => (tally("dealt", &format!("{kind}/{line}")), *n),
            Goal::Prayed(prayer, n) => (tally("prayed", prayer), *n),
            Goal::Offered(item, n) => (tally("offered", item), *n),
            Goal::Opened(chest, n) => (tally("opened", chest), *n),
            Goal::Fertilised(item, n) => (tally("fertilised", item), *n),
            Goal::Ate(food, n) => (tally("ate", food), *n),
            Goal::Felt(effect) => (tally("felt", effect).min(1), 1),
            Goal::Laid(item, n) => (tally("laid", item), *n),
            Goal::PutAway(item, n) => (tally("put_away", item), *n),
            Goal::Mended(item, n) => (tally("mended", item), *n),
            Goal::Watering(block, n) => (tally("watering", block), *n),
            Goal::Placed(block, n) => (tally("placed", block), *n),
            // A store tag sums every store kind with it (`stocked:STORE:ITEM`, a store's
            // full name being one `package:name`).
            Goal::Stocked(item, store, n) if store.starts_with("tag:") => {
                let kept = self.tallies.iter().filter_map(|(key, &n)| {
                    let rest = key.strip_prefix("stocked:")?;
                    let split = rest.match_indices(':').nth(1)?.0;
                    (matches(store, &rest[..split]) && matches(item, &rest[split + 1..])).then_some(n)
                });
                (kept.sum::<u32>(), *n)
            }
            Goal::Stocked(item, store, n) => (tally(&format!("stocked:{store}"), item), *n),
            Goal::CraftNear(item, near, n) => (tally(&format!("crafted_near:{near}"), item), *n),
            Goal::Trapped(creature, n) => (tally("trapped", creature), *n),
            Goal::Dodged(n) => (tally("defended", "dodged"), *n),
            Goal::Blocked(n) => (tally("defended", "blocked"), *n),
            // Counts of quests are the registry's, which knows each quest's age.
            Goal::QuestsDone(_, n) | Goal::Capstones(_, n) => (0, *n),
        }
    }

}

/// A quest's state as the client is told it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestState {
    pub name: String,
    pub done: bool,
    /// Done and paid out. A done quest with rewards waits to be claimed in the quest screen
    /// (`ClientMessage::ClaimQuest`); one with none is claimed the moment it is done.
    pub claimed: bool,
    /// For each task, each goal's progress: (have, need).
    pub tasks: Vec<Vec<(u32, u32)>>,
}

impl QuestDef {
    /// Whether finishing it pays anything out, to be claimed.
    pub fn pays(&self) -> bool {
        !self.rewards.is_empty()
    }
}

/// Every quest `quest` waits on, directly or through what those wait on, any of an
/// either-or counted.
fn waited_on<'a>(quests: &'a [QuestDef], quest: &QuestDef) -> FxHashSet<&'a str> {
    let mut seen = FxHashSet::default();
    let mut todo: Vec<&str> = quest.after.iter().flat_map(|a| a.split('|')).collect();
    while let Some(name) = todo.pop() {
        if let Some(q) = quests.iter().find(|q| q.name == name).filter(|q| seen.insert(q.name.as_str())) {
            todo.extend(q.after.iter().flat_map(|a| a.split('|')));
        }
    }
    seen
}

/// The first quest, in book order, that no way through the book opens, and the loop of
/// `after`s that keeps it shut, from it back to the quest the loop closes on: `[a, b, a]` for
/// a quest `a` after `b` after `a`. None when every quest opens. A quest opens once each of
/// its `after`s has one of its choices open.
fn never_open(quests: &[QuestDef]) -> Option<Vec<String>> {
    let index: FxHashMap<&str, usize> = quests.iter().enumerate().map(|(i, q)| (q.name.as_str(), i)).collect();
    let mut opens = vec![false; quests.len()];
    let mut grew = true;
    while grew {
        grew = false;
        for (i, quest) in quests.iter().enumerate() {
            if !opens[i] && quest.after.iter().all(|after| after.split('|').any(|name| index.get(name).is_some_and(|&j| opens[j]))) {
                opens[i] = true;
                grew = true;
            }
        }
    }
    let first = opens.iter().position(|open| !open)?;
    // Each shut quest waits on an `after` none of whose choices opens: follow its first
    // choice until a quest comes round again.
    let mut path = vec![first];
    loop {
        let at = *path.last().unwrap();
        let shut = quests[at].after.iter().find(|after| !after.split('|').any(|name| index.get(name).is_some_and(|&j| opens[j])))?;
        let next = index[shut.split('|').next().unwrap_or_default()];
        if let Some(from) = path.iter().position(|&p| p == next) {
            path.push(next);
            return Some(path[from..].iter().map(|&i| quests[i].name.clone()).collect());
        }
        path.push(next);
    }
}

impl QuestRegistry {
    pub fn read(namespace: &str, source: &str) -> Result<QuestFile, RegistryError> {
        Self::read_named(namespace, "quests.ron", source)
    }

    /// One of a package's quest files, `quests.ron` or a `quests_<topic>.ron`, named in its
    /// errors.
    pub fn read_named(namespace: &str, file: &str, source: &str) -> Result<QuestFile, RegistryError> {
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let from = format!("{namespace}/{file}");
        let mut file: QuestFile = options.from_str(source).map_err(|e| RegistryError(format!("{from}: {e}")))?;
        file.source = from;
        let qualify = |name: &mut String| {
            if !name.contains(':') {
                *name = format!("{namespace}:{name}");
            }
        };
        for name in file.tracker.iter_mut().filter_map(|t| t.start_pins.as_mut()).flatten() {
            qualify(name);
        }
        for quest in &mut file.quests {
            qualify(&mut quest.name);
            // A reward item's full name is written when the content loads (`resolve`), which also
            // lets a mod's quest name a base item without its package.
            for after in &mut quest.after {
                *after = after.split('|').map(|n| if n.contains(':') { n.to_owned() } else { format!("{namespace}:{n}") }).collect::<Vec<_>>().join("|");
            }
            for name in quest.meanwhile.iter_mut().chain(&mut quest.then) {
                qualify(name);
            }
        }
        Ok(file)
    }

    pub fn new(files: Vec<QuestFile>) -> Result<Self, RegistryError> {
        // Packages in order, each changing what it gives.
        let mut tracker = Tracker::default();
        let mut start_pins = Vec::new();
        // The files that last changed the tracker and set the start pins, for their errors.
        let (mut tracker_from, mut pins_from) = ("quests.ron", "quests.ron");
        for (patch, source) in files.iter().filter_map(|f| Some((f.tracker.as_ref()?, f.source.as_str()))) {
            tracker_from = source;
            if let Some(names) = &patch.start_pins {
                start_pins = names.clone();
                pins_from = source;
            }
            tracker.pins = patch.pins.unwrap_or(tracker.pins);
            tracker.done_stays = patch.done_stays.unwrap_or(tracker.done_stays);
            tracker.backing_alpha = patch.backing_alpha.unwrap_or(tracker.backing_alpha);
            tracker.follow_on = patch.follow_on.unwrap_or(tracker.follow_on);
            tracker.ways = patch.ways.unwrap_or(tracker.ways);
            tracker.book_key = patch.book_key.unwrap_or(tracker.book_key);
        }
        if tracker.pins == 0 || !(tracker.done_stays >= 0.0) || !(0.0..=1.0).contains(&tracker.backing_alpha) {
            return Err(RegistryError(format!("{tracker_from}: the tracker needs a pin or more, a stay of 0 s or more and a backing from 0 to 1, not {tracker:?}")));
        }
        let (tracker_from, pins_from) = (tracker_from.to_owned(), pins_from.to_owned());
        let mut pays = Pays::default();
        for (patch, source) in files.iter().filter_map(|f| Some((f.pays.as_ref()?, f.source.as_str()))) {
            pays.xp = patch.xp.unwrap_or(pays.xp);
            pays.capstone_xp = patch.capstone_xp.unwrap_or(pays.capstone_xp);
            if ![pays.xp, pays.capstone_xp].iter().all(|x| x.is_finite() && *x > 0.0 && *x <= Pays::MOST) {
                return Err(RegistryError(format!("{source}: quests pay experience times more than 0 and at most {}, not {pays:?}", Pays::MOST)));
            }
        }
        // Each quest with the file it was written in.
        let written: Vec<(QuestDef, String)> = files.into_iter().flat_map(|f| f.quests.into_iter().map(move |q| (q, f.source.clone()))).collect();
        // One book or several files, a quest is written once: a second of a name, in the
        // same file or another (another package's too, so a mod cannot replace a quest by
        // writing its name), is refused rather than shown twice.
        let mut first = FxHashMap::default();
        for (quest, source) in &written {
            if let Some(earlier) = first.insert(quest.name.as_str(), source.as_str()) {
                return Err(RegistryError(format!("quest {} is written in {earlier} and again in {source}", quest.name)));
            }
        }
        for (quest, source) in &written {
            if quest.tasks.is_empty() {
                return Err(RegistryError(format!("{source}: quest {} has no task", quest.name)));
            }
            // A task is its parts, all to be done; one with none would be done at once.
            if quest.tasks.iter().any(Vec::is_empty) {
                return Err(RegistryError(format!("{source}: quest {} has a task with no part", quest.name)));
            }
            for name in quest.after.iter().flat_map(|a| a.split('|')) {
                if !first.contains_key(name) {
                    return Err(RegistryError(format!("{source}: quest {} comes after `{name}`, which does not exist", quest.name)));
                }
            }
            if let Some(name) = quest.then.iter().find(|name| !first.contains_key(name.as_str())) {
                return Err(RegistryError(format!("{source}: quest {} is followed by `{name}` on screen, which does not exist", quest.name)));
            }
            // A rite opens a later age, and only one quest is an age's rite.
            if let Some(age) = &quest.opens {
                if *age == quest.age {
                    return Err(RegistryError(format!("quest {} opens its own age `{age}`", quest.name)));
                }
                if let Some(other) = written.iter().map(|(q, _)| q).find(|q| q.name != quest.name && q.opens.as_ref() == Some(age)) {
                    return Err(RegistryError(format!("quests {} and {} both open the age `{age}`", quest.name, other.name)));
                }
            }
            // Counts of an age's quests name an age the book has, and ask no more than it holds.
            for goal in quest.tasks.iter().flatten() {
                let (age, want, capstones) = match goal {
                    Goal::QuestsDone(age, n) => (age, *n, false),
                    Goal::Capstones(age, n) => (age, *n, true),
                    _ => continue,
                };
                let held = written.iter().map(|(q, _)| q).filter(|q| q.age == *age && q.name != quest.name && (!capstones || q.capstone)).count() as u32;
                if !written.iter().map(|(q, _)| q).any(|q| q.age == *age) {
                    return Err(RegistryError(format!("quest {} counts quests of the age `{age}`, which no quest is in", quest.name)));
                }
                if want == 0 || want > held {
                    let what = if capstones { "capstones" } else { "quests" };
                    return Err(RegistryError(format!("quest {} asks for {want} {what} of the age `{age}`, which has {held} besides it", quest.name)));
                }
            }
        }
        let quests: Vec<QuestDef> = written.into_iter().map(|(q, _)| q).collect();
        if let Some(cycle) = never_open(&quests) {
            return Err(RegistryError(format!("quests {} come after each other, so none of them ever opens", cycle.join(" after "))));
        }
        // A capstone closes its path: it waits, directly or through what it waits on, on
        // every quest of its package, age and branch that is not a side quest or the age's
        // rite. (A mod's quest on the path is the mod's own to close.)
        let package = |q: &QuestDef| q.name.split_once(':').map_or("", |(p, _)| p).to_owned();
        for capstone in quests.iter().filter(|q| q.capstone) {
            let before = waited_on(&quests, capstone);
            let missing: Vec<&str> = quests
                .iter()
                .filter(|q| q.age == capstone.age && q.branch == capstone.branch && package(q) == package(capstone) && q.name != capstone.name && !q.side && q.opens.is_none() && !before.contains(q.name.as_str()))
                .map(|q| q.name.as_str())
                .collect();
            if !missing.is_empty() {
                return Err(RegistryError(format!(
                    "the capstone {} does not wait on {} of its path ({} / {}): put them in its `after` chain, or mark them `side: true`",
                    capstone.name,
                    missing.join(", "),
                    capstone.age,
                    capstone.branch
                )));
            }
        }
        // What a quest's text gives to do while it waits is there to do then: not done
        // before it (one it waits on), open while it is (each `after` has a choice it waits
        // on), and named in its words.
        for quest in quests.iter().filter(|q| !q.meanwhile.is_empty()) {
            let before = waited_on(&quests, quest);
            for name in &quest.meanwhile {
                let Some(other) = quests.iter().find(|q| &q.name == name) else {
                    return Err(RegistryError(format!("quest {} gives `{name}` to do meanwhile, which does not exist", quest.name)));
                };
                if other.name == quest.name || before.contains(other.name.as_str()) {
                    return Err(RegistryError(format!("quest {} gives {name} to do meanwhile, which is done before it", quest.name)));
                }
                if let Some(after) = other.after.iter().find(|a| !a.split('|').any(|a| before.contains(a))) {
                    return Err(RegistryError(format!("quest {} gives {name} to do meanwhile, which waits on {after}: it is not open while {} is", quest.name, quest.name)));
                }
                if !quest.why.split('(').skip(1).filter_map(|rest| rest.split_once(')')).any(|(inside, _)| inside.contains(other.title.as_str())) {
                    return Err(RegistryError(format!("quest {} gives {name} to do meanwhile, yet its words do not name it: put ({}) in its `why`", quest.name, other.title)));
                }
            }
        }
        // Every quest of an age a rite opens follows that rite on every route: one done
        // shows the age reached (`behind`), so none may be finished before it.
        for rite in quests.iter().filter(|q| q.opens.is_some()) {
            let age = rite.opens.as_deref().unwrap_or_default();
            if let Some(quest) = quests.iter().find(|q| q.age == age && !follows(&quests, q, &rite.name, 64)) {
                return Err(RegistryError(format!("quest {} is of the age `{age}`, yet a way to it skips its rite {}: one `after` must be the rite or follow it", quest.name, rite.name)));
            }
        }
        if start_pins.len() > tracker.pins {
            return Err(RegistryError(format!("{pins_from}: {} start pins, but the tracker follows {} ({tracker_from})", start_pins.len(), tracker.pins)));
        }
        if let Some(name) = start_pins.iter().find(|name| !quests.iter().any(|q| &q.name == *name)) {
            return Err(RegistryError(format!("{pins_from}: the start pin `{name}` is not a quest")));
        }
        let mut quests = quests;
        for quest in &mut quests {
            let worth = pays.of(quest);
            for reward in &mut quest.rewards {
                if let Reward::Xp(_, xp) = reward {
                    *xp *= worth;
                }
            }
        }
        Ok(Self { quests, tracker, pays, start_pins, placing: Vec::new() })
    }

    /// The quests a new player's book starts with pinned.
    pub fn start_pins(&self) -> &[String] {
        &self.start_pins
    }

    /// Checks every name the quests' goals and rewards hold (skills, items, tags, fish,
    /// creatures, plants, ores, multiblocks) against the loaded content, and writes each as
    /// the full name it found, so the server looks names up exactly. A name nothing has (a
    /// typo in a mod's quests.ron) is refused with the quest it is in, rather than leaving a
    /// quest that never finishes or a reward that never comes. Journal pages are checked as
    /// the file is read.
    pub fn resolve(&mut self, named: &Named) -> Result<(), RegistryError> {
        let Named { blocks, skills, creatures, fishing, multiblocks, steps, events, lines, prayers, effects, near, stores, trapped, harvests } = *named;
        let block_ids: Vec<BlockId> = blocks.ids().collect();
        let fish_ids: Vec<BlockId> = fishing.iter().map(|c| c.item).collect();
        let names = |ids: &[BlockId]| ids.iter().map(|&id| blocks.def(id).name.as_str()).collect::<Vec<_>>();
        let (block_names, fish_names) = (names(&block_ids), names(&fish_ids));
        let creature_names: Vec<&str> = creatures.iter().map(|(_, c)| c.def.name.as_str()).collect();
        let tameable: Vec<&str> = creatures.iter().filter(|(_, c)| c.def.taming.is_some()).map(|(_, c)| c.def.name.as_str()).collect();
        let multiblock_names: Vec<&str> = multiblocks.iter().map(|m| m.name.as_str()).collect();
        let built_names: Vec<&str> = multiblock_names.iter().copied().chain(steps.iter().map(String::as_str)).collect();
        // What a goal's name may be: one of these, `any` where the goal counts anything, and
        // `tag:TAG` where one of these blocks has the tag.
        struct Kind<'a> {
            what: &'a str,
            names: &'a [&'a str],
            any: bool,
            tagged: &'a [BlockId],
        }
        let item = Kind { what: "item", names: &block_names, any: false, tagged: &block_ids };
        let made = Kind { any: true, ..item };
        let plant = Kind { what: "plant", ..made };
        let rock = Kind { what: "block", ..made };
        let fish = Kind { what: "fish", names: &fish_names, any: true, tagged: &fish_ids };
        let creature = Kind { what: "creature", names: &creature_names, any: true, tagged: &[] };
        let tame = Kind { what: "tameable creature", names: &tameable, ..creature };
        let multiblock = Kind { what: "multiblock", names: &multiblock_names, ..creature };
        let built = Kind { what: "multiblock or ladder step", names: &built_names, ..creature };
        let reward = Kind { tagged: &[], ..item };
        let event_names: Vec<&str> = events.iter().map(String::as_str).collect();
        let prayer_names: Vec<&str> = prayers.iter().map(String::as_str).collect();
        let event = Kind { what: "wandering kind", names: &event_names, ..creature };
        let prayer = Kind { what: "prayer", names: &prayer_names, ..creature };
        let effect_names: Vec<&str> = effects.iter().map(String::as_str).collect();
        let effect = Kind { what: "effect", names: &effect_names, any: false, tagged: &[] };
        let store_names: Vec<&str> = stores.iter().map(String::as_str).collect();
        let store_ids: Vec<BlockId> = store_names.iter().filter_map(|name| blocks.id(name)).collect();
        let store = Kind { what: "store", names: &store_names, any: false, tagged: &store_ids };
        let trapped_names: Vec<&str> = trapped.iter().map(String::as_str).collect();
        let trappable = Kind { what: "creature a trap catches", names: &trapped_names, ..creature };
        for quest in &mut self.quests {
            let namespace = quest.name.split(':').next().unwrap_or("").to_owned();
            let refuse = |what: &str, name: &str| RegistryError(format!("quest {} names the {what} `{name}`, which no package has", quest.name));
            let skill = |name: &mut String| -> Result<(), RegistryError> {
                *name = skills.named(&namespace, name).map(|id| skills.get(id).name.clone()).ok_or_else(|| refuse("skill", name))?;
                Ok(())
            };
            let find = |name: &mut String, kind: &Kind| -> Result<(), RegistryError> {
                if kind.any && name == "any" {
                    return Ok(());
                }
                if let Some(tag) = name.strip_prefix("tag:")
                    && !kind.tagged.is_empty()
                {
                    return if kind.tagged.iter().any(|&id| blocks.def(id).has_tag(tag)) { Ok(()) } else { Err(refuse("tag", tag)) };
                }
                *name = full_name(kind.names, &namespace, name).ok_or_else(|| refuse(kind.what, name))?;
                Ok(())
            };
            for goal in quest.tasks.iter_mut().flatten() {
                match goal {
                    Goal::Level(name, _) => skill(name)?,
                    Goal::Have(name, _) => find(name, &item)?,
                    Goal::Craft(name, _) | Goal::Cook(name, _) => find(name, &made)?,
                    Goal::Pick(name, _) => find(name, &plant)?,
                    Goal::Mine(name, _) => find(name, &rock)?,
                    Goal::Catch(name, _) if name == "Kinds" => {}
                    Goal::Catch(name, _) => find(name, &fish)?,
                    Goal::Kill(name, _) | Goal::Lured(name, _) => find(name, &creature)?,
                    Goal::Tame(name, _) => find(name, &tame)?,
                    Goal::Built(name, _) => find(name, &built)?,
                    Goal::Lit(name, _) => find(name, &multiblock)?,
                    Goal::CookAt(name, _, _) => find(name, &made)?,
                    Goal::Thriving(..) => {}
                    Goal::LookUp(name) => find(name, &made)?,
                    Goal::Kinds(page, name, _) => match page {
                        Page::Plants => find(name, &plant)?,
                        Page::Ores => find(name, &rock)?,
                        Page::Fish => find(name, &fish)?,
                        Page::Animals | Page::Monsters => find(name, &creature)?,
                        _ if name == "any" => {}
                        _ => return Err(refuse("kind on that page (only `any` there)", name)),
                    },
                    Goal::Visit(_) | Goal::Discover(..) | Goal::Home | Goal::Dodged(_) | Goal::Blocked(_) => {}
                    Goal::Met(name, _) if name == "Kinds" => {}
                    Goal::Met(name, _) => find(name, &event)?,
                    Goal::Dealt(name, line, _) => {
                        find(name, &event)?;
                        if !lines.contains(&format!("{name}/{line}")) {
                            return Err(refuse(&format!("line of {name}"), line));
                        }
                    }
                    Goal::Prayed(name, _) => find(name, &prayer)?,
                    Goal::Offered(name, _) => find(name, &made)?,
                    Goal::Opened(name, _) => find(name, &rock)?,
                    Goal::Fertilised(name, _) => find(name, &made)?,
                    Goal::Ate(name, _) => find(name, &made)?,
                    Goal::Felt(name) => find(name, &effect)?,
                    Goal::Laid(name, _) | Goal::PutAway(name, _) => find(name, &made)?,
                    Goal::Mended(name, _) => find(name, &made)?,
                    Goal::Watering(name, _) | Goal::Placed(name, _) => find(name, &made)?,
                    Goal::Stocked(name, kept, _) => {
                        find(name, &made)?;
                        find(kept, &store)?;
                    }
                    Goal::CraftNear(name, tag, _) => {
                        find(name, &made)?;
                        if !near.iter().any(|t| t == tag) {
                            return Err(refuse("tag no recipe is made near", tag));
                        }
                    }
                    Goal::Trapped(name, _) => find(name, &trappable)?,
                    // Ages are checked as the registry is made (`new`).
                    Goal::QuestsDone(..) | Goal::Capstones(..) => {}
                }
            }
            for given in &mut quest.rewards {
                match given {
                    Reward::Xp(name, _) => skill(name)?,
                    Reward::Item(name, _) => find(name, &reward)?,
                }
            }
        }
        self.placing = self
            .quests
            .iter()
            .flat_map(|q| q.tasks.iter().flatten().filter_map(move |goal| if let Goal::Placed(want, _) = goal { Some((q.name.clone(), want.clone())) } else { None }))
            .collect();
        self.rewards_skip_no_lesson(blocks, harvests)
    }

    /// A reward is a gift, never the lesson: refuses rewards that alone hold another quest's
    /// `Have` goal while that quest may still be open when they are paid, so a quest that asks
    /// the player to gather or make a stack is never finished by a gift (the_potter's firewood
    /// under a clamp, Oct 20). What a giver pays of every item the goal takes is added up. A
    /// quest whose `after` makes it done first is passed, and so is one of an earlier age,
    /// whose lesson is learnt by the time a later age pays, and a task that also asks to pick,
    /// mine, make or catch the item (or a block that gives it), which still teaches it. An age
    /// is earlier than another when a quest of the other comes after one of it. A package
    /// answers for its own book: a mod's quest asking for sticks is not refused for a base
    /// reward of them.
    fn rewards_skip_no_lesson(&self, blocks: &BlockRegistry, harvests: &[(BlockId, BlockId)]) -> Result<(), RegistryError> {
        let firsts: FxHashMap<&str, rustc_hash::FxHashSet<&str>> = self.quests.iter().map(|q| (q.name.as_str(), self.done_before(q))).collect();
        let mut earlier: rustc_hash::FxHashSet<(&str, &str)> = rustc_hash::FxHashSet::default();
        for quest in &self.quests {
            for before in firsts[quest.name.as_str()].iter().filter_map(|name| self.get(name)) {
                if before.age != quest.age {
                    earlier.insert((before.age.as_str(), quest.age.as_str()));
                }
            }
        }
        if let Some((a, b)) = earlier.iter().find(|(a, b)| earlier.contains(&(*b, *a))) {
            return Err(RegistryError(format!("the {a} and {b} ages each have a quest that comes after one of the other's: an age's quests come after its own or an earlier age's")));
        }
        let package = |quest: &QuestDef| quest.name.split(':').next().unwrap_or("").to_owned();
        let holds = |want: &str, item: &str| match want.strip_prefix("tag:") {
            Some(tag) => blocks.item_named(item).is_some_and(|id| blocks.def(id).has_tag(tag)),
            None => want == item,
        };
        // The goals that have the player pick, mine, make (at a station too) or catch the item,
        // which teach it as a stack in hand does not; a block picked or mined teaches what it
        // drops too, and one picked what its harvest gives (a ripe crop's grain, a wild plant's
        // forage).
        fn teaches(goal: &Goal) -> Option<&str> {
            match goal {
                Goal::Pick(w, _) | Goal::Mine(w, _) | Goal::Craft(w, _) | Goal::CraftNear(w, _, _) | Goal::Cook(w, _) | Goal::CookAt(w, _, _) | Goal::Catch(w, _) => Some(w),
                _ => None,
            }
        }
        let dropped = |goal: &Goal, want: &str, item: &str| {
            let picked = matches!(goal, Goal::Pick(..));
            let gives = |b: BlockId, item: BlockId| blocks.info(b).drops == item || (picked && harvests.contains(&(b, item)));
            matches!(goal, Goal::Pick(..) | Goal::Mine(..))
                && blocks.item_named(item).is_some_and(|item| match want.strip_prefix("tag:") {
                    Some(tag) => blocks.tagged(tag).any(|b| gives(b, item)),
                    None => blocks.item_named(want).is_some_and(|b| gives(b, item)),
                })
        };
        for giver in &self.quests {
            let first = &firsts[giver.name.as_str()];
            let mut given: Vec<(&str, u32)> = Vec::new();
            for reward in &giver.rewards {
                if let Reward::Item(item, count) = reward {
                    match given.iter_mut().find(|(i, _)| i == item) {
                        Some((_, total)) => *total += u32::from(*count),
                        None => given.push((item, u32::from(*count))),
                    }
                }
            }
            let open = self.quests.iter().filter(|q| q.name != giver.name && package(q) == package(giver) && !first.contains(q.name.as_str()) && !earlier.contains(&(q.age.as_str(), giver.age.as_str())));
            for quest in open {
                for task in &quest.tasks {
                    for goal in task {
                        let Goal::Have(want, need) = goal else { continue };
                        let paid: Vec<&(&str, u32)> = given.iter().filter(|(item, _)| holds(want, item)).collect();
                        if paid.iter().map(|(_, n)| n).sum::<u32>() < *need {
                            continue;
                        }
                        // Taught when another goal of the task has the player make or gather
                        // items the stack takes, not only the one given: a goal on a tag teaches
                        // only when every item it names is taken (or drops one that is), so one
                        // plate made never teaches a stack of storage.
                        let takes: Vec<&str> = match want.strip_prefix("tag:") {
                            Some(tag) => blocks.tagged(tag).map(|id| blocks.def(id).name.as_str()).collect(),
                            None => vec![want.as_str()],
                        };
                        let taught = task.iter().any(|g| {
                            teaches(g).is_some_and(|w| {
                                let names: Vec<&str> = match w.strip_prefix("tag:") {
                                    Some(tag) => blocks.tagged(tag).map(|id| blocks.def(id).name.as_str()).collect(),
                                    None => vec![w],
                                };
                                w == want
                                    || (!names.is_empty()
                                        && names.iter().all(|n| holds(want, n) || paid.iter().map(|(item, _)| *item).chain(takes.iter().copied()).any(|item| dropped(g, n, item))))
                            })
                        });
                        if !taught {
                            let gifts = paid.iter().map(|(item, n)| format!("{n} {item}")).collect::<Vec<_>>().join(" and ");
                            return Err(RegistryError(format!(
                                "quest {} gives {gifts}, which alone holds {}'s Have({want}, {need}) while that quest may still be open: give fewer, or put it after {}",
                                giver.name, quest.name, quest.name
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// The quests surely done before `quest` opens: those its `after` names, and theirs; of
    /// `"a|b"`, only what both ways have done first.
    fn done_before<'a>(&'a self, quest: &'a QuestDef) -> rustc_hash::FxHashSet<&'a str> {
        fn walk<'a>(quests: &'a QuestRegistry, quest: &'a QuestDef, seen: &mut Vec<&'a str>) -> rustc_hash::FxHashSet<&'a str> {
            let mut done = rustc_hash::FxHashSet::default();
            if seen.contains(&quest.name.as_str()) {
                return done;
            }
            seen.push(&quest.name);
            for after in &quest.after {
                let ways = after.split('|').filter_map(|name| quests.get(name)).map(|q| {
                    let mut first = walk(quests, q, seen);
                    first.insert(q.name.as_str());
                    first
                });
                if let Some(both) = ways.reduce(|a, b| a.intersection(&b).copied().collect()) {
                    done.extend(both);
                }
            }
            seen.pop();
            done
        }
        walk(self, quest, &mut Vec::new())
    }

    /// How the interface follows pinned quests.
    pub fn tracker(&self) -> Tracker {
        self.tracker
    }

    /// What the quests' experience rewards are worth, as already applied to them.
    pub fn pays(&self) -> Pays {
        self.pays
    }

    pub fn iter(&self) -> impl Iterator<Item = &QuestDef> {
        self.quests.iter()
    }

    pub fn get(&self, name: &str) -> Option<&QuestDef> {
        self.quests.iter().find(|q| q.name == name)
    }

    /// Whether a quest not yet `done` counts this block (by full name) set down with a
    /// `Placed`: it, `any`, or a tag it has (`has_tag(tag)`).
    pub fn places(&self, name: &str, has_tag: &dyn Fn(&str) -> bool, done: &dyn Fn(&str) -> bool) -> bool {
        self.placing
            .iter()
            .any(|(quest, want)| !done(quest) && (want == "any" || want == name || want.strip_prefix("tag:").is_some_and(has_tag)))
    }

    /// Whether `age` is open to a player with these quests `done`: no rite opens it (the
    /// first age), or its rite is done.
    pub fn opened(&self, age: &str, done: &dyn Fn(&str) -> bool) -> bool {
        self.rite(age).is_none_or(|rite| done(&rite.name))
    }

    /// Whether `quest` is a rite a player is already past: one of the age it opens is done.
    /// Every quest of that age comes after the rite, so only a save from before rites (or
    /// `/quest`) holds one; such a player keeps the age they had reached.
    pub fn behind(&self, quest: &QuestDef, done: &dyn Fn(&str) -> bool) -> bool {
        quest.opens.as_ref().is_some_and(|age| self.quests.iter().any(|q| q.age == *age && done(&q.name)))
    }

    /// The quest that opens `age`, if one does.
    pub fn rite(&self, age: &str) -> Option<&QuestDef> {
        self.quests.iter().find(|q| q.opens.as_deref() == Some(age))
    }

    /// How far a goal has got, out of what it asks: as `Progress::goal`, and the counts of
    /// an age's quests `done`.
    pub fn measure(&self, goal: &Goal, progress: &Progress, done: &dyn Fn(&str) -> bool) -> (u32, u32) {
        let count = |age: &str, capstones: bool| self.quests.iter().filter(|q| q.age == age && (!capstones || q.capstone) && done(&q.name)).count() as u32;
        match goal {
            Goal::QuestsDone(age, n) => (count(age, false), *n),
            Goal::Capstones(age, n) => (count(age, true), *n),
            _ => progress.goal(goal),
        }
    }

    /// Whether every goal of a task holds.
    pub fn task_done(&self, task: &Task, progress: &Progress, done: &dyn Fn(&str) -> bool) -> bool {
        task.iter().all(|goal| {
            let (have, need) = self.measure(goal, progress, done);
            have >= need
        })
    }

    /// Whether a quest's earlier quests are done.
    pub fn open(&self, quest: &QuestDef, done: &dyn Fn(&str) -> bool) -> bool {
        quest.after.iter().all(|after| after.split('|').any(done))
    }

    /// Quests newly finished: open, not done, with a task that holds. Finishing one can
    /// open another that is already done, so this repeats until nothing changes.
    pub fn newly_done(&self, done: &[String], progress: &Progress) -> Vec<String> {
        let mut finished: Vec<String> = Vec::new();
        loop {
            let is_done = |name: &str| done.iter().chain(&finished).any(|d| d == name);
            let next: Vec<String> = self
                .quests
                .iter()
                .filter(|q| !is_done(&q.name) && self.open(q, &is_done) && (self.behind(q, &is_done) || q.tasks.iter().any(|t| self.task_done(t, progress, &is_done))))
                .map(|q| q.name.clone())
                .collect();
            if next.is_empty() {
                return finished;
            }
            finished.extend(next);
        }
    }

    /// Every quest's state for the client.
    pub fn states(&self, done: &[String], claimed: &[String], progress: &Progress) -> Vec<QuestState> {
        let is_done = |name: &str| done.iter().any(|d| d == name);
        self.quests
            .iter()
            .map(|q| QuestState {
                name: q.name.clone(),
                done: done.contains(&q.name),
                claimed: claimed.contains(&q.name),
                tasks: q.tasks.iter().map(|t| t.iter().map(|g| self.measure(g, progress, &is_done)).collect()).collect(),
            })
            .collect()
    }
}

/// What quests' names are checked against (`QuestRegistry::resolve`).
#[derive(Clone, Copy)]
pub struct Named<'a> {
    pub blocks: &'a BlockRegistry,
    pub skills: &'a SkillRegistry,
    pub creatures: &'a CreatureRegistry,
    pub fishing: &'a FishingRegistry,
    pub multiblocks: &'a MultiblockRegistry,
    /// The announced steps of effect ladders (`base:home_snug`), which `Built` may name too.
    pub steps: &'a [String],
    /// The wandering kinds' full names, which `Met` names.
    pub events: &'a [String],
    /// Each wandering kind's lines, `kind/line` by full kind name, which `Dealt` names.
    pub lines: &'a [String],
    /// The prayers' full names, which `Prayed` names.
    pub prayers: &'a [String],
    /// The effects' full names, which `Felt` names.
    pub effects: &'a [String],
    /// What picking a block gives besides its drops, as (block, item): a ripe crop's harvest
    /// and a wild plant's forage, which a `Pick` goal teaches.
    pub harvests: &'a [(BlockId, BlockId)],
    /// The tags recipes are made `near`, which `CraftNear` names.
    pub near: &'a [String],
    /// The store blocks' full names, which `Stocked` names.
    pub stores: &'a [String],
    /// The creatures some trap catches, which `Trapped` names.
    pub trapped: &'a [String],
}

/// The one of `names` a quest in package `namespace` means by `name`: a full name as
/// written, else the package's own of that name, else the one of that name in any package
/// (two packages' are refused rather than guessed between).
/// Whether every route to `quest` passes through `rite`: one with no `after` (a start)
/// does not. Every `after` is needed, so one that is the rite or follows it is enough; of
/// an `a|b`, either may be the way, so both must. Past `depth` steps it is taken not to.
fn follows(quests: &[QuestDef], quest: &QuestDef, rite: &str, depth: u32) -> bool {
    depth > 0
        && quest.after.iter().any(|group| group.split('|').all(|name| name == rite || quests.iter().find(|q| q.name == name).is_some_and(|q| follows(quests, q, rite, depth - 1))))
}

fn full_name(names: &[&str], namespace: &str, name: &str) -> Option<String> {
    if name.contains(':') {
        return names.contains(&name).then(|| name.to_owned());
    }
    let own = format!("{namespace}:{name}");
    if names.contains(&own.as_str()) {
        return Some(own);
    }
    let mut named = names.iter().filter(|full| full.rsplit(':').next() == Some(name));
    match (named.next(), named.next()) {
        (Some(only), None) => Some((*only).to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooking_station_and_lighting_goals_reject_legacy_broad_tallies() {
        let journal = Journal::default();
        let tallies = FxHashMap::from_iter([
            ("cooked:base:cooked_rabbit".into(), 4),
            ("cooked_at:oven:base:cooked_rabbit".into(), 2),
            ("cooked_at:campfire:base:charcoal".into(), 16),
            ("built:base:crucible_kiln".into(), 1),
        ]);
        let level = |_: &str| 1;
        let carried = |_: &str| 0;
        let has_tag = |name: &str, tag: &str| name == "base:cooked_rabbit" && tag == "edible";
        let drops = |_: &str| None;
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &|_| 0, home: false };
        assert_eq!(progress.goal(&Goal::CookAt("tag:edible".into(), "campfire".into(), 1)), (0, 1));
        assert_eq!(progress.goal(&Goal::CookAt("tag:edible".into(), "oven".into(), 2)), (2, 2));
        assert_eq!(progress.goal(&Goal::Lit("crucible_kiln".into(), 1)), (0, 1));
        assert_eq!(progress.goal(&Goal::Built("crucible_kiln".into(), 1)), (1, 1));
    }

    #[test]
    fn thriving_counts_the_animals_kept_now_at_that_condition() {
        let (journal, tallies) = (Journal::default(), FxHashMap::default());
        let level = |_: &str| 1;
        let carried = |_: &str| 0;
        let has_tag = |_: &str, _: &str| false;
        let drops = |_: &str| None;
        // Three animals at 60, 80 and 90 percent.
        let thriving = |percent: u8| [60u8, 80, 90].iter().filter(|&&c| c >= percent).count() as u32;
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &thriving, home: false };
        assert_eq!(progress.goal(&Goal::Thriving(4, 75)), (2, 4));
        assert_eq!(progress.goal(&Goal::Thriving(2, 75)), (2, 2));
        assert_eq!(progress.goal(&Goal::Thriving(3, 50)), (3, 3));
    }

    #[test]
    fn kinds_counts_different_entries_done_at_least_once_not_only_seen() {
        let rules = crate::journal::JournalRules::default();
        let mut journal = Journal::default();
        for (name, times) in [("base:poppy", 3), ("base:dandelion", 1), ("base:blueberry_bush", 1), ("base:fern", 0)] {
            journal.record(&rules, Page::Plants, name, times, 0);
        }
        journal.record(&rules, Page::Animals, "base:rabbit", 2, 0);
        let tallies = FxHashMap::default();
        let (level, carried, drops, thriving) = (|_: &str| 1, |_: &str| 0, |_: &str| None, |_: u8| 0);
        let has_tag = |name: &str, tag: &str| tag == "flower" && (name.ends_with("poppy") || name.ends_with("dandelion"));
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &thriving, home: false };
        assert_eq!(progress.goal(&Goal::Kinds(Page::Plants, "any".into(), 5)), (3, 5), "three picked; the fern was only seen, and a rabbit is no plant");
        assert_eq!(progress.goal(&Goal::Kinds(Page::Plants, "tag:flower".into(), 2)), (2, 2));
        assert_eq!(progress.goal(&Goal::Pick("any".into(), 5)), (5, 5), "a count of picks is not a count of kinds");
    }

    /// An age's rite counts the age's quests done, capstones among them, and finishes in
    /// the same check as the quests that bring it there; done, it opens the age it names.
    #[test]
    fn a_rite_counts_its_ages_quests_and_opens_the_next() {
        let source = r#"(quests: [
            (name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]]),
            (name: "b", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]], after: ["a"], capstone: true),
            (name: "c", age: "nomad", branch: "fishing", title: "", why: "", tasks: [[Visit(9)]], capstone: true),
            (name: "rite", age: "nomad", branch: "main", title: "", why: "", tasks: [[QuestsDone("nomad", 2), Capstones("nomad", 1)]], opens: "farm"),
            (name: "later", age: "farm", branch: "main", title: "", why: "", tasks: [[Home]], after: ["rite"]),
        ])"#;
        let quests = QuestRegistry::new(vec![QuestRegistry::read("t", source).unwrap()]).unwrap();
        let (journal, tallies) = (Journal::default(), FxHashMap::default());
        let (level, carried, drops, thriving) = (|_: &str| 1, |_: &str| 0, |_: &str| None, |_: u8| 0);
        let has_tag = |_: &str, _: &str| false;
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &thriving, home: true };
        // Home holds: a, then b (a capstone), then the rite with two done, then what follows.
        let done = quests.newly_done(&[], &progress);
        assert_eq!(done, ["t:a", "t:b", "t:rite", "t:later"].map(String::from), "one check, in order");
        let states = quests.states(&["t:a".to_owned()], &[], &progress);
        let rite = states.iter().find(|s| s.name == "t:rite").unwrap();
        assert_eq!(rite.tasks, [vec![(1, 2), (0, 1)]], "a counts, and is no capstone");
        let is = |names: &'static [&'static str]| move |q: &str| names.contains(&q);
        assert!(quests.opened("nomad", &is(&[])), "an age no quest opens is open from the start");
        assert!(!quests.opened("farm", &is(&["t:a", "t:b"])));
        assert!(quests.opened("farm", &is(&["t:rite"])));
        assert_eq!(quests.rite("farm").map(|q| q.name.as_str()), Some("t:rite"));
    }

    /// A save from before rites, already into the Farm age, gets its rite on the first
    /// check; a new player at the same place in the Nomad age does not.
    #[test]
    fn a_save_already_in_the_next_age_is_past_its_rite() {
        let source = r#"(quests: [
            (name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: [[Visit(9)]], side: true),
            (name: "hearth", age: "nomad", branch: "main", title: "", why: "", tasks: [[Visit(9)]], capstone: true),
            (name: "rite", age: "nomad", branch: "main", title: "", why: "", tasks: [[QuestsDone("nomad", 2), Capstones("nomad", 1)]], after: ["hearth"], opens: "farm"),
            (name: "later", age: "farm", branch: "main", title: "", why: "", tasks: [[Visit(9)]], after: ["rite"]),
        ])"#;
        let quests = QuestRegistry::new(vec![QuestRegistry::read("t", source).unwrap()]).unwrap();
        let (journal, tallies) = (Journal::default(), FxHashMap::default());
        let (level, carried, drops, thriving) = (|_: &str| 1, |_: &str| 0, |_: &str| None, |_: u8| 0);
        let has_tag = |_: &str, _: &str| false;
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &thriving, home: false };
        let old = ["t:hearth", "t:later"].map(String::from);
        assert_eq!(quests.newly_done(&old, &progress), ["t:rite"], "the old save keeps its age");
        assert!(quests.newly_done(&["t:hearth".to_owned()], &progress).is_empty(), "a new player at the hearth has the rite to do");
    }

    /// Each way to a quest of the age a rite opens goes through the rite: a start does not,
    /// nor an either-or with one way round it; a second need beside the rite is fine.
    #[test]
    fn every_way_into_an_age_goes_through_its_rite() {
        let load = |later: &str| {
            let source = format!(
                r#"(quests: [
                (name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]], capstone: true),
                (name: "rite", age: "nomad", branch: "main", title: "", why: "", tasks: [[QuestsDone("nomad", 1)]], after: ["a"], opens: "farm"),
                (name: "b", age: "farm", branch: "main", title: "", why: "", tasks: [[Home]], after: ["rite"]),
                (name: "later", age: "farm", branch: "main", title: "", why: "", tasks: [[Home]], {later}),
            ])"#
            );
            QuestRegistry::new(vec![QuestRegistry::read("t", &source).unwrap()]).err().map(|e| e.0)
        };
        assert_eq!(load(r#"after: ["b"]"#), None, "through a quest that follows it");
        assert_eq!(load(r#"after: ["rite", "a"]"#), None, "the rite and a Nomad quest both needed");
        assert_eq!(load(r#"after: ["b|rite"]"#), None);
        assert!(load("after: []").unwrap().contains("t:later"), "a start skips it");
        assert!(load(r#"after: ["a"]"#).unwrap().contains("t:later"));
        assert!(load(r#"after: ["b|a"]"#).unwrap().contains("skips its rite t:rite"), "one way of an either-or skips it");
    }

    #[test]
    fn rites_are_one_to_an_age_and_count_only_what_the_age_holds() {
        let load = |extra: &str| {
            let source = format!(r#"(quests: [(name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]], capstone: true), {extra}])"#);
            QuestRegistry::new(vec![QuestRegistry::read("t", &source).unwrap()]).err().map(|e| e.0)
        };
        let rite = |name: &str, tasks: &str, opens: &str| format!(r#"(name: "{name}", age: "nomad", branch: "main", title: "", why: "", tasks: [[{tasks}]], opens: "{opens}")"#);
        assert_eq!(load(&rite("r", r#"QuestsDone("nomad", 1), Capstones("nomad", 1)"#, "farm")), None);
        assert!(load(&rite("r", r#"QuestsDone("nomad", 2)"#, "farm")).unwrap().contains("has 1 besides it"), "the rite does not count itself");
        assert!(load(&rite("r", r#"Capstones("farm", 1)"#, "farm")).unwrap().contains("no quest is in"));
        assert!(load(&rite("r", r#"QuestsDone("nomad", 0)"#, "farm")).is_some(), "a count of none");
        assert!(load(&rite("r", "Home", "nomad")).unwrap().contains("its own age"));
        let both = format!("{}, {}", rite("r", "Home", "farm"), rite("s", "Home", "farm"));
        assert!(load(&both).unwrap().contains("both open"));
    }

    #[test]
    fn reward_items_keep_their_short_names_for_the_load_check_to_resolve() {
        let source = r#"(quests: [(name: "a", age: "nomad", branch: "main", title: "A", why: "", tasks: [[Home]], rewards: [Xp("cooking", 1.0), Item("torch", 4), Item("core:coin", 1)])])"#;
        let file = QuestRegistry::read("t", source).unwrap();
        assert_eq!(file.quests[0].rewards, vec![Reward::Xp("cooking".into(), 1.0), Reward::Item("torch".into(), 4), Reward::Item("core:coin".into(), 1)]);
    }

    #[test]
    fn start_pins_are_qualified_and_must_be_quests_within_the_tracker() {
        let load = |source: &str| QuestRegistry::new(vec![QuestRegistry::read("t", source).unwrap()]);
        let quest = r#"(name: "a", age: "nomad", branch: "main", title: "A", why: "", tasks: [[Home]])"#;
        let ok = load(&format!("(quests: [{quest}], tracker: (start_pins: [\"a\"]))")).unwrap();
        assert_eq!(ok.start_pins(), ["t:a".to_owned()]);
        assert!(load(&format!("(quests: [{quest}], tracker: (start_pins: [\"missing\"]))")).is_err());
        assert!(load(&format!("(quests: [{quest}], tracker: (pins: 1, start_pins: [\"a\", \"a\"]))")).is_err());
    }

    /// A book may be split over `quests.ron` and `quests_<topic>.ron` files: a quest in a
    /// later file may follow one in an earlier, the book reads in file order, and a quest
    /// written in two files is refused rather than shown twice.
    #[test]
    fn quests_split_over_files_join_in_order_and_are_written_once() {
        let first = r#"(quests: [(name: "a", age: "nomad", branch: "main", title: "A", why: "", tasks: [[Home]])])"#;
        let topic = r#"(quests: [(name: "b", age: "nomad", branch: "main", title: "B", why: "", tasks: [[Home]], after: ["a"])])"#;
        let read = |file: &str, source: &str| QuestRegistry::read_named("t", file, source).unwrap();
        let book = QuestRegistry::new(vec![read("quests.ron", first), read("quests_nomad.ron", topic)]).unwrap();
        assert_eq!(book.iter().map(|q| q.name.as_str()).collect::<Vec<_>>(), ["t:a", "t:b"]);
        assert_eq!(book.get("t:b").unwrap().after, ["t:a"]);

        let again = r#"(quests: [(name: "a", age: "farm", branch: "main", title: "A Again", why: "", tasks: [[Home]])])"#;
        let twice = QuestRegistry::new(vec![read("quests.ron", first), read("quests_farm.ron", again)]).err().expect("a quest written in two files is refused");
        assert!(twice.0.contains("t:a is written in t/quests.ron and again in t/quests_farm.ron"), "{}", twice.0);
        let one_file = format!("(quests: [{0}, {0}])", r#"(name: "a", age: "nomad", branch: "main", title: "A", why: "", tasks: [[Home]])"#);
        let twice = QuestRegistry::new(vec![read("quests.ron", &one_file)]).err().expect("and so is one written twice in one file");
        assert!(twice.0.contains("in t/quests.ron and again in t/quests.ron"), "{}", twice.0);
        // Another package's quest of the same full name does not replace it: refused too.
        let theirs = r#"(quests: [(name: "t:a", age: "nomad", branch: "main", title: "Mine Now", why: "", tasks: [[Home]])])"#;
        let replaced = QuestRegistry::new(vec![read("quests.ron", first), QuestRegistry::read_named("zz", "quests.ron", theirs).unwrap()]).err().expect("a mod writing a base quest's name is refused");
        assert!(replaced.0.contains("t:a is written in t/quests.ron and again in zz/quests.ron"), "{}", replaced.0);
        // The other checks name the file the quest is in.
        let lost = r#"(quests: [(name: "c", age: "nomad", branch: "main", title: "C", why: "", tasks: [[Home]], after: ["nowhere"])])"#;
        let lost = QuestRegistry::new(vec![read("quests.ron", first), read("quests_c.ron", lost)]).err().expect("an `after` that names no quest");
        assert!(lost.0.starts_with("t/quests_c.ron: quest t:c comes after `t:nowhere`"), "{}", lost.0);

        let broken = QuestRegistry::read_named("t", "quests_farm.ron", "(quests: [").err().expect("a broken file is refused");
        assert!(broken.0.starts_with("t/quests_farm.ron:"), "the error names its file: {}", broken.0);
    }

    const QUESTS: &str = r#"(quests: [
        (name: "fire", age: "nomad", branch: "main", title: "First Night", why: "", tasks: [[Cook("any", 1)]], rewards: [Xp("cooking", 93.0), Item("torch", 4)]),
        (name: "tools", age: "nomad", branch: "main", title: "Stone in Hand", why: "", tasks: [[Craft("stone_pickaxe", 1), Craft("stone_axe", 1)]]),
        (name: "settle", age: "nomad", branch: "main", title: "Where to Settle", why: "", tasks: [[Visit(3)]], after: ["tools"]),
        (name: "hearth", age: "nomad", branch: "main", title: "Homestead Hearth", why: "", tasks: [[Home]], after: ["settle|fire"]),
        (name: "fish", age: "nomad", branch: "fishing", title: "Bare Hands", why: "", tasks: [[Catch("any", 5)], [Level("fishing", 10)]]),
    ])"#;

    fn registry() -> QuestRegistry {
        QuestRegistry::new(vec![QuestRegistry::read("base", QUESTS).unwrap()]).unwrap()
    }

    #[test]
    fn quests_finish_from_what_was_already_done_and_open_what_follows() {
        let quests = registry();
        let rules = crate::journal::JournalRules::default();
        let mut journal = Journal::default();
        for biome in ["base:forest", "base:plains", "base:bog"] {
            journal.record(&rules, Page::Biomes, biome, 0, 1);
        }
        journal.record(&rules, Page::Fish, "base:raw_trout", 3, 2);
        let mut tallies = FxHashMap::default();
        tallies.insert("crafted:base:stone_pickaxe".to_owned(), 1);
        tallies.insert("crafted:base:stone_axe".to_owned(), 2);
        let level = |_: &str| 1u8;
        let carried = |_: &str| 0u32;
        let has_tag = |_: &str, _: &str| false;
        let drops = |_: &str| None;
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &|_| 0, home: true };
        // The tools were made before the quest was ever seen; the biomes visited too. With
        // a home already, the hearth follows the same moment.
        let done = quests.newly_done(&[], &progress);
        assert_eq!(done, ["base:tools", "base:settle", "base:hearth"]);
        let states = quests.states(&done, &done, &progress);
        // Done is not claimed: the states say which of the finished still wait.
        let waiting = quests.states(&done, &["base:tools".to_owned()], &progress);
        assert_eq!(waiting.iter().filter(|s| s.done && !s.claimed).map(|s| s.name.as_str()).collect::<Vec<_>>(), ["base:settle", "base:hearth"]);
        assert!(states.iter().filter(|s| s.done).all(|s| s.claimed));
        let fish = states.iter().find(|s| s.name == "base:fish").unwrap();
        assert_eq!((fish.done, fish.tasks.clone()), (false, vec![vec![(3, 5)], vec![(1, 10)]]));
        // Two more trout finish it.
        journal.record(&rules, Page::Fish, "base:raw_trout", 2, 3);
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &|_| 0, home: true };
        assert_eq!(quests.newly_done(&done, &progress), ["base:fish"]);
    }

    /// Dealings with wanderers count by kind or all together, and `Kinds` counts the kinds
    /// dealt with at least once; prayers and offerings count by name, offerings by tag too;
    /// opened chests count by chest or all together; food eaten by name or tag; an effect
    /// felt counts once, however often.
    #[test]
    fn wanderers_prayers_and_offerings_count_from_their_tallies() {
        let journal = Journal::default();
        let mut tallies = FxHashMap::default();
        for (key, n) in [("met:base:pedlar", 2), ("met:base:smith", 1), ("met:base:hermit", 0), ("prayed:base:bark_skin", 3), ("offered:base:bone", 4), ("crafted:base:bone", 9), ("opened:base:nomad_treasure_chest", 2), ("ate:base:honey", 3), ("felt:base:smoky", 5), ("fertilised:base:compost", 5), ("laid:base:oak_planks", 2), ("lured:base:rabbit", 2), ("watering:base:well", 1), ("placed:base:hide_window", 2), ("stocked:base:feed_trough:base:wheat", 8), ("stocked:base:oak_crate_stack:base:oak_planks", 20), ("stocked:base:barrel:base:oak_planks", 12), ("put_away:base:oak_planks", 20), ("crafted_near:chopping_block:base:oak_planks", 6), ("trapped:base:rabbit", 1), ("mended:base:bone", 2), ("dealt:base:pedlar/swap", 1)] {
            tallies.insert(key.to_owned(), n);
        }
        let level = |_: &str| 1u8;
        let carried = |_: &str| 0u32;
        let has_tag = |name: &str, tag: &str| {
            (name == "base:bone" && tag == "offering") || (name == "base:honey" && tag == "sweet") || (matches!(name, "base:oak_crate_stack" | "base:barrel") && tag == "storage") || (name == "base:oak_planks" && tag == "planks")
        };
        let drops = |_: &str| None;
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &|_| 0, home: false };
        let goal = |goal: Goal| progress.goal(&goal);
        assert_eq!(goal(Goal::Met("base:pedlar".into(), 1)), (2, 1));
        assert_eq!(goal(Goal::Met("pedlar".into(), 3)), (2, 3), "a short name is the kind's own");
        assert_eq!(goal(Goal::Met("any".into(), 4)), (3, 4));
        assert_eq!(goal(Goal::Met("Kinds".into(), 3)), (2, 3), "a kind never dealt with is no kind");
        assert_eq!(goal(Goal::Dealt("base:pedlar".into(), "swap".into(), 1)), (1, 1), "that line only");
        assert_eq!(goal(Goal::Dealt("pedlar".into(), "swap".into(), 1)), (1, 1), "a short name is the kind's own");
        assert_eq!(goal(Goal::Dealt("base:pedlar".into(), "haggle".into(), 1)), (0, 1), "another line of the kind is not this one");
        assert_eq!(goal(Goal::Prayed("base:bark_skin".into(), 1)), (3, 1));
        assert_eq!(goal(Goal::Prayed("base:ember_arm".into(), 1)), (0, 1));
        assert_eq!(goal(Goal::Offered("base:bone".into(), 3)), (4, 3), "only what was offered, not what was made");
        assert_eq!(goal(Goal::Offered("tag:offering".into(), 3)), (4, 3));
        assert_eq!(goal(Goal::Opened("any".into(), 1)), (2, 1), "locked chests opened count by chest or all together");
        assert_eq!(goal(Goal::Opened("base:farm_treasure_chest".into(), 1)), (0, 1));
        assert_eq!(goal(Goal::Fertilised("base:compost".into(), 4)), (5, 4), "crops grown by compost spread");
        assert_eq!(goal(Goal::Fertilised("base:bone".into(), 1)), (0, 1));
        assert_eq!(goal(Goal::Ate("base:honey".into(), 2)), (3, 2));
        assert_eq!(goal(Goal::Ate("tag:sweet".into(), 4)), (3, 4), "food eaten counts by tag");
        assert_eq!(goal(Goal::Ate("base:bone".into(), 1)), (0, 1), "what was made is not what was eaten");
        assert_eq!(goal(Goal::Felt("base:smoky".into())), (1, 1), "felt once is enough");
        assert_eq!(goal(Goal::Laid("any".into(), 3)), (2, 3), "recipes laid from a home's stores");
        assert_eq!(goal(Goal::Placed("base:hide_window".into(), 2)), (2, 2), "blocks set down");
        assert_eq!(goal(Goal::Stocked("base:wheat".into(), "base:feed_trough".into(), 8)), (8, 8), "wheat put in a store");
        assert_eq!(goal(Goal::Stocked("base:bone".into(), "base:feed_trough".into(), 1)), (0, 1), "only the item asked for");
        assert_eq!(goal(Goal::Stocked("tag:planks".into(), "tag:storage".into(), 32)), (32, 32), "into any store with the tag, the crate stack and the barrel together");
        assert_eq!(goal(Goal::Stocked("any".into(), "tag:storage".into(), 40)), (32, 40), "the feed trough is no store of the tag");
        assert_eq!(goal(Goal::Stocked("base:oak_planks".into(), "base:barrel".into(), 12)), (12, 12), "one store kind still counts alone");
        assert_eq!(goal(Goal::PutAway("tag:planks".into(), 32)), (20, 32), "only what was put away, not all that was stocked");
        assert_eq!(goal(Goal::CraftNear("base:oak_planks".into(), "chopping_block".into(), 6)), (6, 6));
        assert_eq!(goal(Goal::CraftNear("base:oak_planks".into(), "oven".into(), 1)), (0, 1), "made near another block");
        assert_eq!(goal(Goal::Trapped("any".into(), 1)), (1, 1), "a catch taken from a trap");
        assert_eq!(goal(Goal::Mended("base:bone".into(), 3)), (2, 3), "mended, not made");
        assert_eq!(goal(Goal::Mended("tag:offering".into(), 1)), (2, 1), "mended counts by tag");
        assert_eq!(goal(Goal::Laid("base:bone".into(), 1)), (0, 1), "what was made is not what was laid");
        assert_eq!(goal(Goal::Lured("any".into(), 1)), (2, 1), "creatures drawn up close by their favourite food");
        assert_eq!(goal(Goal::Lured("base:junglefowl".into(), 1)), (0, 1), "a rabbit lured is no junglefowl");
        assert_eq!(goal(Goal::Watering("base:well".into(), 1)), (1, 1), "a well set by the field");
        assert_eq!(goal(Goal::Watering("base:bone".into(), 1)), (0, 1));
        assert_eq!(goal(Goal::Felt("base:heartwood".into())), (0, 1));
    }

    /// A look-up goal holds from the first time the item was looked up, and a tag or `any`
    /// takes any item that matches.
    #[test]
    fn a_look_up_goal_holds_once_the_item_was_looked_up() {
        let journal = Journal::default();
        let (level, carried, drops) = (|_: &str| 1u8, |_: &str| 0u32, |_: &str| None);
        let has_tag = |name: &str, tag: &str| tag == "tool" && name.ends_with("pickaxe");
        let mut tallies = FxHashMap::default();
        let ask = |tallies: &FxHashMap<String, u32>, goal: &Goal| {
            let progress = Progress { journal: &journal, tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &|_| 0, home: false };
            progress.goal(goal)
        };
        let pickaxe = Goal::LookUp("stone_pickaxe".into());
        assert_eq!(ask(&tallies, &pickaxe), (0, 1));
        tallies.insert("lookedup:base:oak_planks".to_owned(), 1);
        assert_eq!(ask(&tallies, &pickaxe), (0, 1), "another item does not count");
        assert_eq!(ask(&tallies, &Goal::LookUp("any".into())), (1, 1));
        assert_eq!(ask(&tallies, &Goal::LookUp("tag:tool".into())), (0, 1));
        tallies.insert("lookedup:base:stone_pickaxe".to_owned(), 3);
        assert_eq!(ask(&tallies, &pickaxe), (1, 1), "however often it was looked up, it is once");
        assert_eq!(ask(&tallies, &Goal::LookUp("tag:tool".into())), (1, 1));
    }

    /// A Mine goal counts every block that drops its ore: deepslate copper (and copper
    /// samples) count toward copper, as they give copper ore.
    #[test]
    fn mining_counts_whatever_drops_the_ore() {
        let rules = crate::journal::JournalRules::default();
        let mut journal = Journal::default();
        journal.record(&rules, Page::Ores, "base:copper_ore", 2, 1);
        journal.record(&rules, Page::Ores, "base:deepslate_copper_ore", 3, 2);
        journal.record(&rules, Page::Ores, "base:deepslate_iron_ore", 4, 3);
        let tallies = FxHashMap::default();
        let (level, carried, has_tag) = (|_: &str| 1u8, |_: &str| 0u32, |_: &str, _: &str| false);
        let drops = |name: &str| name.strip_prefix("base:deepslate_").map(|ore| format!("base:{ore}"));
        let progress = Progress { journal: &journal, tallies: &tallies, level: &level, carried: &carried, has_tag: &has_tag, drops: &drops, thriving: &|_| 0, home: false };
        assert_eq!(progress.goal(&Goal::Mine("copper_ore".into(), 5)), (5, 5));
        assert_eq!(progress.goal(&Goal::Mine("base:iron_ore".into(), 5)), (4, 5));
        let nothing = |_: &str| None;
        let progress = Progress { drops: &nothing, ..progress };
        assert_eq!(progress.goal(&Goal::Mine("copper_ore".into(), 5)), (2, 5), "without drops, only copper ore itself");
    }

    #[test]
    fn a_later_package_changes_the_tracker_field_by_field() {
        let core = QuestRegistry::read("core", "(tracker: (pins: 2, done_stays: 3.0, backing_alpha: 0.4))").unwrap();
        let mod_ = QuestRegistry::read("mod", "(tracker: (pins: 5, follow_on: false, ways: 0))").unwrap();
        assert_eq!(QuestRegistry::new(vec![core, mod_]).unwrap().tracker(), Tracker { pins: 5, done_stays: 3.0, backing_alpha: 0.4, follow_on: false, ways: 0, book_key: true });
        assert_eq!(registry().tracker(), Tracker::default());
        let none = QuestRegistry::read("core", "(tracker: (pins: 0))").unwrap();
        assert!(QuestRegistry::new(vec![none]).is_err());
        let clear = QuestRegistry::read("core", "(tracker: (backing_alpha: 1.5))").unwrap();
        assert!(QuestRegistry::new(vec![clear]).is_err());
    }

    /// The quests' experience is paid times `pays.xp`, a capstone's times `capstone_xp`
    /// again, item rewards untouched; a later package changes it field by field, and a
    /// scale of nothing or past `Pays::MOST` is refused, naming its file.
    #[test]
    fn quests_pay_experience_times_the_scale_and_capstones_more() {
        let quests = r#"quests: [
            (name: "plain", age: "nomad", branch: "main", title: "Plain", why: "", tasks: [[Home]], rewards: [Xp("cooking", 10.0), Item("torch", 4)]),
            (name: "top", age: "nomad", branch: "main", title: "Top", why: "", tasks: [[Home]], after: ["plain"], capstone: true, rewards: [Xp("cooking", 10.0)]),
        ]"#;
        let paid = |files: &[(&str, &str)]| QuestRegistry::new(files.iter().map(|(ns, s)| QuestRegistry::read(ns, s).unwrap()).collect());
        let xp = |q: &QuestRegistry, name: &str| q.get(name).unwrap().rewards.iter().find_map(|r| if let Reward::Xp(_, xp) = r { Some(*xp) } else { None }).unwrap();
        let book = format!("({quests})");
        let once = paid(&[("t", &book)]).unwrap();
        assert_eq!((xp(&once, "t:plain"), xp(&once, "t:top"), once.pays()), (10.0, 10.0, Pays::default()));
        let scaled = paid(&[("core", "(pays: (xp: 2.0, capstone_xp: 1.5))"), ("t", &book)]).unwrap();
        assert_eq!((xp(&scaled, "t:plain"), xp(&scaled, "t:top")), (20.0, 30.0));
        assert!(scaled.get("t:plain").unwrap().rewards.iter().any(|r| matches!(r, Reward::Item(name, 4) if name.ends_with("torch"))), "items are paid as written");
        let patched = paid(&[("core", "(pays: (xp: 2.0, capstone_xp: 1.5))"), ("mod", "(pays: (xp: 3.0))"), ("t", &book)]).unwrap();
        assert_eq!(patched.pays(), Pays { xp: 3.0, capstone_xp: 1.5 });
        for wrong in ["(pays: (xp: 0.0))", "(pays: (capstone_xp: -1.0))", "(pays: (xp: 11.0))"] {
            let refused = paid(&[("mod", wrong), ("t", &book)]).err().expect(wrong);
            assert!(refused.0.contains("mod"), "{}", refused.0);
        }
    }

    /// Content to check quests against: blocks (a log tagged, fish, a kiln's pieces), core
    /// skills and sky's own, a tameable rabbit and a wild wolf, trout to catch and a kiln.
    fn resolved(namespace: &str, quest: &str) -> Result<QuestRegistry, RegistryError> {
        resolved_with(namespace, quest, &[])
    }

    /// `resolved`, with `more` blocks (name and tags) beside the usual ones.
    fn resolved_with(namespace: &str, quest: &str, more: &[(&str, &[&str])]) -> Result<QuestRegistry, RegistryError> {
        let blocks: &[(&str, &[&str])] = &[
            ("base:torch", &[]),
            ("base:oak_log", &["log"]),
            ("base:stone_pickaxe", &[]),
            ("base:stone_axe", &[]),
            ("base:copper_ore", &["ore"]),
            ("base:poppy", &["flower"]),
            ("base:raw_trout", &["fish"]),
            ("base:brick", &["multiblock_core"]),
            ("sky:torch", &[]),
            ("sky:cloud", &[]),
        ];
        let defs = blocks.iter().chain(more).map(|(name, tags)| crate::block::BlockDef { name: name.to_string(), tags: tags.iter().map(|t| t.to_string()).collect(), ..Default::default() }).collect();
        let blocks = BlockRegistry::new(defs).unwrap();
        let mut skills = SkillRegistry::default();
        let core = r#"(curve: RuneScape(max: 99), skills: [(name: "mining", title: "", description: ""), (name: "cooking", title: "", description: ""), (name: "fishing", title: "", description: ""), (name: "hunter", title: "", description: "")])"#;
        skills.extend("core", core).unwrap();
        skills.extend("sky", r#"(skills: [(name: "gliding", title: "", description: ""), (name: "fishing", title: "", description: "")])"#).unwrap();
        let body = "body: (size: (0.6, 0.6), model: Blob(body: (0.5, 0.5, 0.5)), colours: [(1, 2, 3)])";
        let creatures = format!(r#"(creatures: [(name: "rabbit", health: 3, {body}, taming: (xp: 10.0)), (name: "wolf", health: 8, {body})])"#);
        let creatures = CreatureRegistry::new(CreatureRegistry::read("base", &creatures).unwrap().defs, Default::default(), &blocks, &skills).unwrap();
        let fishing = FishingRegistry::new(vec![FishingRegistry::read("base", r#"(catches: [(item: "raw_trout", level: 1, xp: 10.0)])"#).unwrap()], Default::default(), &blocks, &skills).unwrap();
        let kiln = r#"(multiblocks: [(name: "kiln", layers: [["bbb", "bBb", "bbb"]], key: {'b': "brick", 'B': "brick"}, core: 'B')])"#;
        let multiblocks = MultiblockRegistry::new(vec![MultiblockRegistry::read("base", kiln).unwrap()], &blocks).unwrap();
        let source = format!("(quests: [{quest}])");
        let mut quests = QuestRegistry::new(vec![QuestRegistry::read(namespace, &source).unwrap()])?;
        quests.resolve(&Named { blocks: &blocks, skills: &skills, creatures: &creatures, fishing: &fishing, multiblocks: &multiblocks, steps: &[], events: &["base:pedlar".to_owned()], lines: &["base:pedlar/swap".to_owned()], prayers: &["base:bark_skin".to_owned()], effects: &["base:smoky".to_owned()], near: &["chopping_block".to_owned()], stores: &["base:brick".to_owned()], trapped: &["base:rabbit".to_owned()], harvests: &[] })?;
        Ok(quests)
    }

    #[test]
    fn a_reward_never_holds_a_goal_of_a_quest_that_may_still_be_open() {
        let quest = |name: &str, age: &str, after: &str, tasks: &str, rewards: &str| format!(r#"(name: "{name}", age: "{age}", branch: "main", title: "", why: "", after: [{after}], tasks: [[{tasks}]], rewards: [{rewards}])"#);
        let stack = quest("stack", "nomad", "", r#"Have("torch", 8)"#, r#"Xp("mining", 1.0)"#);
        let book = |giver: &str| resolved("base", &format!("{stack}, {giver}")).err().map(|e| e.0);
        assert_eq!(
            book(&quest("gift", "nomad", "", "Home", r#"Item("torch", 8)"#)),
            Some("quest base:gift gives 8 base:torch, which alone holds base:stack's Have(base:torch, 8) while that quest may still be open: give fewer, or put it after base:stack".to_owned())
        );
        assert_eq!(book(&quest("gift", "nomad", "", "Home", r#"Item("torch", 4), Item("torch", 4)"#)).is_some(), true, "two rewards of one item add up");
        assert_eq!(book(&quest("gift", "nomad", "", "Home", r#"Item("torch", 7)"#)), None, "a share of the stack is a help, not the lesson");
        assert_eq!(book(&quest("gift", "nomad", r#""base:stack""#, "Home", r#"Item("torch", 8)"#)), None, "paid only once the stack quest is done");
        let wood = quest("wood", "nomad", "", r#"Have("tag:log", 4)"#, r#"Xp("mining", 1.0)"#);
        assert!(resolved("base", &format!("{wood}, {}", quest("gift", "nomad", "", "Home", r#"Item("oak_log", 4)"#))).is_err(), "a tagged goal is held by any item with the tag");
        let either = quest("either", "nomad", r#""base:stack|base:wood""#, "Home", r#"Item("torch", 8)"#);
        assert!(resolved("base", &format!("{stack}, {wood}, {either}")).is_err(), "of two ways in, the stack quest is done on only one");
        let (stacked, wooded) = (quest("stacked", "nomad", r#""base:stack""#, "Home", ""), quest("wooded", "nomad", r#""base:stack""#, "Home", ""));
        let both = quest("both", "nomad", r#""base:stacked|base:wooded""#, "Home", r#"Item("torch", 8)"#);
        assert!(resolved("base", &format!("{stack}, {stacked}, {wooded}, {both}")).is_ok(), "both ways in come after the stack quest");
        let logs = resolved_with("base", &format!("{wood}, {}", quest("gift", "nomad", "", "Home", r#"Item("oak_log", 2), Item("birch_log", 2)"#)), &[("base:birch_log", &["log"])]);
        assert_eq!(
            logs.err().map(|e| e.0),
            Some("quest base:gift gives 2 base:oak_log and 2 base:birch_log, which alone holds base:wood's Have(tag:log, 4) while that quest may still be open: give fewer, or put it after base:wood".to_owned()),
            "what a giver pays of every item a tag takes adds up"
        );
        let picked = quest("picked", "nomad", "", r#"Pick("poppy", 4), Have("poppy", 4)"#, r#"Xp("mining", 1.0)"#);
        assert!(resolved("base", &format!("{picked}, {}", quest("gift", "nomad", "", "Home", r#"Item("poppy", 4)"#))).is_ok(), "a task that asks to pick the item still teaches it");
        let patch = quest("patch", "nomad", "", r#"Pick("carrot_crop", 4), Have("carrot", 4)"#, r#"Xp("mining", 1.0)"#);
        let garden = quest("garden", "nomad", "", "Home", r#"Item("carrot", 4)"#);
        let with_drop = |drops: Option<&str>, harvested: bool| {
            let mut defs: Vec<crate::block::BlockDef> = ["base:carrot", "base:carrot_crop"].iter().map(|name| crate::block::BlockDef { name: name.to_string(), ..Default::default() }).collect();
            defs[1].drops = drops.map(str::to_owned);
            let blocks = BlockRegistry::new(defs).unwrap();
            let mut book = QuestRegistry::new(vec![QuestRegistry::read("base", &format!("(quests: [{patch}, {garden}])")).unwrap()]).unwrap();
            // Full names, as `resolve` writes them.
            for goal in book.quests.iter_mut().flat_map(|q| q.tasks.iter_mut().flatten()) {
                if let Goal::Pick(name, _) | Goal::Have(name, _) = goal {
                    *name = format!("base:{name}");
                }
            }
            for reward in book.quests.iter_mut().flat_map(|q| q.rewards.iter_mut()) {
                if let Reward::Item(name, _) = reward && !name.contains(':') {
                    *name = format!("base:{name}");
                }
            }
            let harvests = [(blocks.expect("base:carrot_crop"), blocks.expect("base:carrot"))];
            book.rewards_skip_no_lesson(&blocks, if harvested { &harvests } else { &[] })
        };
        assert!(with_drop(Some("base:carrot"), false).is_ok(), "picking the crop that drops the carrots teaches them");
        assert!(with_drop(None, true).is_ok(), "picking the crop whose harvest gives the carrots teaches them");
        assert!(with_drop(None, false).is_err(), "a crop that drops and harvests itself teaches no carrots");
        let felled = quest("felled", "nomad", "", r#"Craft("oak_log", 1), Have("tag:log", 4)"#, r#"Xp("mining", 1.0)"#);
        let birch = quest("gift", "nomad", "", "Home", r#"Item("birch_log", 4)"#);
        assert!(resolved_with("base", &format!("{felled}, {birch}"), &[("base:birch_log", &["log"])]).is_ok(), "making one log the stack takes teaches it, whatever log is given");
        let crockery: &[(&str, &[&str])] = &[("base:plate", &["crockery", "storage"]), ("base:cup", &["crockery"]), ("base:chest", &["storage"])];
        let shelf = quest("shelf", "nomad", "", r#"Craft("tag:crockery", 1), Have("tag:storage", 2)"#, r#"Xp("mining", 1.0)"#);
        let chests = quest("gift", "nomad", "", "Home", r#"Item("chest", 2)"#);
        assert!(resolved_with("base", &format!("{shelf}, {chests}"), crockery).is_err(), "a cup meets the crockery goal, so it teaches no storage stack");
        let plates = quest("plates", "nomad", "", r#"Craft("tag:crockery", 1), Have("tag:crockery", 2)"#, r#"Xp("mining", 1.0)"#);
        let cups = quest("gift", "nomad", "", "Home", r#"Item("cup", 2)"#);
        assert!(resolved_with("base", &format!("{plates}, {cups}"), crockery).is_ok(), "a goal on the stack's own tag teaches it");
        let near = quest("near", "nomad", "", r#"CraftNear("torch", "chopping_block", 4), Have("torch", 4)"#, r#"Xp("mining", 1.0)"#);
        assert!(resolved("base", &format!("{near}, {}", quest("gift", "nomad", "", "Home", r#"Item("torch", 4)"#))).is_ok(), "making the item at a station teaches it");
        let looked = quest("looked", "nomad", "", r#"LookUp("poppy"), Have("poppy", 4)"#, r#"Xp("mining", 1.0)"#);
        assert!(resolved("base", &format!("{looked}, {}", quest("gift", "nomad", "", "Home", r#"Item("poppy", 4)"#))).is_err(), "looking the item up teaches no stack");
        // A later age read first: the book's file order is no age order.
        let (hearth, farm) = (quest("hearth", "nomad", "", "Home", ""), quest("farm", "farm", r#""base:hearth""#, r#"Have("torch", 8)"#, ""));
        let farm_gift = quest("farm_gift", "farm", r#""base:hearth""#, "Home", r#"Item("torch", 8)"#);
        let farm_first = quest("farm", "farm", r#""base:hearth""#, "Home", "");
        assert!(resolved("base", &format!("{farm_first}, {hearth}, {stack}, {farm_gift}")).is_ok(), "a Farm reward meets a Nomad stack whose lesson is learnt");
        let nomad_gift = quest("nomad_gift", "nomad", "", "Home", r#"Item("torch", 8)"#);
        assert!(resolved("base", &format!("{farm}, {hearth}, {nomad_gift}")).is_err(), "a Nomad reward still meets a Farm stack, wherever its file sorts");
        let back = quest("back", "nomad", r#""base:farm""#, "Home", "");
        assert!(resolved("base", &format!("{farm}, {hearth}, {back}")).unwrap_err().0.contains("each have a quest that comes after one of the other's"), "two ages after each other have no order");
        let gift = quest("gift", "nomad", "", "Home", r#"Item("base:torch", 8)"#);
        let quests = QuestRegistry::new(vec![QuestRegistry::read("base", &format!("(quests: [{stack}])")).unwrap(), QuestRegistry::read("sky", &format!("(quests: [{gift}])")).unwrap()]).unwrap();
        assert!(quests.rewards_skip_no_lesson(&BlockRegistry::new(vec![crate::block::BlockDef { name: "base:torch".into(), ..Default::default() }]).unwrap(), &[]).is_ok(), "another package's book is its own");
    }

    #[test]
    fn a_name_no_package_has_is_refused_naming_the_quest() {
        let quest = |tasks: &str, rewards: &str| format!(r#"(name: "dig", age: "nomad", branch: "main", title: "", why: "", tasks: [[{tasks}]], rewards: [{rewards}])"#);
        let refused = |tasks: &str, rewards: &str| resolved("base", &quest(tasks, rewards)).err().map(|e| e.0);
        assert_eq!(refused(r#"Level("minning", 10)"#, ""), Some("quest base:dig names the skill `minning`, which no package has".to_owned()));
        assert_eq!(refused("Home", r#"Xp("cookin", 5.0)"#), Some("quest base:dig names the skill `cookin`, which no package has".to_owned()));
        assert_eq!(refused(r#"Have("tourch", 1)"#, ""), Some("quest base:dig names the item `tourch`, which no package has".to_owned()));
        assert_eq!(refused("Home", r#"Item("base:tourch", 1)"#), Some("quest base:dig names the item `base:tourch`, which no package has".to_owned()));
        assert_eq!(refused(r#"Have("tag:logs", 1)"#, ""), Some("quest base:dig names the tag `logs`, which no package has".to_owned()));
        assert_eq!(refused(r#"Craft("stone_shovel", 1)"#, ""), Some("quest base:dig names the item `stone_shovel`, which no package has".to_owned()));
        // `any` counts anything only where a goal counts things made; nobody carries "any".
        assert!(refused(r#"Cook("any", 1)"#, "").is_none());
        assert!(refused(r#"Kinds(Plants, "any", 5)"#, "").is_none() && refused(r#"Kinds(Animals, "rabbit", 2)"#, "").is_none());
        assert!(refused(r#"Kinds(Animals, "rabit", 2)"#, "").is_some(), "a kind is checked against the page's own things");
        assert!(refused(r#"Kinds(Biomes, "forest", 2)"#, "").is_some(), "a page with no named things takes `any` only");
        assert!(refused(r#"Have("any", 1)"#, "").is_some());
        assert_eq!(refused("Home", r#"Item("tag:log", 1)"#), Some("quest base:dig names the item `tag:log`, which no package has".to_owned()), "a reward is an item, never a tag");
        // Every other kind of goal, one typo each.
        assert_eq!(refused(r#"Catch("raw_trou", 1)"#, ""), Some("quest base:dig names the fish `raw_trou`, which no package has".to_owned()));
        assert_eq!(refused(r#"Catch("torch", 1)"#, ""), Some("quest base:dig names the fish `torch`, which no package has".to_owned()), "nothing catches torches");
        assert_eq!(refused(r#"Catch("tag:ore", 1)"#, ""), Some("quest base:dig names the tag `ore`, which no package has".to_owned()), "no fish is an ore");
        assert_eq!(refused(r#"Kill("wolff", 1)"#, ""), Some("quest base:dig names the creature `wolff`, which no package has".to_owned()));
        assert_eq!(refused(r#"Tame("wolf", 1)"#, ""), Some("quest base:dig names the tameable creature `wolf`, which no package has".to_owned()), "a wolf cannot be tamed");
        assert_eq!(refused(r#"Pick("popy", 1)"#, ""), Some("quest base:dig names the plant `popy`, which no package has".to_owned()));
        assert_eq!(refused(r#"Mine("coper_ore", 1)"#, ""), Some("quest base:dig names the block `coper_ore`, which no package has".to_owned()));
        assert_eq!(refused(r#"Mine("tag:ores", 1)"#, ""), Some("quest base:dig names the tag `ores`, which no package has".to_owned()));
        assert_eq!(refused(r#"Built("kil", 1)"#, ""), Some("quest base:dig names the multiblock or ladder step `kil`, which no package has".to_owned()));
        assert_eq!(refused(r#"Met("pedler", 1)"#, ""), Some("quest base:dig names the wandering kind `pedler`, which no package has".to_owned()));
        assert_eq!(refused(r#"Dealt("pedler", "swap", 1)"#, ""), Some("quest base:dig names the wandering kind `pedler`, which no package has".to_owned()));
        assert_eq!(refused(r#"Dealt("pedlar", "swop", 1)"#, ""), Some("quest base:dig names the line of base:pedlar `swop`, which no package has".to_owned()));
        assert!(refused(r#"Dealt("pedlar", "swap", 1)"#, "").is_none());
        assert_eq!(refused(r#"Prayed("bark_skn", 1)"#, ""), Some("quest base:dig names the prayer `bark_skn`, which no package has".to_owned()));
        assert_eq!(refused(r#"Offered("bon", 1)"#, ""), Some("quest base:dig names the item `bon`, which no package has".to_owned()));
        assert_eq!(refused(r#"Opened("nomad_chest", 1)"#, ""), Some("quest base:dig names the block `nomad_chest`, which no package has".to_owned()));
        assert_eq!(refused(r#"Ate("hony", 1)"#, ""), Some("quest base:dig names the item `hony`, which no package has".to_owned()));
        // The store, the tag made near and the creature trapped are each one there is.
        assert!(refused(r#"Stocked("oak_log", "brick", 1)"#, "").is_none());
        assert_eq!(refused(r#"Stocked("oak_log", "torch", 1)"#, ""), Some("quest base:dig names the store `torch`, which no package has".to_owned()), "a torch holds nothing");
        assert!(refused(r#"Stocked("oak_log", "tag:multiblock_core", 1)"#, "").is_none(), "a tag some store has");
        assert_eq!(refused(r#"PutAway("bon", 1)"#, ""), Some("quest base:dig names the item `bon`, which no package has".to_owned()));
        assert_eq!(refused(r#"Stocked("oak_log", "tag:ore", 1)"#, ""), Some("quest base:dig names the tag `ore`, which no package has".to_owned()), "copper ore has the tag but holds nothing");
        assert!(refused(r#"CraftNear("tag:log", "chopping_block", 1)"#, "").is_none());
        assert_eq!(refused(r#"CraftNear("tag:log", "choping_block", 1)"#, ""), Some("quest base:dig names the tag no recipe is made near `choping_block`, which no package has".to_owned()));
        assert!(refused(r#"Trapped("rabbit", 1)"#, "").is_none() && refused(r#"Trapped("any", 1)"#, "").is_none());
        assert_eq!(refused(r#"Trapped("wolf", 1)"#, ""), Some("quest base:dig names the creature a trap catches `wolf`, which no package has".to_owned()), "no trap catches a wolf");
        assert_eq!(refused(r#"Felt("smokey")"#, ""), Some("quest base:dig names the effect `smokey`, which no package has".to_owned()));
        assert!(refused(r#"Felt("smoky"), Ate("torch", 1)"#, "").is_none(), "an effect by its short name");
        assert!(refused(r#"Met("pedlar", 1), Met("Kinds", 3), Met("any", 2), Prayed("bark_skin", 1), Offered("torch", 2)"#, "").is_none());
        // A page no journal has is refused as the file is read.
        let page = quest(r#"Discover(Spells, 1)"#, "");
        assert!(QuestRegistry::read("base", &format!("(quests: [{page}])")).is_err());
        // What they ask for spelled right, `any`, kinds of fish, visits and pages, pass.
        let fine = r#"Catch("Kinds", 3), Catch("raw_trout", 1), Catch("tag:fish", 1), Kill("wolf", 1), Kill("any", 2), Tame("rabbit", 1), Pick("tag:flower", 1), Mine("copper_ore", 1), Built("kiln", 1), Visit(2), Discover(Plants, 1)"#;
        assert_eq!(refused(fine, ""), None);
    }

    #[test]
    fn short_names_become_the_full_names_the_server_looks_up() {
        let base = resolved("base", r#"(name: "dig", age: "nomad", branch: "main", title: "", why: "", tasks: [[Level("mining", 5), Have("tag:log", 2), Craft("stone_pickaxe", 1)]], rewards: [Xp("cooking", 9.0), Item("stone_axe", 1), Item("torch", 2)])"#).unwrap();
        let dig = base.get("base:dig").unwrap();
        assert_eq!(dig.tasks, vec![vec![Goal::Level("core:mining".into(), 5), Goal::Have("tag:log".into(), 2), Goal::Craft("base:stone_pickaxe".into(), 1)]]);
        assert_eq!(dig.rewards, vec![Reward::Xp("core:cooking".into(), 9.0), Reward::Item("base:stone_axe".into(), 1), Reward::Item("base:torch".into(), 2)]);
        // A package's own skill and block of a name come before core's and others'; a block
        // only one package has is that one; a name two others share is refused, not guessed.
        let sky = resolved("sky", r#"(name: "fly", age: "nomad", branch: "main", title: "", why: "", tasks: [[Level("fishing", 2), Level("gliding", 2), Have("torch", 1), Have("stone_axe", 1)]])"#).unwrap();
        assert_eq!(sky.get("sky:fly").unwrap().tasks[0], vec![Goal::Level("sky:fishing".into(), 2), Goal::Level("sky:gliding".into(), 2), Goal::Have("sky:torch".into(), 1), Goal::Have("base:stone_axe".into(), 1)]);
        let caught = resolved("base", r#"(name: "hunt", age: "nomad", branch: "main", title: "", why: "", tasks: [[Catch("raw_trout", 1), Kill("wolf", 1), Tame("rabbit", 1), Pick("poppy", 1), Mine("copper_ore", 1), Built("kiln", 1)]])"#).unwrap();
        let full = ["base:raw_trout", "base:wolf", "base:rabbit", "base:poppy", "base:copper_ore", "base:kiln"];
        let written: Vec<&str> = caught.get("base:hunt").unwrap().tasks[0]
            .iter()
            .map(|goal| match goal {
                Goal::Catch(n, _) | Goal::Kill(n, _) | Goal::Tame(n, _) | Goal::Pick(n, _) | Goal::Mine(n, _) | Goal::Built(n, _) => n.as_str(),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(written, full);
        let elsewhere = r#"(name: "far", age: "nomad", branch: "main", title: "", why: "", tasks: [[Have("torch", 1)]])"#;
        assert!(resolved("deep", elsewhere).is_err());
    }

    #[test]
    fn a_quest_after_one_that_does_not_exist_is_refused() {
        let source = r#"(quests: [(name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]], after: ["nope"])])"#;
        assert!(QuestRegistry::new(vec![QuestRegistry::read("base", source).unwrap()]).is_err());
    }

    /// A capstone waits on every quest of its path, through its `after` chain: one left out
    /// is refused by name, unless it is a side quest; the age's rite, after the capstone,
    /// is not waited on.
    #[test]
    fn a_capstone_waits_on_its_whole_path_but_side_quests() {
        let book = |quests: &str| QuestRegistry::new(vec![QuestRegistry::read("t", &format!("(quests: [{quests}])")).unwrap()]).err().map(|e| e.0);
        let quest = |name: &str, more: &str| format!(r#"(name: "{name}", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]], {more}),"#);
        let path = |b: &str| [quest("a", ""), quest("b", r#"after: ["a"]"#), quest("c", b), quest("cap", r#"capstone: true, after: ["b"]"#), quest("rite", r#"after: ["cap"], opens: "farm""#)].concat();
        assert_eq!(book(&path("")), Some("the capstone t:cap does not wait on t:c of its path (nomad / main): put them in its `after` chain, or mark them `side: true`".into()));
        assert_eq!(book(&path("side: true")), None, "a side quest stands outside");
        let chained = [quest("a", ""), quest("b", r#"after: ["a|c"]"#), quest("c", ""), quest("cap", r#"capstone: true, after: ["b"]"#)].concat();
        assert_eq!(book(&chained), None, "either of an either-or is waited on");
    }

    /// A quest after itself, or a loop of quests after each other, would never open: the
    /// load refuses it, naming the loop. A choice out of the loop (`a|start`) opens it.
    #[test]
    fn quests_after_each_other_are_refused() {
        let book = |quests: &str| QuestRegistry::new(vec![QuestRegistry::read("t", &format!("(quests: [{quests}])")).unwrap()]);
        let quest = |name: &str, after: &str| format!(r#"(name: "{name}", age: "nomad", branch: "main", title: "", why: "", tasks: [[Home]], after: [{after}]),"#);
        let error = book(&quest("a", r#""a""#)).err().expect("a quest after itself");
        assert_eq!(error.0, "quests t:a after t:a come after each other, so none of them ever opens");
        let looped = [quest("start", ""), quest("a", r#""start", "b""#), quest("b", r#""c""#), quest("c", r#""a""#), quest("d", r#""c""#)].concat();
        let error = book(&looped).err().expect("a loop of three");
        assert_eq!(error.0, "quests t:a after t:b after t:c after t:a come after each other, so none of them ever opens");
        let escaped = [quest("start", ""), quest("a", r#""start", "b""#), quest("b", r#""c""#), quest("c", r#""a|start""#)].concat();
        assert!(book(&escaped).is_ok(), "c opens by start, so the loop opens");
    }

    /// What a quest gives to do meanwhile opens while it is open and is named in its words:
    /// one done before it, one waiting on it or on another of the list, an unknown one or one
    /// its words leave out is refused by name.
    #[test]
    fn what_a_quest_gives_to_do_meanwhile_is_open_and_named() {
        let book = |quests: &str| QuestRegistry::new(vec![QuestRegistry::read("t", &format!("(quests: [{quests}])")).unwrap()]).err().map(|e| e.0);
        let quest = |name: &str, more: &str| format!(r#"(name: "{name}", age: "nomad", branch: "main", title: "{}", tasks: [[Home]], {more}),"#, name.to_uppercase());
        let wait = |why: &str, meanwhile: &str| [quest("a", r#"why: """#), quest("b", r#"why: "", after: ["a"]"#), quest("c", r#"why: "", after: ["b"]"#), quest("d", r#"why: "", after: ["c|a"]"#), quest("w", &format!(r#"why: "{why}", after: ["a"], meanwhile: [{meanwhile}]"#))].concat();
        assert_eq!(book(&wait("Meanwhile, B (B).", r#""b""#)), None, "b opens as w does");
        assert_eq!(book(&wait("Do D (D, B).", r#""d", "b""#)), None, "d by either of its choices");
        assert_eq!(book(&wait("(A)", r#""a""#)), Some("quest t:w gives t:a to do meanwhile, which is done before it".into()));
        assert_eq!(book(&wait("(B) and then (C)", r#""b", "c""#)), Some("quest t:w gives t:c to do meanwhile, which waits on t:b: it is not open while t:w is".into()));
        assert_eq!(book(&wait("(B)", r#""e""#)), Some("quest t:w gives `t:e` to do meanwhile, which does not exist".into()));
        assert_eq!(book(&wait("B, then", r#""b""#)), Some("quest t:w gives t:b to do meanwhile, yet its words do not name it: put (B) in its `why`".into()));
        let after = [quest("a", r#"why: """#), quest("w", r#"why: "(B)", after: ["a"], meanwhile: ["b"]"#), quest("b", r#"why: "", after: ["w"]"#)].concat();
        assert_eq!(book(&after), Some("quest t:w gives t:b to do meanwhile, which waits on t:w: it is not open while t:w is".into()));
    }

    #[test]
    fn a_quest_with_an_empty_task_is_refused() {
        let quest = |tasks: &str| QuestRegistry::new(vec![QuestRegistry::read("base", &format!(r#"(quests: [(name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: {tasks})])"#)).unwrap()]).err().map(|e| e.0);
        assert_eq!(quest("[]"), Some("base/quests.ron: quest base:a has no task".into()));
        assert_eq!(quest("[[Home], []]"), Some("base/quests.ron: quest base:a has a task with no part".into()));
        assert_eq!(quest("[[Home, Craft(\"torch\", 1)]]"), None, "one task of two parts");
        assert!(QuestRegistry::read("base", r#"(quests: [(name: "a", age: "nomad", branch: "main", title: "", why: "", tasks: [[Juggle(3)]])])"#).is_err(), "an unknown part");
    }
}
