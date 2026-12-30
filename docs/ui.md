# The interface

One visual system for every screen: what it is made of, how it is spaced, what its colours
mean and how it moves. A new screen is built from these parts; it should need no art and no
colour of its own.

Where it lives:

| | |
| --- | --- |
| `assets/packs/default/recipes/ui.ron` | the art, as text sprites, by palette |
| `client/src/ui/skin.rs` | the art's pieces (`Piece`), their slicing, the fonts |
| `client/src/ui/widgets.rs` | spacing, type, colours, and the widgets screens are built from |
| `client/src/ui/motion.rs` | movements: `Arrive`, `Bounce`, `RollUp` |
| `client/src/ui/presence.rs` | what opens and closes each screen, and what a closed one costs (nothing) |
| `client/src/ui/fit.rs` | the check that every text fits its box, in every language |
| `client/src/portraits.rs`, `hud/doll.rs` | creatures and the player drawn as pictures |

## The idea

A surveyor's kit: ink-blue slate in a brass trim for the things you use, parchment for the
things you read. The world stays the point, so the HUD has no boxes it does not need and is
quiet until something happens; then it says so with movement and colour before words.

## Materials

| Piece | For |
| --- | --- |
| `Panel` | a window: brass trim, studded corners, over a gradient (`widgets::panel`) |
| `Plate` | a window's nameplate, astride its top edge (`spawn_heading`, `spawn_plate`) |
| `Tray` | a recessed part of a window: a list, a picture, a page of settings |
| `Page` | parchment: the journal, a quest, a skill's guide. Words on it use `widgets::ink` |
| `Slot`, `SlotHover`, `SlotFocus`, `SlotReady` | an item's place: at rest, pointed at, chosen or dragged over, ready to make |
| `Button`, `Primary`, `Danger` (`…Hover`, `…Down`) | actions; one `Primary` a screen at most |
| `ButtonSelected` | the option chosen, edged in brass |
| `Tab`, `TabHover`, `TabOn` | the bar of screens |
| `Well`, `WellHover`, `WellFocus` | what is typed or dragged in |
| `Meter` with `BarHealth`, `Bar`, `BarGold`, `BarMagic` | health, progress of a thing, progress of a skill, prayer points |
| `BossFrame` with `BarBoss`, `BossStone`, `BossStoneSpent` | a boss's health, and where its fight changes (`hud/boss.rs`) |
| `KeyCap` | a key, beside what it does |
| `Tooltip` | dark glass over anything, its rim tinted by rarity |
| `Frame`, `Selection` | the hotbar and its chosen slot |

Pieces are drawn at two screen pixels a texel and nine-sliced, so corners keep their shape.
A pack redraws a piece by its texture's name; it keeps the size and slicing in `skin.rs`.

## Sizes

- The grid is the texel, `PX` (2 screen pixels at full size). Every length is a whole number
  of them.
- Spacing is a scale of five steps, `widgets::space`: `HAIR` (2) in a block of lines, `INNER`
  (4) inside small things, `GAP` (6) between things, `SECTION` (8) between groups, `OUTER`
  (12) inside a window.
- Type has two sizes: `BODY` for reading and `LARGE` for a title or the one number that
  matters (a boss's name, across the view as it is met, is the one thing twice that). Headings are told apart by colour, not by more sizes.
- An item is 16 texels in a slot of 20; small icons beside words are 8 or 9.
- Every screen fits a view of 1280×720 whole. Left on Auto, the interface grows with the window
  so the HUD takes about the same share of any screen (`ui::auto_scale`), and at any setting it
  is drawn at a scale that puts a whole number of the screen's pixels in each texel
  (`ui::sharp_scale`): between those, some stems and edges would come out a pixel fatter than
  others.

## Colours, by what they mean

| | on slate | on parchment |
| --- | --- | --- |
| words | `TEXT` | `ink::TEXT` |
| words beside them, less so | `SOFT`, `MUTED` | `ink::SOFT`, `ink::MUTED` |
| a heading; what is chosen; what is earned | `GOLD` | `ink::HEAD` |
| what the pointer is on, what is ready, what is focused | `ACCENT` (teal) | `ink::GOOD` |
| missing, refused, too high a level | `ERROR` | `ink::BAD` |

Rarity (`rarity_color`): common is plain, then green, blue, violet and amber. It colours an
item's name, its tooltip's rim and a light in its slot, and nothing else.

## States

- Pointed at: teal edge and a lighter face, at once. Pressed: the face sinks onto its lip.
- Disabled: faded to under half, and deaf to presses.
- Focused fields are ringed in teal with a blinking caret; Tab moves on.
- What cannot be done yet is shown faint with what it lacks in red, not hidden.

## Motion

Movement says where a thing came from and that a press was felt. It is short, eased, never
holds up the player and never moves what is around it (nodes are drawn moved, `UiTransform`,
not laid out moved).

- A screen rises 16 pixels into place in 0.16 s and falls away in 0.09 s; one screen in place
  of another swaps under the same scrim. The bar of keys drops from its edge.
- A tooltip stands against its slot on the side that covers least of the windows.
- An icon swells when its stack grows; a tooltip pops; a note slides in from its side.
- A level gained is the one grand moment: rays, a nameplate, motes and a jingle
  (`celebrations.ron`).
- Reduce Motion (Settings, Interface) puts everything straight where it ends up and stills
  the pulses.

## The HUD

Calm: health and the hotbar at the foot, the crosshair, the quests followed at the right, the
first in full and the rest a line each, receding while nothing in them changes. Loud when it matters: experience and what came into the pack slide in and
fade; a blow shows an arc toward who struck it and reddens the edges of the view; under a
third of health the heart beats and the edges pulse with it. Buffs are icons only; tips are
rare, and stand at the left, where nothing else does (the right is the hand's), or in the
corner under an open screen.

A boss has an entrance the first time it is seen near or struck: two dark bands, its name and
the line under it (`boss.NS.NAME.title` in a language file), three seconds and a half. Then its
bar, while the fight lasts, with a stone wherever its RON's `phases` change the fight. In any
fight, what was come upon (a land, a creature) waits to be announced until it is over.

## Pictures from the game's own models

`portraits` draws a creature's real body, posed, in a few tones with a dark outline
(lit warm from the upper left, cool in the shade, with a line of ink wherever one thing passes
before another) into a small image on the CPU: the journal's portraits (a shape in brown ink until found) and
the player in the inventory and on the character screen, wearing and holding what they wear
and hold. A picture is drawn once and kept; the player's is drawn thirty times a second, only
while a screen shows it.

## Checks

`cargo test -p voxmar_client` covers the scale, the motion, opening and closing, the feed and
the portraits. The gate opens every screen in every language and fails on a text that does not
fit. To see how a screen moves, `--clip SECONDS --clip-open SCREEN`. To look at one screen:
`--capture OUT.png` with `--inventory`, `--character`, `--journal
PAGE/ENTRY`, `--quests NAME`, `--recipes ITEM`, `--menu --tab NAME`, or `--screen
title|worlds|create|join|settings`.
