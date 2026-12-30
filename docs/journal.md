# The journal's data

Oct 7, 2026. What the server records for the journal screen (Mariano's draft 21): every kind
of thing a player can discover, each entry seen, studied or mastered. The interface draws
the screen from it; anything not found shows as a shape in ink. Creatures' pictures are drawn from their own
bodies (`client/src/portraits.rs`, docs/ui.md), so a mod's have theirs too.

## Shape

`voxmar_engine::journal`:

- `Page`: Animals, Monsters, Bosses, Breeds, Plants, Fish, Biomes, Places, Sky, Ores,
  Collection, Music, Books, Discoveries (`Page::ALL` in that order).
- `Entry { page, name, stage, count, found }`: `name` is the content name (`base:deer`,
  `base:poppy`, `base:forest`); `stage` is `Seen`, `Studied` or `Mastered`; `count` is
  kills, catches, picks or blocks mined since; `found` is the world tick it was first found.
- `Journal`: a player's entries, with `get(page, name)`, `found(page)` and `entries()`.

The server sends `ServerMessage::Journal { entries }`: every entry on joining, then each
one that changes. The client keeps them in `LocalPlayer::journal`. Entries are saved in the
player file.

## What finds an entry

| Page | Seen | Counted |
| --- | --- | --- |
| Animals, Monsters (and spirits) | within `seen_within` blocks (3), body in plain view from the eyes | each kill |
| Fish | a catch, or within `seen_within` blocks (3) in plain view | each catch |
| Plants | a flower, herb or fungus picked, a crop harvested | each pick or harvest |
| Ores | an ore, gem or natural rock mined | each block |
| Biomes | standing in it | |
| Places | standing in a settlement | |
| Discoveries | a find in ordinary work | each time |
| Collection | a creature's drop on a kill | each item dropped |

`seen_within` is a page rule in `core/journal.ron` (Animals, Monsters and Fish: 3.0;
load-checked to more than 0 and at most 64): a creature counts as seen only when the
straight line from the player's eyes to the middle of its body is that short and passes
no solid block, so a quest that asks to find animals means getting right up to them.

A new entry may teach a little, once (`pays` in `core/journal.ron`, a skill and its
experience): an animal 8 Hunter, a monster 12 Attack, a biome 12 Hunter (not the first, where
they woke), a town 25 Hunter. **Places** has the settlements a player has walked into
(`settlement:ID`; the client names them from the world's own map), and **Discoveries** the
finds of ordinary work (`finds.ron`, docs/first-days.md), counted each time. The client marks a
new entry on the pages `celebrations.ron` lists, and every find, with a short moment
(`hud/celebrate.rs`): the server's first Journal message after joining is what they had, and
what comes after it is news (`LocalPlayer::found`).

Bosses are seen and slain as creatures are, on their own page (docs/bosses.md).
Breeds, sky, music and books have pages and rules but no events yet; `Server::discover(player, page, name, times)` and `Journal::study` are the
hooks for the systems that will fill them.

## Stages

`core/journal.ron` sets the counts at which an entry is studied and mastered per page:
ten and a hundred kills for monsters (the weak style, then the drop table), catches for
fish, picks for plants, 25 and 250 blocks for ores. Pages without counts stay seen until
something studies them (a codex instrument, a book).
