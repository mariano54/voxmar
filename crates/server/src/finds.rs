//! Finds (`finds.ron`): a bird's nest shaken out of a crown, a pouch lost in the turf, a
//! geode in the rock. Now and then, and for certain in the end, one turns up as a player
//! breaks natural blocks: its things pop out where the block was, and the journal's
//! Discoveries page counts it, which the client marks with a moment (`hud::celebrate`).

use serde::Deserialize;
use voxmar_engine::block::{BlockDef, BlockId, BlockRegistry};
use voxmar_engine::content::{Content, ContentFile};
use voxmar_engine::dropped;
use voxmar_engine::glam::IVec3;
use voxmar_engine::inventory::ItemStack;
use voxmar_engine::journal::Page;
use voxmar_engine::loot::{self, Loot, Resolved};
use voxmar_engine::skill::SkillId;
use voxmar_protocol::PlayerId;

use crate::Server;
use crate::save::Draw;

pub const FILE: &str = "finds.ron";
/// The tally of blocks broken since the last find of any kind.
const SINCE: &str = "sought";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FindsFile {
    #[serde(default)]
    gap: Option<u32>,
    #[serde(default)]
    finds: Vec<FindDef>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct FindDef {
    name: String,
    /// What it is called, for the default language (the client's `find.<package>.<name>`).
    title: String,
    from: Vec<String>,
    #[serde(default)]
    with: Option<String>,
    /// Turns up in the work of a full station as it is emptied, not in a block broken: `from`
    /// names the station's blocks' tag.
    #[serde(default)]
    worked: bool,
    chance: f32,
    by: u32,
    #[serde(default)]
    first: u32,
    #[serde(default)]
    xp: Option<(String, f32)>,
    #[serde(default)]
    loot: Vec<Loot>,
    #[serde(default)]
    one_of: Vec<OneOf>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct OneOf {
    chance: f32,
    items: Vec<String>,
    #[serde(default = "single")]
    count: (u8, u8),
}

fn single() -> (u8, u8) {
    (1, 1)
}

/// One kind of find, its names resolved.
#[derive(Clone, Debug)]
pub struct Find {
    pub name: String,
    pub title: String,
    from: Vec<String>,
    with: Option<String>,
    worked: bool,
    chance: f32,
    by: u32,
    first: u32,
    xp: Option<(SkillId, f32)>,
    loot: Vec<Resolved>,
    one_of: Vec<(f32, Vec<BlockId>, (u8, u8))>,
}

#[derive(Clone, Debug, Default)]
pub struct Finds {
    gap: u32,
    finds: Vec<Find>,
}

impl Finds {
    /// Every package's finds, a later package's replacing one of the same name.
    pub fn load(files: &[ContentFile], content: &Content) -> Result<Self, String> {
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let mut all = Finds::default();
        for file in files.iter().filter(|f| f.name == FILE) {
            let at = |why: String| format!("{}/{FILE}: {why}", file.package);
            let def: FindsFile = options.from_str(&file.source).map_err(|e| at(e.to_string()))?;
            all.gap = def.gap.unwrap_or(all.gap);
            for find in def.finds {
                let find = resolve(find, &file.package, content).map_err(at)?;
                all.finds.retain(|f| f.name != find.name);
                all.finds.push(find);
            }
        }
        Ok(all)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Find> {
        self.finds.iter()
    }
}

fn resolve(def: FindDef, package: &str, content: &Content) -> Result<Find, String> {
    let blocks: &BlockRegistry = &content.blocks;
    let at = |why: String| format!("`{}`: {why}", def.name);
    let qualify = |name: &str| if name.contains(':') { name.to_owned() } else { format!("{package}:{name}") };
    if !(def.chance > 0.0 && def.chance <= if def.worked { 0.5 } else { 0.2 }) || def.by == 0 || def.first >= def.by {
        return Err(at(format!("a chance ({}) over 0 to 0.2 (0.5 for one `worked`), and a `first` ({}) short of its `by` ({})", def.chance, def.first, def.by)));
    }
    if def.from.is_empty() || !def.from.iter().all(|tag| blocks.tagged(tag).next().is_some()) {
        return Err(at(format!("from {:?}: every tag must be some block's", def.from)));
    }
    let mut loot = def.loot.clone();
    loot.iter_mut().for_each(|l| l.item = qualify(&l.item));
    let one_of = def
        .one_of
        .iter()
        .map(|g| {
            let items: Option<Vec<BlockId>> = g.items.iter().map(|i| blocks.id(&qualify(i))).collect();
            let items = items.filter(|i| !i.is_empty()).ok_or_else(|| at(format!("no item for one of {:?}", g.items)))?;
            if !(0.0..=1.0).contains(&g.chance) || g.count.0 == 0 || g.count.0 > g.count.1 {
                return Err(at("a one_of takes a chance 0 to 1 and a count low to high".into()));
            }
            Ok((g.chance, items, g.count))
        })
        .collect::<Result<_, String>>()?;
    let xp = match &def.xp {
        Some((skill, xp)) => Some((content.skills.id(&format!("core:{skill}")).or_else(|| content.skills.id(skill)).ok_or_else(|| at(format!("no skill `{skill}`")))?, *xp)),
        None => None,
    };
    Ok(Find { name: qualify(&def.name), title: def.title.clone(), loot: loot::resolve(&loot, blocks).map_err(at)?, one_of, xp, from: def.from.clone(), with: def.with.clone(), worked: def.worked, chance: def.chance, by: def.by, first: def.first })
}

impl Find {
    /// Whether it may turn up in `block`, broken with `held`.
    fn hides_in(&self, block: &BlockDef, held: Option<&BlockDef>) -> bool {
        !self.worked && (block.has_tag("natural") || block.has_tag("grass")) && self.from.iter().any(|tag| block.has_tag(tag)) && self.with.as_ref().is_none_or(|tool| held.is_some_and(|h| h.has_tag(tool)))
    }

    /// What it holds this time.
    fn roll(&self, mut random: impl FnMut() -> f32) -> Vec<(BlockId, u8)> {
        let mut items = loot::roll(&self.loot, &loot::Moment::default(), &mut random);
        for (chance, choices, (low, high)) in &self.one_of {
            let (comes, which, many) = (random(), random(), random());
            if comes < *chance {
                let pick = choices[((which * choices.len() as f32) as usize).min(choices.len() - 1)];
                items.push((pick, low + ((many * f32::from(high - low + 1)) as u8).min(high - low)));
            }
        }
        items
    }
}

impl Server {
    /// `agent` broke a natural `block` at `pos` with `held`: whether a find turned up in it.
    /// One roll a block, by the player's own count, so the first find that fits it and comes
    /// is the one.
    pub(crate) fn seek(&mut self, agent: PlayerId, pos: IVec3, block: BlockId, held: Option<BlockId>) -> bool {
        let blocks = self.content.blocks.clone();
        let finds = self.finds.clone();
        let (def, held) = (blocks.def(block), held.map(|h| blocks.def(h)));
        let fits: Vec<&Find> = finds.finds.iter().filter(|f| f.hides_in(def, held)).collect();
        self.seek_among(agent, pos, &fits, finds.gap)
    }

    /// `agent` emptied a full station at `pos` that had done its work (`block`, as it showed):
    /// whether something came out of it besides (a firing that went uncommonly well).
    pub(crate) fn seek_work(&mut self, agent: PlayerId, pos: IVec3, block: BlockId) -> bool {
        let (blocks, finds) = (self.content.blocks.clone(), self.finds.clone());
        let def = blocks.def(block);
        let fits: Vec<&Find> = finds.finds.iter().filter(|f| f.worked && f.from.iter().any(|tag| def.has_tag(tag))).collect();
        self.seek_among(agent, pos, &fits, 0)
    }

    fn seek_among(&mut self, agent: PlayerId, pos: IVec3, fits: &[&Find], gap: u32) -> bool {
        let Some(player) = self.players.get_mut(&agent).filter(|p| !p.allow_flight) else { return false };
        if fits.is_empty() {
            return false;
        }
        let since = player.tallies.entry(SINCE.into()).or_insert(gap);
        *since += 1;
        let rested = *since > gap;
        let mut found = None;
        for find in fits {
            let first = if player.journal.get(Page::Discoveries, &find.name).is_some() { 0 } else { find.first };
            let tried = player.tallies.entry(format!("{SINCE}:{}", find.name)).or_insert(first);
            *tried += 1;
            let sure = *tried >= find.by;
            if rested && found.is_none() && (sure || player.draw(Draw::Find)[0] < find.chance) {
                found = Some(find);
            }
        }
        let Some(find) = found else { return false };
        let find: &Find = find;
        let player = self.players.get_mut(&agent).expect("checked above");
        player.tallies.insert(SINCE.into(), 0);
        player.tallies.insert(format!("{SINCE}:{}", find.name), 0);
        let new = player.journal.get(Page::Discoveries, &find.name).is_none();
        let mut spare = None;
        let things = find.roll(|| match spare.take() {
            Some(roll) => roll,
            None => {
                let [a, b] = player.draw(Draw::Find);
                spare = Some(b);
                a
            }
        });
        for (item, count) in things {
            let random = self.meta.next_pop(pos, 0xf17d);
            self.items.spawn(ItemStack::new(item, count), dropped::popped(pos, random), dropped::PICKUP_DELAY);
        }
        self.discover(agent, Page::Discoveries, &find.name, 1);
        if new && let Some((skill, xp)) = find.xp {
            self.grant_xp(agent, skill, xp);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::cornered_tests::{join, pen};

    /// Breaks `n` of `block` with `tool`, natural each time, and says after how many breaks
    /// each find came.
    fn found(server: &mut Server, block: &str, tool: Option<&str>, n: u32) -> Vec<u32> {
        let blocks = server.content.blocks.clone();
        let (block, tool) = (blocks.expect(block), tool.map(|t| blocks.expect(t)));
        let pos = server.spawn.floor().as_ivec3();
        (1..=n).filter(|_| server.seek(1, pos, block, tool)).collect()
    }

    /// Over many breaks finds come neither thick nor never: the first by its count, none
    /// within the gap of another, and no dry run past `by`; the same breaks give the same.
    #[test]
    fn finds_come_now_and_then_and_never_run_dry() {
        for (block, tool, name) in [("base:oak_leaves", None, "base:birds_nest"), ("base:gravel", None, "base:lost_pouch"), ("base:stone", Some("base:stone_pickaxe"), "base:geode"), ("base:short_grass", None, "base:hidden_clutch")] {
            let mut server = crate::test_server();
            let centre = pen(&mut server, 4);
            join(&mut server, centre.as_vec3());
            let find = server.finds.iter().find(|f| f.name == name).unwrap().clone();
            let at = found(&mut server, block, tool, 4000);
            assert!(at[0] <= find.by - find.first, "{name}: the first at {}", at[0]);
            let gaps: Vec<u32> = at.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(gaps.iter().all(|&g| g > server.finds.gap && g <= find.by), "{name}: {gaps:?}");
            assert_eq!(server.players[&1].journal.get(Page::Discoveries, name).unwrap().count as usize, at.len());
            assert!(server.items.take_all().count() >= at.len(), "{name} held nothing");
            println!("{name}: one in {:.0} blocks", 4000.0 / at.len() as f32);
        }
    }

    /// Now and then a full kiln's firing goes uncommonly well, the first within a few loads.
    #[test]
    fn a_full_kiln_now_and_then_fires_well() {
        let mut server = crate::test_server();
        let centre = pen(&mut server, 4);
        join(&mut server, centre.as_vec3());
        let kiln = server.content.blocks.expect("base:pit_kiln_fired");
        let at: Vec<u32> = (1..=200).filter(|_| server.seek_work(1, centre, kiln)).collect();
        assert!(at[0] <= 4 && at.windows(2).all(|w| w[1] - w[0] <= 9) && (25..80).contains(&at.len()), "{at:?}");
        let stone = server.content.blocks.expect("base:stone");
        assert!(!(0..100).any(|_| server.seek_work(1, centre, stone)));
    }

    /// Plain stone by hand gives no geode, creative players find nothing, and what a player
    /// set down hides nothing (`break_loot` asks only of natural cells).
    #[test]
    fn nothing_is_found_where_none_could_be() {
        let mut server = crate::test_server();
        let centre = pen(&mut server, 4);
        join(&mut server, centre.as_vec3());
        assert!(found(&mut server, "base:stone", None, 500).is_empty());
        assert!(found(&mut server, "base:oak_planks", None, 500).is_empty());
        server.players.get_mut(&1).unwrap().allow_flight = true;
        assert!(found(&mut server, "base:oak_leaves", None, 500).is_empty());
        assert_eq!(server.finds.iter().count(), 5);
    }

    /// A file a find could not come from is refused, naming it.
    #[test]
    fn a_find_that_could_never_come_is_refused() {
        let server = crate::test_server();
        let load = |source: &str| Finds::load(&[ContentFile { package: "base".into(), name: FILE.into(), source: source.into() }], &server.content);
        for bad in [
            r#"(finds: [(name: "x", title: "X", from: ["leaves"], chance: 0.0, by: 10)])"#,
            r#"(finds: [(name: "x", title: "X", from: ["leaves"], chance: 0.1, by: 10, first: 10)])"#,
            r#"(finds: [(name: "x", title: "X", from: ["nowhere"], chance: 0.1, by: 10)])"#,
            r#"(finds: [(name: "x", title: "X", from: ["leaves"], chance: 0.1, by: 10, loot: [(item: "no_such")])])"#,
        ] {
            assert!(load(bad).is_err_and(|e| e.contains("`x`")), "{bad} loads");
        }
        assert!(load(r#"(finds: [(name: "x", title: "X", from: ["leaves"], chance: 0.1, by: 10, loot: [(item: "stick")])])"#).is_ok());
    }
}
