# Creature models

29 December 2026. How a creature gets a modelled body: a low-poly mesh on a skeleton, in a
pixel skin, with keyframed clips. The models are `.glb` files under
`assets/models/creatures/`, built from source by the scripts in `tools/models/`. A species
without one keeps the body made from its plan (docs/creature-data.md), so models come one
at a time.

| Where | What |
| --- | --- |
| `tools/models/species/<name>.py` | One animal: its shape, how its skin is painted, its palette. `make()` returns a `Model`. |
| `tools/models/family/` | What kin share: skeleton, body, clips. `canine` (wolves, foxes), `ursine` (bears), `hoofed` (deer, boar, cattle, sheep, horses), `leporine` (rabbits, hares), `feline` (cats), `rodent` (mice, squirrels, beavers, hedgehogs), `sprawl` (lizards, crocodiles, tortoises), `frog`, `bird` and `songbird`, `winged` (bats, moths), `arachnid` (crawlers, the Rootmother's legs), `sixfoot` (beetles, crabs). `hide.py` paints short coats. |
| `tools/models/kit/` | The kit: `rig` (skeletons, a pose's channels, legs solved to their feet), `geom` (lofts, limbs, tufts), `free` (skeletons that are no four-legged beast's), `parts` (eyes, ears, paws, hooves, horns), `skin` (charts, brushes), `anim` (tracks, gaits), `actions` (what every four-legged animal does), `export` (Blender, then the file packed). |
| `engine/src/creature/rig.rs`, `pose.rs`, `coat.rs` | Reads a `.glb` into plain data; poses it; paints its skin in an individual's coat. No Bevy types. |
| `client/src/creature_rig.rs`, `creature_anim.rs` | The meshes, materials and skins; which clips play and how they mix. |
| `creature_rig.wgsl`, `creature_light.wgsl` | Flat faces, lit by the sun with its shadows, the sky and block light as the ground is. |

## Building and looking

```bash
blender -b --factory-startup -P tools/models/build.py -- wolf fox   # or: all
python tools/models/preview.py wolf --turn turn.png                 # eight views round it
python tools/models/preview.py wolf --clip gallop --out gallop.png  # a cycle's contact sheet
python tools/models/preview.py wolf --clips --frames 6 --out all.png
python tools/models/preview.py wolf --clip bite --video bite.mp4    # in time (ffmpeg)
python tools/models/preview.py wolf --turn t.png --colours 44,44,48/70,70,74/42,42,46 --plain
```

`build.py` needs Blender (5.3 was used) and writes the same file each time. `preview.py`
needs only numpy and Pillow: it reads the `.glb` as the game does and draws it itself, so
it judges the file that ships. `--out DIR` before the names of `build.py` writes elsewhere.

In the game's own light, a creature by itself on a bare floor, doing what is asked (README,
"Client flags"; `client/src/studio.rs`):

```bash
voxmar --capture wolf.png --studio wolf:idle --view 135,-8,5
voxmar --capture fight.png --studio wolf:warn+attack+hit+death --view 120,-8,6 --clip 7
```

## Conventions

