//! Looking for places (`/locate`) away from the server's tick. A look over kilometres of land
//! plans the rivers and settlements it crosses: up to 270 ms for one question on a 24-core
//! machine, five ticks, and more on a smaller one. Made in the tick, one admin's question
//! stopped the world for every player on it.
//!
//! One thread looks, one question after another, so answers come in the order they were
//! asked. It is made at the first question and ends with the server.

use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender, unbounded};
use voxmar_engine::block::BlockRegistry;
use voxmar_engine::glam::IVec2;
use voxmar_engine::lang::Words;
use voxmar_worldgen::Overworld;

use crate::commands::{Reply, Source, compass};

/// What a player looks for.
pub(crate) enum Sought {
    Biome(String),
    Gorge,
    /// Of an ore or vein named so, or any.
    Ore(Option<String>),
    /// Of a size, or any.
    Settlement(Option<String>),
}

/// The nearest of something to a place, within so many blocks.
pub(crate) struct Search {
    pub what: Sought,
    pub from: IVec2,
    pub radius: i32,
}

/// Who asked, how the command is used, and what came of it.
type Found = (Source, String, Reply);

/// Held by a test that wants no question answered yet.
#[cfg(test)]
type Held = Arc<std::sync::Mutex<()>>;

struct Asked {
    land: Arc<Overworld>,
    blocks: Arc<BlockRegistry>,
    who: Source,
    usage: String,
    search: Search,
}

#[derive(Default)]
pub(crate) struct Searches {
    /// The thread's, once made.
    thread: Option<(Sender<Asked>, Receiver<Found>)>,
    #[cfg(test)]
    held: Held,
}

impl Searches {
    pub fn look(&mut self, land: &Arc<Overworld>, blocks: &Arc<BlockRegistry>, who: Source, usage: String, search: Search) {
        #[cfg(test)]
        let held = self.held.clone();
        let (asked, _) = self.thread.get_or_insert_with(|| {
            let (asked, questions) = unbounded::<Asked>();
            let (answers, found) = unbounded();
            let look = move || {
                for asked in questions {
                    #[cfg(test)]
                    drop(held.lock());
                    let reply = asked.search.look(&asked.land, &asked.blocks);
                    if answers.send((asked.who, asked.usage, reply)).is_err() {
                        break;
                    }
                }
            };
            if let Err(e) = std::thread::Builder::new().name("searches".into()).spawn(look) {
                tracing::error!("cannot look for places: {e}");
            }
            (asked, found)
        });
        if asked.send(Asked { land: land.clone(), blocks: blocks.clone(), who, usage, search }).is_err() {
            // The thread is gone (it says why): the next question makes another.
            self.thread = None;
        }
    }

    /// The next answer that has come.
    pub fn found(&mut self) -> Option<Found> {
        self.thread.as_ref()?.1.try_recv().ok()
    }

    /// Keeps the thread from looking until this is let go.
    #[cfg(test)]
    pub fn hold(&self) -> std::sync::MutexGuard<'static, ()> {
        // The lock outlives the guard: a test's server, and this, live to the end of the run.
        let held: &'static Held = Box::leak(Box::new(self.held.clone()));
        held.lock().expect("no test panicked holding it")
    }

    /// Waits for the next answer.
    #[cfg(test)]
    pub fn next_found(&self) -> Found {
        self.thread.as_ref().expect("something was asked").1.recv().expect("the thread answers")
    }
}

impl Search {
    fn look(&self, land: &Overworld, blocks: &BlockRegistry) -> Reply {
        let (from, radius) = (self.from, self.radius);
        let away = |reply: Words, offset: IVec2| {
            let offset = offset.as_vec2();
            reply.with("distance", Words::text(format!("{:.0}", offset.length()))).with("way", compass(offset))
        };
        match &self.what {
            Sought::Biome(name) => {
                let id = land.biomes().id(name).or_else(|| land.biomes().id(&format!("base:{name}")));
                let full = id.map_or(name.clone(), |id| land.biomes().get(id).name.clone());
                let biome = Words::Own(voxmar_engine::lang::def_key("biome", &full), name.clone());
                let Some(at) = land.locate_biome(name, from, radius) else {
                    return Err(Words::key("command.error.biome_not_near").with("biome", biome).with("radius", Words::text(radius)));
                };
                let here = (at - from).as_vec2().length() < 1.0;
                let reply = Words::key(if here { "command.locate.here" } else { "command.locate.biome" }).with("biome", biome).with("place", format!("{} {}", at.x, at.y));
                Ok(away(reply, at - from).with("tp", format!("/tp {} {}", at.x, at.y)))
            }
            Sought::Gorge => {
                let at = land.locate_gorge(from, radius).ok_or_else(|| Words::key("command.error.gorge_not_near").with("radius", Words::text(radius)))?;
                let reply = Words::key("command.locate.gorge").with("place", format!("{} {}", at.x, at.z)).with("water", Words::text(at.y));
                Ok(away(reply, IVec2::new(at.x, at.z) - from).with("tp", format!("/tp {} {} {}", at.x, at.y + 1, at.z)))
            }
            Sought::Settlement(size) => {
                // Nearest first, planning only the squares nearer than the answer.
                let s = land
                    .nearest_settlement(from, radius, |s| size.as_ref().is_none_or(|size| *size == s.size))
                    .ok_or_else(|| Words::key("command.error.settlement_not_near").with("radius", Words::text(radius)))?;
                let reply = Words::key("command.locate.settlement")
                    .with("name", Words::Name(vec![("en".into(), s.name.0.clone()), ("ja".into(), s.name.1.clone())]))
                    .with("culture", Words::Name(vec![("en".into(), s.culture.title.0.clone()), ("ja".into(), s.culture.title.1.clone())]))
                    .with("size", Words::key(&format!("settlement.size.{}", s.size)))
                    .with("place", format!("{} {} {}", s.centre.x, s.centre.y, s.centre.z));
                Ok(away(reply, IVec2::new(s.centre.x, s.centre.z) - from).with("tp", format!("/tp {} {} {}", s.centre.x, s.centre.y + 1, s.centre.z)))
            }
            Sought::Ore(name) => {
                let (at, block) = land.locate_ore(name.as_deref(), from, radius).ok_or_else(|| Words::key("command.error.ore_not_near").with("radius", Words::text(radius)))?;
                let reply = Words::key("command.locate.ore").with("block", Words::Block(blocks.def(block).name.clone())).with("place", format!("{} {} {}", at.x, at.y, at.z));
                Ok(away(reply, IVec2::new(at.x, at.z) - from).with("tp", format!("/tp {} {} {}", at.x, at.y, at.z)))
            }
        }
    }
}
