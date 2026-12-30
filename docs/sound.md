# Sound

What the game sounds like, where each sound is set, when it plays, and how to make or ask for
one. The code is `crates/client/src/mix.rs` (the mix), `mix/desk.rs` (what plays it), `sfx.rs`,
`sfx/events.rs`, `fight_fx.rs`, `ui/sound.rs`, `creature_sounds/` and `ambience/`.

## The aims

- **Every action answers.** A sound starts within a few milliseconds of what it is the sound of,
  and its loudest moment comes with the blow, the step or the click (tests hold steps and taps to
  0.13 s, blows to 0.09 s, a whoosh to within 0.05 s of its class's wind-up).
- **Layered.** A blow is a crack of contact, what struck, what was struck, and a weight under it;
  a break is its taps' own stuff giving way, then the pieces falling.
- **Never the same twice.** Three to six takes of whatever is heard often, never one twice running
  (`sfx::Turns`), each a little off its pitch and loudness.
- **One world.** Everything is a recording made to one loudness, heard through one mix with the
  place's own echo.

## Asking for a sound

| what | how |
|---|---|
| something a block does | `SoundCue::for_block(&world, block, Cue::Hit)`, `.at(pos)`, `.scaled(x)`, `.pitched(x)` |
| something that happens to the player or near them | `sfx::events::Event::new("heartbeat")`, the same shapes |
| a fight | `say("hit.slash", …)` in `fight_fx::react` (a swing in `whoosh`, by its stroke: `swing.sword.left`); a name not listed is heard as the name without its last part |
| the interface | `UiSound::Tab` |
| a creature | `CreatureSounds::push(CreatureSound { … })` |
| any clip at all | spawn `mix::Voice::new(category, clip, volume)`; nothing plays a sound another way |

A new event is a name in `sounds.ron`'s `events` (and in `sfx::events::EVENTS`, if the game itself
asks for it, so that leaving it out fails the launch).

## Events (`sounds.ron`, `events`)