- **Axes and scale.** The game's: feet at the origin, Y up, facing −Z, one unit a block.
  (Blender's file is Z up, facing +Y; the exporter turns it.) Model an animal at the size of
  its box in `creatures.ron`; genes scale it. `body.rig_scale` draws a shared model larger or
  smaller.
- **Triangles.** 400 to 1,300, 2,200 the most, 2,600 for the Rootmother (a test). Flat faces are the style: put an
  edge where the form turns.
- **Texels.** 32 a block, as Voxmar HD's blocks. Charts are laid straight on along each axis
  and snapped to one grid (`kit.skin.Skin`), so rows of pixels run on from part to part. An
  eye is a `decal`: its own few pixels on a flat piece.
- **Shade.** A texel is a palette slot and a step of light (`steps`), not a free colour.
- **Bones.** `root`, `pelvis`, `spine1`, `spine2`, `chest`, `neck1`…, `head`, `jaw`, `lids`,
  `ear_l`, `ear_r`, `tail1`…; a leg is `fl_`, `fr_`, `hl_` or `hr_` with `scapula` (fore
  only), `upper`, `lower`, `foot` (hock or wrist to the toe joint), `toe`. The game finds the
  neck, spine, tail and ears by these names. `lids` grows to close the eyes. A `FreeRig` has
  whatever bones it needs besides, each with its own channels (`wing1_l.roll`), and any even
  number of legs, or none.
- **Glow.** A slot's `glow` (0 to 1) shines by itself in the dark and blooms: an eye, a
  crystal, a wisp's heart. It lies in the skin's alpha.
- **Colours.** Slots `of: 0`, `1`, `2` are the species' `colours` in `creatures.ron`, times
  a `tint`; `rgb` slots (eyes, nose, teeth) never change. A gene's `Colour` changes what is
  drawn in it, a `Plain` coat keeps `plain` of each tint, and a gene's markings (dorsal,
  saddle, spots, blaze, socks, …) are laid by where on the body a texel lies.

## Clips

Loops unless said. A model needs `idle` and `walk` (or `fly`), and a clip with a `strike` if it attacks;
the rest are used if they are there.

| Clip | When |
| --- | --- |
| `idle` | Standing. |
| `look`, `sniff`, `shake`, `paw`, `stretch` (once) | Now and then, standing about. |
| `howl` (once) | As it calls to its kind. |
| `walk`, `trot`, `gallop` | By pace: it changes gait midway (geometrically) between their own paces, `stride / seconds`. |
| `fly`, `glide`, `land` | In the air (style `Flier` or `Drifter`, which need `fly`): beating, wings still, coming down. A bird that only walks flutters in `fly` down a drop. |
| `stalk` | Creeping (`Pose::Crouched`). |
| `turn_l`, `turn_r` | Turning on the spot; `turn` is the radians a cycle goes round. |
| `eat`, `sleep`, `alert`, `warn` | `Pose::Grazing`, `Resting`, `Alert`, `Warning`. |
| `bite`, `gore`, `claw`, `ram`, `cast`, or a boss move's name (once) | A blow: by the move, else by its style (stab: bite, gore; slash: claw; crush: ram, gore; magic: cast). |
| `flinch_l`, `flinch_r` (once, `additive`) | Struck, on that side; laid over whatever it does. |
| `stagger` | Staggered. |
| `rear`, `wake` (once) | A boss between its phases; and the first time it is seen to rise. |
| `death_l`, `death_r` (once) | Killed, falling to that side; `landed` is when it meets the ground, which comes at the species' `death.fall`. |

What the file says of each clip (`asset.extras.voxmar.clips`; `meta` in the scripts):

- A gait gives its `stride` in blocks and each foot's `falls`: when in the cycle it comes
  down, and how much of it it stays. While it is down a foot goes back exactly as fast as the
  body goes on (a test), and the game holds it there besides (`Animator::plant`).
- An attack gives `strike` and `recover`. Up to `strike` plays over the wind-up however long
  it is, so the deepest of the coil, the tell to dodge by, belongs just before it, and the
  blow just after; from `recover` on plays over the creature's recovery. One that `runs` (a
  charge) goes on in its gait once it has struck out, for as long as the server moves it.

`asset.extras.voxmar.some` names bones only a share of the animals have, and no young: a
stag's `antlers`.

## Adding a species

1. **Of a family that is there** (a jackal, a goat): copy its nearest kin's
   `species/*.py`, change the shape and the paint. The clips come with the family, sized to
   its legs.
2. **A new family**: a skeleton (`Rig`, with `r.leg` for legs), a body (`Mesh.loft` through
   `section`s, `limb`s, `parts`), a `Carriage` for `kit.actions.rest`, its gaits
   (`actions.walk`, `trot`, `gallop`) and what only it does, as `Clip`s of keyed channels
   (`kit.rig.CHANNELS`).
3. Build, look at the turntable, then at each clip's sheet: does it read as a black shape?
   do the feet stay put? is there a moment held before the blow? Then in the game.
