# The hands and what they hold

Dec 29, 2026 (the AAA pass). The player sees their own hands: low-poly, with a pixel skin and
fingers, in the sleeve their shirt gives them, gripping a modelled sword, axe or bow, a block
on an open palm, or food between finger and thumb. Before this a tool was its icon given
thickness, floating, and the empty hand three cubes.

## What is drawn

| Held | Drawn as |
| --- | --- |
| A weapon or tool | its own model, in the hand; the left hand on a spear's shaft too, a bow in the left and the right on its string with an arrow |
| A block | a small cube on the open palm |
| A drink | its icon, tipped up at the mouth a swallow at a time as it is drunk (`drink`) |
| Any other item | its icon given thickness, between finger and thumb; the icon's near-black ring takes a deep shade of what it borders, so nothing held has a black border (`unringed` in `items.wgsl`) |
| Nothing | both bare hands: the right at rest, the left up as they fight |
| A shield worn | on the left arm, unless what is held takes both hands |

The same models lie on the ground when dropped and are in other players' hands. What a sling or a
bow looses flies as a model too (`missiles`).

## The models

`tools/models/held` makes them: Python run in Blender (`blender -b --factory-startup -P
tools/models/held/build.py`, `-- NAME... --sheet DIR` for some, with renders to look at),
writing `assets/models/held/NAME.glb`. The same scripts write the same bytes.

- `kit.py`: a mesh is built of lofts and flat faces, each with its own patch of an atlas at one
  texel size (6.5 mm, so a hand is about 14 texels across). A painter is asked for every texel's
  ramp and shade by where it lies on the model; what is hidden round a texel is baked into its
  shade (rays against the model), which is what grounds fingers and guards.
- A skin holds no colours: red is the **ramp** (metal, wood, skin, ...), green the **shade** (0 to
  7). A **palette** in `held.ron` says which run of colours each ramp takes. So one sword is iron,
  bronze or copper, and a hand is its player's own skin and shirt (`player_look.ron`'s, by name).
- Gloves and a coat worn colour the hand and the sleeve (`clad`).
- `hand.py`: the right hand, gripping the Y axis at its origin; the left is it mirrored. Its poses
  (`grip`, `fist`, `loose`, `hold`, `pinch`) are morph targets over the same corners, as a bow's
  draw, a sling's swing and shears' closing are.
- `weapons.py`, `tools_.py`: one shape a class for metal, one knapped and lashed for flint and
  stone. Empty nodes name places: `edge0` and `edge1` (what leaves the ribbon), `nock0` and
  `nock1`.

A new tier is two lines of `held.ron` (its ramp, its palette) and a line for each item. A pack may
replace a model with its own `models/held/NAME.glb`.

`held/glb.rs` reads them: one mesh of loose triangles, morph targets, the PNG inside and named
nodes. It is small on purpose, to be made one with the creatures' loader.

## Drawing (`render/models.rs`)

Every model's corners are in one storage buffer and every skin in one atlas, read once. A thing
drawn is one short draw between two of its poses, lit as the terrain is, with a key light from
over the eye's shoulder so its facets read in any light, and polished ramps catching the sky and
sun. What is in the player's hand is placed in the camera's axes by the shader itself, so it
never trails the view by a frame, with a field of view of its own (`view_model.wgsl`: 60 degrees,
so a wide view or a sprint does not stretch it) and its depth squeezed into the last tenth before
the near plane: it sorts among itself and no wall cuts it. It casts no shadow. It takes the sky
and block light at the player's eye, eased, and a light carried (`held_light:N`) lights it and
what is around it.

## Moving (`held/motion.rs`)

The hand is placed by its grip: where it is, where the `tip` of what it holds points and which way
its `edge`, and so the knuckles, face. Everything is in layers:

1. A stance: rest, sprint, guard, eating, eased between.
2. A clip over it: a blow or a stroke at a block, along a smooth curve (a cubic through its keys
   that never swings past one) from **wherever the hand is**, so nothing ever jumps.
