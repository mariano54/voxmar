# Textures: style guide

Every block, item and particle in Voxmar is drawn by a recipe (`assets/packs/*/recipes/*.ron`,
language in the `voxmar_texgen` crate docs), at 16×16 in the default pack. Voxmar HD
(`assets/packs/voxmar_hd`, Settings → Video → Textures) is the same art at 32×32: `texgen`
draws each recipe twice as fine (`crates/texgen/src/scale.rs`), noise and stones in finer
steps and hand-drawn sprites smoothed along their stairs. HD has recipes of its own only
where twice the texels deserve another drawing (fish, glass and water),
so a fix to a recipe fixes both packs. This page is what every texture follows, so a thousand
of them still read as one hand.

## What it should feel like

Warm, lived-in, slightly storybook; crisp pixel art in Minecraft's language, drawn by us. A
player who knows Minecraft should know each block at a glance and never see its drawing. No
pixel of anyone else's pack is copied, traced or sampled; ideas are credited in
[INSPIRATIONS.md](../INSPIRATIONS.md).

Mariano's verdicts so far: fine soft noise is "too uniform, the features too tiny"; big
stylised shapes made stone and dirt "look terrible". The answer is in between, below.

## Rules

- **Clusters, not noise.** Texels belong to a shape: a clod, a chip, a leaf clump, a plate of
  bark, two to six texels across, each with a lit side and a shaded one. No per-texel grain on
  anything seen up close; it reads as static. Lone texels only as a deliberate speck.
- **Five or six shades** to a material, seldom more, about 0.3 of OKLab lightness from the
  darkest to the lightest in the ground and rock, up to 0.45 for what must glint (metal, gems,
  glass, wet things).
- **Hue shifts.** Shadows turn cool (towards blue-violet), lights warm (towards yellow). Leaves
  and grass are drawn in greys the climate's colour multiplies, and even those greys are cool
  in the depths and warm in the light.
- **Light from the top left**, on every block and icon: a raised thing is bright along its top
  and left and dark below and right; a hollow the other way round. No cast shadow longer than a
  texel or two: the game draws the real ones.
- **Outlines belong to the material.** An icon's outline is written `line` in a legend: texgen
  gives it a deep, cool shade of whatever it goes round, lighter on the lit side. Never black.
  Blocks have no outline.
- **Terrain is calm.** Ground, stone and sand stay low in contrast and saturation and close
  in value to their neighbours, so a hillside reads as one form. Strong colour and contrast
  are kept for what a player looks for: ores, flowers, fruit, fires, coins, doors.
- **Say what it is.** Things of one kind differ in shape, not only in colour: each metal's
  sword has its own blade, each cut of meat its own cut, each tree its own leaf and bark, each
  way a mineral grows (nugget, crystal, seam, gem, flake) its own ore.

## No visible tiling

- Every pattern wraps, but a wrapped pattern still repeats. So the ground, rock, wood and
  leaves seen most have several drawings (`variants.ron`), and each block shows one of them.
- Those drawings must meet. `variant: N` in a recipe draws its `base` again with everything
  that touches the edge kept as it is and the rest drawn anew, so any drawing runs on into any
  other: no cut cobbles, no grid of seams. A texture with other drawings is neither turned nor
  mirrored, so its light always comes from one side.
- Ground and rock go further: `sheets.ron` gives a block a drawing three or four blocks across,
  and each face shows its own piece of it by where the block is, so shapes as broad as a block
  run on over a cliff or a cave wall. Those are drawn in `recipes/sheets.ron`: large, quiet
  shapes a shade apart, since torchlight makes much of little; fewer marks than you think. The
  one-block texture stays for icons. Every piece is a layer of the array (below), so sheets
  are for what is seen by the hundred.
- With variants, what touches the edge does repeat with every block, so keep it plain: give a striking motif
  (a pebble, a knot) a `margin`, and keep broad noise faint.
- Boards run through some blocks and end in others (`Boards(through: …)`), so a plank wall has
  boards of many lengths.
- No big motif, no lone dark mark on every block, and never the same slanted shape mirrored
  both ways: that is a herringbone, which is what our first leaves were.

## Room for them

Graphics cards hold only so many textures at once (2048 on many), so `block_layers.rs` in the
client spends them with care: drawings alike share a layer, whatever lies over them (a fruit
tree's leaves are its plain cousin's), and a dyed block's colour is laid on by the shader, so
twelve rugs cost one. A test holds both packs to at least 300 free for mods. If a card does run
short, the sheets and other drawings go first (a warning in the log), and a block whose texture
finds no room at all shows a pink cross, with an error that names it. So draw a family in
greys and dye it, and add drawings where they are seen.

## Making things

- **Leaves, bark, rubble, moss, needles**: a `Scatter` of a few small hand-drawn sprites, the
  first strewn deepest, `rise` lifting the last into the light. A species is its sprites and
  its palette.
- **Stone, sand, earth**: a quiet `Paint` of broad noise in two or three middle shades, then a
  `Scatter` of flakes, chips or clods written as shade shifts (`+1`, `-1`), so they work on
  any palette.
- **Masonry and boards**: `Cells`, `Bricks`, `Boards`, with one lit lip and one dark joint.
- **Machines** are drawn on shared grounds (`machine/plate`, `machine/steel`, `machine/timber`,
  `machine/brick` in `machines.ron`): one metal for an age, wells dark along the top and lit
  along the bottom, a tier's colour in a band.
- **Plants** (32×32, `tools/plants`): a silhouette with air in it. A flower is a foot of leaves,
  stems you can see and a handful of blossoms four to seven texels across, set apart; a bush is
  bunches of leaves heaped back to front, lit from the top left. Leaves a little brighter than
  the grass they stand in, never emerald.
- **Bark** is broad plates a shade apart with few furrows: close up it is texture, and a post
  forty blocks off must still read as wood, not as scribble.
- **Fire** is one thing everywhere, from a torch in the hand to a furnace's mouth: a deep yellow
  heart low down (never near-white, which the glow turns pink), orange round it, and only the
  tips a darker orange (never dark red, which glows like blood). Its outline is broken: one
  tall tongue that leans, lower ones licking off it.
- **Icons**: a 16×16 `Grid`. Fill the slot (a texel or two of margin), one clear silhouette,
  a big form lit from the top left, then one or two details that say what it is. Palettes of
  three shades can be drawn with five: `fruit:1.5` is halfway between two.
- **Families** share a drawing and differ by palette only when they really are the same thing:
  tools are one template over the metals (`tools.ron`), woods one over their bark and timber.

## Checking

```bash
cargo run --profile iter -p voxmar_texgen -- export --out target/texgen/default
python3 tools/art/sheets.py land  target/texgen/default /tmp/land.png      # materials side by side
python3 tools/art/sheets.py walls target/texgen/default /tmp/w.png oak_leaves,dirt,cobblestone
python3 tools/art/sheets.py items target/texgen/default /tmp/i.png raw_,cooked_
```

`walls` lays each block 6×6 with its other drawings as the game does; `items` shows icons at
1×, 2× and 4× on a dark slot, and an icon that does not read at 1× is not done. Export with
`--pack assets/packs/voxmar_hd` (and give `sheets.py` the same `--pack`) for the 32×32 pack.
Then look in the game, at noon, at dusk and in a cave: shaders warm and darken everything.
Never commit a sheet with another pack's art on it.