4. In `creatures.ron`, `body: (…, rig: "name", colours: […])` with the colours the skin was
   drawn in first.

A mod may instead bring any `.glb` with one skinned mesh, linear keys and an image: without
`voxmar` extras its clips must still be `idle` and `walk` with a stride, so export from
Blender and add the extras (the `slots` image is optional; without it genes do not tint it).

## How it moves in play

`creature_anim.rs` mixes by weight, one clip growing over the rest: 0.07 s into a blow, 0.16
into a gait, 0.55 to lie down. Over the mix: the flinch, the head turned to what it watches
(half by the head, half along the neck), the back bent into a turn, the tail on a spring
after the body's turns, then each foot that is down held where it fell. A creature going
one way and facing another (a wolf circling its quarry) turns its body along its way and
its head to its quarry (`creatures::drift`). A hit-stop holds all of it.

- **Hops.** The server lifts a hopping body itself, hop by hop; the clip's phase follows the
  hop (`Frame::hop`), so a hopper's gait clips rise only a little of their own.
- **Leaps.** Going up a step or down one, it holds its gait's longest stretch, then gathers.
- **At arm's length.** A body reaches out of its box, and the server lets the box come right
  up to the player; so a model is drawn back until its front is clear of the eye
  (`creatures::stand_off`), or a bite would come from behind the camera. It is hidden only
  when the eye is truly inside its skin (`rig::contains`).
- **Slopes.** A body on four feet or more pitches and rolls with the ground under its fore
  and hind feet and its sides (`creatures::lie_on`, at most 0.52 rad), and each foot then
  goes up or down to the ground beneath it (`Animator::find_ground`).
- **Far off.** Its bones move every frame within 18 blocks and less often beyond, by how large
  a step shows (`creatures::animated_every`); one out of sight every eighth. Its
  shadow goes past 44 blocks.
- **Young** have no antlers or horns that only some have, and a head a fifth larger.

## What wears one

Every creature but the people (below; the shambler and the hollow warden go with them):

| Family | Species |
| --- | --- |
| `canine` | wolf, scarred wolf, hound, fox, arctic fox, fennec, badger |
| `feline` | lynx, snow leopard |
| `ursine` | brown bear |
| `hoofed` | red deer, white stag, frost stag, reindeer, gazelle, mouflon, mountain goat, aurochs, bison, wild horse, camel, capybara, wild boar, wild sow, bristleback, Old Tusk |
| `leporine`, `rodent` | rabbit, hare, moonhare; field mouse, red squirrel, beaver, hedgehog |
| `bird` | junglefowl, quail, pheasant, mallard, grey heron, macaw, sunwing |
| `songbird` | goldfinch, song thrush, crossbill, snow bunting, desert lark, parakeet, wagtail, swallow |
| `sprawl`, `frog` | ember salamander, sand lizard, crocodile, tortoise; common frog, toad |
| `arachnid`, `sixfoot` | cave crawler, brood crawler, Rootmother; crystal beetle, shore crab |
| by themselves | cave bat, glimmer moth, wisp, sporeling, lumen snail, garden snail |

A bird's wings are made twice, folded on its flank and open, and each clip shrinks one of
them away, so neither has to be a compromise.

## People

Players, villagers and the monsters in a person's shape are one skeleton, one body and a
wardrobe of pieces: `assets/models/people/person.glb`, built by `tools/models/people/`
(`blender -b --factory-startup -P tools/models/build.py -- people`). Everyone is a mesh cut
from it for them, one draw each, on one skin all share.