3. Laid over both: the breath and the step, the lag of the hand behind a turning view (a spring,
   so it swings past as the view stops), a lift as the player falls, a dodge, a flinch, the place
   nudge, a bite, and a thing put away before another comes up.

**The server's timing is the truth.** A clip's key at `t: 0` is the blow, and lands when the blow is
judged: the weapon class's wind-up (`combat.ron`) after the click, or for a click held for the beat
as long as the beat is off, the hand drawing back meanwhile. A shot's is when its string is let go.
Keys before it are shares of the wind-up, after it seconds.

- **Blows follow one another.** A sword slashes to the left, and holds there, ready, until its
  next beat has passed; the next blow comes back from there; the one that spends the pips is a cleave from
  overhead. Left alone the hand goes back to rest and starts over.
- **A blow is heard the way it goes.** A clip's `heard` (`left`, `right`, `overhead`) names its sound,
  `swing.sword.left` (docs/sound.md); a flourish's is louder and lower.
- **Its ribbon** (`render/trails.wgsl`) is a bright line along the far end's path with a breath of air
  under it, a crescent that thins to nothing behind, in the colour of the metal that swings, a
  flourish's gold.
- **A blow drags.** Going through a creature it slows (`bite`) until the server answers, at most
  0.035 s; then the hit-stop holds it.
- **A stroke at a block meets its tap** (`Target::next_tap`, three a second): the sound, the chips and the
  pick land together.
- An arm runs from the wrist toward its elbow (`held/rig.rs`), bending as a wrist does, so a hand may
  be put anywhere by data and its arm follows.

## Data: `held.ron` in a texture pack

`assets/packs/default/held.ron` (Voxmar HD builds on it) says all of it, with its own notes at the top. A
pack's own entries replace those of the packs below part by part, and the game logs which: the body's
motion, a move, a kind by its `tag`, a model by what it is `of`, a ramp or a palette by its name.
Kinds are matched against the held item's tags in order; one that has no model is held only as a
kind that says how an icon `sits`, else as a block or `sprite`. Every number is checked at launch
(`Book::finish`); anything wrong is a warning, and then no hand is drawn (the tests hold the
shipped file to this).

## Tests and the gate

- `held/tests.rs`: every weapon and tool has a kind and a model; at rest everything is low, right
  and clear of the crosshair at 4:3, 16:9 and 21:9; every edged blow crosses the crosshair as it is
  judged at 30 and 240 frames a second; swings are nearest their blow then, and come back to rest at
  20, 60 and 480; combos, drag, freeze, taps, lag, dodge and flinch; a later pack; a broken one.
- `VOXMAR_HELD_PREVIEW=DIR cargo test -p voxmar_client held_sheets -- --ignored` (with
  `VOXMAR_HELD_ONLY=sword,bow`) writes contact sheets of every stance, blow and stroke without a
  GPU, through the same maths and models.
- In the game, a whole fight: `--capture OUT --clip 4 --play "0.1 left, 0.63 left, 1.5 right 0.8, 2.6
  dodge-left, 3 parry 5"` with `--face-creature` (README.md, "Client flags"; `parry` raises the guard
  just before the nearest creature's blow). It keeps to the clock, and says at its end if it could not.
- Or simply: `--capture OUT --hold iron_sword --command "/give iron_sword" --press left --repeat
  --clip 2.4`.
- The gate's `held` step shoots the empty hand, a sword and a block in the open and a sword in a
  sealed box; the `weapon` and `strike` steps watch the first swing and the first punch in the hand
  on a fixed 1/60 s clock (`HeldClock`): nearest their blow within a frame of the wind-up, back to
  rest, answered by the server, and drawn with every model of the hands.

## Where it is on screen

At rest a hand holding something, with its sleeve, takes the lower right: from about 62% of the
width and 50% of the height to the corner, at 16:10 (a blade reaches up to 30% of the height at
about 65% of the width). A shield, a bow or the empty left hand takes the lower left as far as 22% of
the width, below 70% of the height. The interface's lasting panels belong elsewhere.
