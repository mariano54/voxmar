//! Talking to a settlement's people (right click with nothing they want in hand): each calling
//! has something of its own to say and give (`wandering.ron`'s events for `townsfolk`): where
//! the ore lies, which way the next town is, whose hollow is under the old wood, a bowl of
//! stew on a first visit. What is said once is said once to a player in each town, and saved
//! with them, so walking out and in again gives nothing more. Whoever is at their work with
//! something to trade says so after (`villagers::trade_today`).

use voxmar_engine::lang::Words;
use voxmar_engine::wander::{Event, Line, Once, ResolvedNeed, ResolvedReward, Want};
use voxmar_protocol::{ChatKind, PlayerId, ServerMessage, TICKS_PER_SECOND};

use crate::Server;

/// Seconds before one just talked to answers the same player again, and before they say again
/// what they trade.
const ANSWERS: f32 = 1.5;
const OFFERS: f32 = 30.0;

impl Server {
    /// `player` talks to creature `id`: whether it is one of a settlement's people, who
    /// answered.
    pub(crate) fn talk_to(&mut self, player: PlayerId, id: u32) -> bool {
        let Some(town) = self.villagers.town_of(id) else { return false };
        let registry = self.content.wandering.clone();
        let Some(species) = self.creatures.live.get(&id).map(|c| c.species) else { return false };
        let ago = |seconds: f32| (seconds * TICKS_PER_SECOND as f32) as u64;
        let before = self.villagers.talked.get(&(player, id)).copied();
        if before.is_some_and(|(talked, _)| self.tick < talked + ago(ANSWERS)) {
            return true;
        }
        // What anyone there may say, then their own; the greeting is their own.
        let events: Vec<&Event> = registry.townsfolk(species).collect();
        let Some(&own) = events.last() else { return false };
        let Some(p) = self.players.get(&player).filter(|p| p.health.alive()) else { return false };
        let held = p.inventory.get(p.selected);
        let level = |skill| self.content.skills.level(p.skills.xp(skill));
        let (has_home, hurt) = (p.home_spot(&self.lit).is_some(), p.health.current < p.health.max);
        let told = |event: &Event, line: &Line| format!("{town:x}/{}/{}", event.def.name, line.name);
        let from = self.creatures.live[&id].body.position;
        let said = events.iter().flat_map(|&event| event.meetings[0].lines.iter().map(move |line| (event, line))).find(|(event, line)| {
            (line.once == Once::Always || !p.tallies.contains_key(&format!("told:{}", told(event, line))))
                && line.needs.iter().all(|need| match need {
                    ResolvedNeed::Skill(skill, at_least) => level(*skill) >= *at_least,
                    ResolvedNeed::Below(skill, below) => level(*skill) < *below,
                    ResolvedNeed::Home(want) => has_home == *want,
                    ResolvedNeed::Hurt => hurt,
                    ResolvedNeed::Holds(tag) => held.is_some_and(|h| self.content.blocks.def(h.item).has_tag(tag)),
                    ResolvedNeed::When(_) | ResolvedNeed::Struck(_) => false,
                })
                && line.gives.iter().all(|gift| match gift {
                    ResolvedReward::Prayer(_) => p.praying.points < self.prayer_most(player),
                    gift => self.has_to_tell(from, gift),
                })
                && line.wants.as_ref().is_none_or(|(want, count)| {
                    held.is_some_and(|h| {
                        h.count >= *count
                            && match want {
                                Want::Item(item) => h.item == *item,
                                Want::Tag(tag) => self.content.blocks.def(h.item).has_tag(tag),
                            }
                    })
                })
        });
        let words = match said {
            Some((event, line)) => Words::key(&event.key(&line.name)),
            None => {
                let meeting = &own.meetings[0];
                let greet = self.draw_for(player, crate::save::Draw::Greet)[0];
                Words::key(&own.greeting(meeting, ((greet * meeting.greets as f32) as u8).min(meeting.greets - 1)))
            }
        };
        if let Some((event, line)) = said {
            if let (Some((_, count)), Some(p)) = (&line.wants, self.players.get_mut(&player)) {
                let selected = p.selected;
                p.inventory.take(selected, *count);
                p.changed(voxmar_engine::traits::INVENTORY);
            }
            self.tally(player, "told", &told(event, line), 1);
            // For quests, as a wandering party's (`Met`, `Dealt`).
            if !line.gives.is_empty() || line.wants.is_some() {
                self.tally(player, "met", &event.def.name, 1);
                self.tally(player, "dealt", &format!("{}/{}", event.def.name, line.name), 1);
            }
        }
        if let (Some(who), Some(p)) = (self.speaker_name(id), self.players.get(&player)) {
            p.connection.send(ServerMessage::Chat { kind: ChatKind::Chat, text: Words::key("wander.said").with("who", who).with("text", words) });
        }
        if let Some((_, line)) = said {
            self.hand_out(player, id, &line.gives);
        }
        let offered = before.map(|(_, offered)| offered).filter(|&offered| self.tick < offered + ago(OFFERS));
        if offered.is_none() {
            self.offer(player, id);
        }
        let (tick, live) = (self.tick, &self.creatures.live);
        self.villagers.talked.retain(|&(_, id), _| live.contains_key(&id));
        self.villagers.talked.insert((player, id), (tick, offered.unwrap_or(tick)));
        true
    }
}