| Where | What |
| --- | --- |
| `people/frame.py`, `body.py`, `hair.py` | The skeleton and the body's measures; the body, hands, head and face; hair and beards. |
| `people/clothes.py`, `folk.py`, `armour.py`, `tools.py`, `monsters.py` | What is worn and held, a function a piece; the shambler and the hollow warden, whole bodies that are a piece. |
| `people/paint.py` | The palette, and brushes for flesh, cloth, hide, mail, scales, plate. |
| `people/clips.py`, `works.py`, `fights.py`, `haunts.py` | Getting about and idling; resting, talking, working; fighting, being hurt, leaping, swimming; how the dead move. |
| `people/look.py` | Draws them without Blender, for making them: `look.py --wear tunic,trousers,boots,hair_short --turn t.png`, `--clip walk --view side`, `--face f.png`, `--dye shirt=96,120,160`. |
| `assets/content/base/people.ron` | Who is dressed in what: figures (builds, hair, beards), each calling's choices for each place worn, its work, the piece for every item worn. |
| `engine/src/creature/people.rs` | A person's look by their calling, genes and seed, or a player's by their name and gear; `tailor` cuts the body out of the wardrobe and fits it to the build. |
| `client/src/people.rs`, `person.wgsl` | The meshes and colours of those seen. |
| `client/src/villager_life.rs`, `figures.rs` | What a villager does where they stand; other players. |

- **Pieces and parts.** A part is a mesh of the file named `piece/part` (`tunic/sleeve_r`).
  `asset.extras.voxmar.pieces` lists the pieces and the parts each hides when worn: a
  tunic hides `body/torso`, a helmet `*/top`, which every hair style names what is above a
  hat's edge. So nothing pokes through, and what is hidden costs nothing.
- **Dyes.** The skin is not coloured: a texel is a colour of the palette and a shade
  (`slots`), and a palette colour is `of` a dye (shirt, trousers, leather, hair, hat, apron,
  skin, iris, metal, trim) times a tint. A person has a set of dyes of their own and one for
  each thing worn that brings its own, so one plate harness is copper or bronze. `shine`
  makes metal of it; past 1, a light.
- **Builds.** `tailor` moves the skeleton and swells the mesh by a build's shares (legs,
  trunk, shoulders, belly, …); the clips are turns, so they fit any build.
- **Manners.** A clip named `elder.walk` takes `walk`'s place for those whose manner is
  `elder`.
- **Hands.** `grip_r` and `grip_l` are where a hand closes: a haft runs through along the
  hand's −Z with its edge down. `shield` hangs on the left forearm. An arm that `hold`s keeps
  its fist on what the other wields, however it swings (the hollow warden's blade, a spear).
- **Work.** A clip's `hold` is the piece in the hand while it plays; `works` in `people.ron`
  picks the clip by what stands about them. The server says when they work, talk or rest
  (`Pose::Working`, `Talking`, `Resting`, `Eating`, `Trading`, `Cowering`); beds and seats are
  found by their tags. A clip marked `upper` is laid over whatever else they do: a bite at the
  table, a wave, a basket carried on some walks (`loads`). They cheer a monster struck down
  near them, and a child its treat.
- **Other players.** `PlayerView::busy` says a bite is being taken or a block broken: `eat` and
  `mine` over whatever their legs do.
- **Peoples.** `folk.py` has what the cultures wear that others do not; which people wears it
  is `dress` in `cultures.ron` (docs/settlements.md).
- **Faces.** `eyes` slide, `brows` lift, `lids` and `mouth` grow out from behind the face. The
  game blinks, turns the eyes before the head, and moves the mouth of one who speaks.

To dress a calling otherwise, change `people.ron`. To add a piece: a function in
`clothes.py` that begins it (`m.begin("sash", hides)`), shapes it with `trunk`, `arm`, `leg`,
`skirt`, `sheet` or `plate` (all given in how far they stand off the skin) and says what its
parts are painted as (`m.stuff`); add it to `EVERY`, look at it with `look.py`, build. A mod
may replace the file, or its `people.ron` may add callings and items worn in the pieces there
are.

```bash
voxmar --capture smith.png --studio smith:work --view 140,-8,5 --clip 3
voxmar --capture gown.png --studio villager@hanami:walk --view 140,-8,5 --clip 3
voxmar --capture ada.png --studio player/chainmail_coif,chainmail_shirt,iron_shield,stone_sword:attack --view 150,-6,5 --clip 3
```