| name | when |
|---|---|
| `equip.<kind>` | a weapon or tool stays in hand for 0.07 s: `sword`, `dagger`, `spear`, `axe`, `mace`, `bow`, `sling` (its class), else `pickaxe`, `shovel`, `hoe`, `sickle`, `shears`; `equip` for those without their own |
| `stow` | it is put away for something plain, or nothing |
| `armour.hide`, `armour.metal` | a worn slot changes (softer coming off) |
| `jump` | the player leaves the ground (over the ground's own `Jump`) |
| `land_hard` | a fall of over three blocks (over the ground's `Land`, itself louder and lower the farther) |
| `swim`, `water_out` | a stroke every 2.4 blocks; leaving the water off the ground |
| `heartbeat` | health under three tenths: every 1.15 to 0.7 s, louder the worse |
| `died` | the player falls |
| `fall.small`, `.medium`, `.large` | a creature finishes tipping over dead, by the volume of its body (under 0.12 and 1.2 cubic blocks) |
| `tread.heavy`, `tread.huge` | a footfall of a creature over 1.2 and 3 cubic blocks, over the ground's own step |
| `tree.creak.<size>` | a felled tree starts to go over (`small` under 6 logs, `medium` under 12, `large`), one to three seconds before it lands |
| `tree.crash.<size>` | it hits the ground, from the middle of its trunk; the logs and leaves themselves are quiet |

A creature's other steps are the ground's own (`Step`, or `Run` over 3.5 blocks a second), louder
and lower for a heavier one.

## Blocks (`families`, `materials`)

Each of the twelve families (a block's `sound`) has `step`, `run`, `land`, `place`, `hit` and
`break` (and may have `jump`); a building material (by a block's tags) has what it lists and takes
the rest from its steps, or from its family. A tap while mining is `hit`, four a second, each a
little higher as the block nears giving; the break answers them.

## Fights (`core/combat_fx.ron`, `sounds`)

| name | when |
|---|---|
| `swing.<class>` | a swing starts; loudest as the wind-up ends. The hand's own stroke is asked for after it (`held.ron`'s `heard`: `.left`, `.right`, `.overhead`), a flourish's louder and lower (`camera.flourish_swing`). `.overhead` is given for a sword's; the others fall back to the class's until given |
| `draw.bow`, `draw.sling` | the draw starts; `swing.bow`, `swing.sling` as it lets go |
| `whiff`, `miss` | a swing at the air; a blow that missed, from its side |
| `hit`, `hit.<style>` | a blow lands: `stab`, `slash`, `crush`, `ranged`, `magic` |
| `hit.<body>` | over it, what was struck (`struck`): `flesh`, `hide`, `shell`, `wood`, `plant`, `stone`, `spirit`, `slime`, `bone` |
| `beat`, `flourish`, `counter`, `unaware`, `kill`, `bleed` | over it, what kind of blow it was |
| `hurt`, `guard`, `blocked`, `perfect`, `dodge`, `stagger` | the player's side of it, and a creature reeling |
| `tell.<name>` | a wind-up, loudest `peak` seconds in, as the blow lands; from where the creature is |
| `shot.thud`, `.clatter`, `.thock`, `.stick` | a stone or an arrow arriving, in a body or the ground |

## Interface (`sounds.ron`, `interface`)

`click` and `item` (and `split`) are the taps of the set the player chose; the rest are their own:
`hover` (the pointer comes onto a button; very soft), `open`, `close`, `tab` (straight from one
screen to another), `quest_pick`, `quest_step` (an aim met with others to go), `discovery` and `find`
(their moments on screen, `hud::celebrate`), `refuse`, `fired`, and the jingles `quest_done`, `quest_claim`, `level_up`,
`level_milestone`, `capstone_done`.

## The mix (`sounds.ron`, `mix`)

- **Bands.** Every clip we ship, as the game plays it with every volume at 100%, is heard at a
  loudness (RMS of its loudest 50 ms, dBFS) inside its kind's band. Tests measure them all;
  `VOXMAR_MIX_LIST=1 cargo test -p voxmar_client within -- --nocapture` lists them.
- **Voices.** Each kind has a cap; past it the voice heard least, then the oldest, makes room.
- **Presses.** The music dips under a jingle or a boss's voice; it and the ambience dip under a
  blow, as much and as long as the blow is loud; the music dips under thunder.
- **Distance.** Things that can be walked up to fade to nothing at their reach and are followed as
  the player moves; the air dulls what is far; each wall between (up to three) takes 28% of the
  loudness and most of the brightness, unless the sound finds a way over; the far ear hears it
  softer and up to 0.6 ms later; behind is a little duller.
- **Spaces.** What happens in the world echoes by the enclosure scan: `Wood`, `Indoors`, `Tunnel`,
  `Cavern`, or something of several; open land not at all. Under water everything is dulled to
  750 Hz.
- **Limiter.** The sum never passes 0.93 of full scale; the desk turns down what is coming a block
  (1.5 ms) before it arrives.

The desk runs on the audio thread, decoding each voice as it plays, so nothing is kept decoded.
`cargo test --profile iter -p voxmar_client what_the_desk_costs -- --ignored --nocapture` says what
it costs.

## Making clips (`tools/sfx`)

`make.py` makes every clip from the recordings in `sources.json`, by the recipes in `combat.py`,
`blocks.py`, `actions.py`, `ui.py` and `ambience.py`. The same recipe makes the same file. To add
one:

1. `find.py KEY "words"` looks for CC0 recordings on Freesound and fetches previews; `audition.py
   KEY` measures them and scores each against what `wants.json` says is wanted, and `--show` lists
   them.
2. Write a recipe: `@clip("base/sounds/…", takes, like=BLOW)` over a function of the take's number
   that cuts (`hit`, `whole`), shapes (`swell_to`, `struck`, `decay`) and puts together
   (`layers`). `make.py WORD` makes those whose path holds the word.
3. `audit.py PATH` prints each clip's length, attack, loudness and balance and flags what is likely
   wrong; `--sheet OUT.png` draws waveforms over spectrograms.
4. List it in the package's file, run the tests, and `credits.py`, which reads each recording's
   licence off its page and rewrites `sources.json` and THIRD_PARTY_NOTICES.md.

The jingles are ours (`tools/generate_jingles.py`), and the music is README's.
