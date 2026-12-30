# The first days: Nomad and Farm

Oct 13, 2026. The first two ages are **Nomad** (age 1, ends when the Homestead Hearth is lit)
and **Farm** (age 2, ends when the Crucible Kiln is lit and Bronze opens). Mariano's ask:
at least thirty quests an age, an idea of the loop in the first few days, and a check that
a new player can tell what to do from the quest text, the recipes and play. Nomad had 35
quests and Farm 44 then (Oct 20: 64 and 105; `assets/content/base/quests.ron`;
`crates/engine/tests/early_quests.rs` keeps the floor at 30 and checks every name they use
exists).

What exists is what is written here; designed-but-unbuilt things (prayers, altars, the quern,
locked age chests, a sling) have no quest.

## The first hour, minute by minute (Dec 29, 2026)

Mariano's ask: the first hours fun and hard to put down. This is the first hour played as a
newcomer: the words and pictures on screen from captures of real spawns, distances from a census
of ten real worlds (`first_hour_census`, below), and times from the quest-book bot, which knows
the way, stretched three to five times for someone who does not.

### Before

| Minute | What the player does, sees and gets | What was wrong |
|---|---|---|
| 0:00 | Wakes facing north, whatever is there. Seed 1: a dead trunk a block from the nose, in a thunderstorm, already Soaked. Seed 7: a bush. | No view, no welcome. The land has fine ones: seed 1 stands on a cliff over the sea, behind the player. |
| 0:05 | Three quests at the side: Carry Log 0/4 (How: break oak log with flint axe or better), Look up Stone Pickaxe in the recipe viewer, Craft Campfire. | None says the first thing to do. The flint underfoot and the snag are explained in the eighth line of a page behind the L key. |
| 0:30 to 2:00 | Punches a tree ("Needs a Flint Axe or better"), opens the book, reads 570 letters, finds flint. | The first minute is a refusal. |
| 2:00 to 4:00 | Flint axe, four logs, one at a time. **Timber done, first reward, minute 3 or 4**: 60 Engineering experience, taken by opening the book, finding the gold quest and pressing Claim. | Four minutes to a first reward, and every reward costs a trip to a menu. Then nothing pinned says to make a table. |
| 4:00 to 12:00 | Table, flint pickaxe, stone, hard rock (median 16 blocks off), sand, grindstone, stone tools. | The best stretch: a tool every minute or two. But the upper half of every tree hangs in the air or wants a pillar. |
| 12:00 to 20:00 | A rabbit or fowl, a campfire, the first cooked meal, a sleeping bag. | First blows struck, but nothing strikes back unless a boar is picked on. Nothing anywhere says a blow can be dodged: the key is only in the settings. |
| 14:00 | The first night: three monsters at most, bats and crawlers. | Fair. |
| 20:00 to 40:00 | Cobblestone and clay for the hearth, coal (median 94 blocks to a seam), torches, the hearth lit. | Fifty blocks of digging in which nothing can surprise. A wolf is a wolf every time. New lands, animals and towns go by without a word. |
| 40:00 to 60:00 | The Farm rite asks for twenty quests: the book's side paths. | Plenty to do, all of it claimed from the book. Still hopping up every block of every hill. |

### Now

| Minute | What the player does, sees and gets |
|---|---|
| 0:00 | Wakes to the best view about, under a fair sky for nine minutes, with flint in the grass before them, the snag to one side and a thread of smoke ahead. A quiet chime: **New Land**, and its name. |
| 0:05 | One quest: **Flint and Stick**, Carry Flint 0/2, how, and the key to the book. |
| 0:20 to 0:40 | Two flint, a stick: the first quest done. **Y: take the reward**, coins, bread. |
| 1:00 | **The First Edge**: the axe made in the grid. It pays the flint and sticks for the pickaxe. Third quest pinned by itself: Timber. |
| 1:00 to 2:00 | The smoke: a stranger's camp, a fire to cook at, a chest with bread, twine, flint and six coins. |
| 2:00 to 4:00 | Logs, the table, and First Night and Stone in Hand pinned after it. Somewhere in here the first find: a bird's nest in the leaves or a pouch in the turf. |
| 6:00 to 12:00 | Stone tools, and with them **Steady hands**: the next tree cut at its foot goes over away from you, creaking, and comes apart in dust and leaves where it lies. |
| 12:00 to 20:00 | The hunt, the fire, the bed. The first creature to land a blow brings the one tip about dodging and guarding; Light on Your Feet has the player dodge two, Raise Your Guard take three on a shield. |
| 14:00 | Dusk, and whoever lit the fire you woke by comes out of the trees: sits down near you, says to keep it, and shares a lump of coal (four torches), half a supper and the one thing worth knowing about a fight. Stays about three minutes of the first dark. |
| 20:00 to 40:00 | Coal, torches, the hearth, with a geode, a pouch or a nest every few minutes of work, and every new animal, monster, land and town marked as it is met. |
| 24:00 on | From the second day, now and then something leads the pack (docs/creature-ai.md, "Leaders"): the fight that needs the dodge, and pays for it. |
| 35:00 to 50:00 | Hide boots made: **Sure-footed**, and hills are walked up rather than hopped up. |

The bot's own times are as they were: the lit hearth at 139 s (124 to 148 before) and the lit
Crucible Kiln at 408 s (382 to 416), 45 new things in its first three minutes. The opening
quests add reasons to do what it already did, not work.

### What lies near a real spawn

`first_hour_census` (server/src/spawn_kit.rs, ignored; `SEEDS=1,2`), ten worlds, blocks across the
ground to the nearest of each within 192, at the surface (coal and chests down to 40 under it):

| Log | Hard rock | Sand | Clay | Wild wheat | Coal seam | Coal sample | Copper sample | Locked chest | Village |
|---|---|---|---|---|---|---|---|---|---|
| 11 (45 at worst) | 16 (52) | 16 (27) | 19 (38) | 48 (131) | 94 (191) | 120 (none) | 160 (none) | 104 (none) | about 700 (148 to 908) |

Four to ten biomes lie within 300 blocks. So the first tools are a minute's walk apart, coal is
the first real outing, and a village a journey: the walk is never the stall.

### What makes it so

- **The opening** (`spawn_kit.ron`, server/src/spawn_kit.rs). `view` scores 32 ways round the
  spawn from the land's heights alone: ground rising in the face and close woods against it,
  distance in sight, a height on the skyline and water for it. New players wake facing the
  best, once worked out per run. The kit's flint lies before them and its snag four blocks off
  and to the side, and bushes and trunks close before the eyes count against a way. A new world also gets the `camp` (13 to 21 blocks off, ahead if the ground
  allows, else round about, out to 31 blocks; none if nowhere does: `camp_census`
  found one on each of the first twelve seeds, 8 to 26 blocks off and within 45 degrees of where
  the player looks: of the ways nearly as fine as the finest, one with the camp in it is chosen) and `fair` weather for its first nine
  minutes. An older save keeps its land and sky. No terrain changed.
- **One thread on the tracker** (`then`, docs/quests.md) and **rewards taken on the spot** (Y).
- **Finds** (`finds.ron`, server/src/finds.rs): a bird's nest in leaves, a lost pouch in turf,
  gravel or clay, a geode in rock (with a pickaxe), a hidden clutch in grass. A nest comes once
  in some 90 leaves (a felled tree in four or so), a geode in 120 stones, a pouch in 155 blocks
  of turf and a clutch in 160 of grass; the first of each comes sooner (within 50 to 60
  blocks), none within 25 blocks of the last, and a dry run ends for certain. They are worth
  little, for the surprise and not the income: a pouch's one to three coins are under a coin a
  minute of digging, and nothing in them skips a main quest. Never from what a player set down (turf, not dirt,
  for that reason).
- **Felling** (docs/tools-and-crafting.md), **Leaders** (docs/creature-ai.md), **Sure-footed**
  (`step_up` in effects.ron: 1 block, never more than a jump lifts anyone, so the server's move
  checks hold as they are).
- **Movement** (`movement.ron`). A jump pressed up to 0.13 s before landing is made on landing,
  let go or not; one pressed up to 0.1 s after running off an edge is still made, no higher
  than from the edge. Shift swims down at 3.5 blocks a second. The view climbs a step over about
  a tenth of a second instead of jerking, and gives at the knees on landing (2 to 3 cm for a
  hop, up to a third of a block from high; not with screen shake off).

## The first night and the second hour, minute by minute (Dec 29, 2026)

The same account on from there, to the lit Crucible Kiln. Times are the quest-book bot's from the
lit hearth on, stretched by what a newcomer takes for the first hour (some ten to fifteen times).
A day is 20 minutes, so three or four nights fall in it, most of them slept through.

### Before

| Minute | What the player does, sees and gets | What was wrong |
|---|---|---|
| 14:00 to 20:00 | The first night. Dark, three monsters at most, a campfire. | **Flat.** The first dusk came and nothing marked it. Torches want coal, and the nearest seam is 94 blocks away, so most sat in the dark or slept, with nobody met in the world so far. |
| 40:00 to 50:00 | The hearth lit, twenty Farm quests open at once. A pit kiln, wheat, straw. | Fair: many threads, all short. |
| 50:00 to 1:10 | Clay. Seventy pieces in all from here to the kiln, each its own dig, standing in water. | **The worst chore of the age**: the same block seventy times, and the last forty-six teach and give nothing the first twenty-four did not. |
| 1:00 to 1:30 | Firing it, twelve at a time: put in, wait twelve seconds, take out, six or seven times. The book fills the waits (crockery, a chimney pot, an altar, a table). | Every load the same twelve bricks of clay. Nothing to look forward to on opening it. |
| 1:10 to 1:25 | Thirty-two logs and a charcoal clamp. | Was thirty-two chops up a pillar; five or six trees since felling. |
| 1:30 to 2:00 | Nineteen bricks, the ring, the crucible, the charge, the kiln lit. | Good: each step is seen standing there. |

No walk in it is long: clay lies a median 19 blocks from a spawn, sand 16, wild wheat 48, and coal
(94) has charcoal as its other way. The repeated chore was the clay, not the road.

### Now

| Minute | What the player does, sees and gets |
|---|---|
| 14:00 to 17:00 | The camper (above): the first face in the world, light for the night, and an answer to who lit that fire. |
| 50:00 to 1:00 | The first twenty-four clay a piece at a time, then **Full spade** (Clay Banks): from then on a stone shovel lifts what joins the clay it digs, up to five at a stroke, gravel too. The other forty-six are ten strokes or so, not forty-six. |
| 1:00 to 1:30 | A full kiln now and then opens on **A Fine Firing**: a few more fired clay than went in, and three times in five a kiln brick, a vial or a jar with them. The first within five loads, then one in five or so, never more than nine without. |
| 1:10 to 1:25 | The trees for the clamp go over whole. |
| any | From the second day a leader may head the pack met on the way: now a fight a reader of its tells wins three times in four (docs/creature-ai.md, "Leaders"). |

The bot's clock on it (one run): the lit hearth at 150 s, the lit Crucible Kiln at 416 s, inside the
range it had before (382 to 416; the bot digs little clay by the piece in either). By chapter, in
seconds, with new things in brackets: pit kiln 10 (2), Fire the Clay 25 (2), The Potter 15 (1), Fuel to
Hand 12 (1), A Clay Store 48 (5), A Kiln Load 34 (3; 38 to 57 before), First Bricks 18 (1), Brick by Brick
39 (3; 44 to 47 before), Charcoal 61 (6), and the kiln itself 4. Digging is 3 to 5 s of each load
after Clay Banks. The flattest stretch left is the clamp: 31 s with nothing new, waiting for
charcoal while an altar is built.

### What makes it so

- **The camper** (`guest` in spawn_kit.ron, `the_camper` in wandering.ron, `Server::first_dusk`): once
  a world, only at a new one's first dusk, out of the player's sight. Weight 0, so never by chance.
- **Full spade** (`full_spade` in effects.ron, engine/src/spadework.rs): blocks tagged `patch`, only as
  the land laid them, with a shovel of stone or better. A stroke of five takes 2.2 times one
  block's time and wears the shovel for each. It never reaches what a player set down.
- **A Fine Firing** (`worked` finds in finds.ron): rolled when a full load is taken out, so half
  loads and an empty kiln give none, and it gives less than the clay that was put in.
- **The clamp's flames** (Dec 30, `flares` in multiblocks.ron): three times in a burn flames break out
  at the flue for some fourteen seconds. Earth clapped over them (right-click) saves three
  charcoal each; left alone they die down and nothing is lost. So the wait is something to stay by.
- What was left alone: the kiln's own building, and copper, which comes after the kiln.

## The first town: five minutes (Dec 30, 2026)

Before, a town was a sight: people hummed a greeting, one stall in a village swapped four torches
for two loaves once a day, and looking closely at a smith read out a creature's health and
temper. Nothing said a town was there to be walked to.

| Minute | What the player does, sees and gets |
|---|---|
| (first dusk) | The camper names the nearest town, which way and how far; so may folk on the road. **A Town at Last** opens after the first dealing with any of them. |
| 0:00 | Through a gate by day: the town's name on a banner, its motif, +25 Hunter. |
| 0:30 | The first person talked to feeds a stranger: two loaves, ten minutes of Sustained, "ask anyone what they know". The quest is done, and pays six coins to spend here. |
| 1:00 | The smith whets every tool (Keen edge, twenty minutes), then points to the nearest ore sample. Today for eight coins, a copper axe. |
| 2:00 | The inn: a supper on the house, healing 12, and Hearty. Tomorrow's meals for a coin. |
| 3:00 | The elder: a hollow under the oldest trees, a mother of roots in it, never without fire; and which way, about how far. |
| 4:00 | A child has found a locked box and points to it. The farmer gives seed. The herder tells how Old Tusk is beaten. |
| 5:00 | Out again fed, whetted, with something bought, and two or three places to go that were not on the map before. |

Each is said and given once in each town, so the next town is worth its walk too.

## Bosses, as a player comes to them (Dec 30, 2026)

**Old Tusk** (Nomad): told of by the quest and any town's herder; then, on any day's walk in a
leafy wood, "Turf torn up in furrows, and still wet", and which way. Fifty blocks on he is there,
grazing. A gore and a charge by turns, quicker below half; brace a spear, step aside, or stand by
a tree. Forty-five seconds or so. The wood goes quiet, Triumph, a tusk for a club.
**The Rootmother** (Farm): told of by the quest and any town's elder, who names the way to the
nearest hollow. A passage down, no sun, and cuts that close as fast as they are made until
something burns near her. Then the hollow lights itself. Numbers in docs/bosses.md.

## What was cut because it nagged (Dec 30, 2026)

On the bot's way to the lit kiln, two hours of a newcomer's time: some 45 quests, as many rewards
taken and 61 levels, each with a banner, one more for every land and beast met, twelve tips, and a
finished quest saying so four ways (a banner, two lines of chat, the claim pill). That is a
banner every forty-five seconds or so.

- **Levels**: a banner only for one that opens something, and every tenth. The rest have their
  sparks, their chime and a line at the side.
- **Lands and beasts** met within forty seconds of the last go to the journal without a banner.
  Towns, bosses and finds always have theirs.
- **A quest done** no longer says so in chat as well; the line naming what it opened stays.
- **Tips** from twelve to eight: gone are the ones for the effects row, a skill gone up, the
  crafting table and the character screen, which the screens say themselves. The quest book's
  comes only to one who has finished nothing in two and a half minutes (the tracker names its key
  all along). A tip stays fourteen seconds at most, not twenty-five.

## The loop, day by day

A new player starts with nothing but the coin purse (`starter_kit` is empty in
`core/survival.ron`; a mod can list a kit there). The first quests teach the way in: gather
flint and sticks by hand (Flint and Stick is pinned first), make a flint axe and pickaxe in the
grid, fell trees, make planks, a crafting table, sticks, then stone tools from heads ground
at a grindstone. Recipes are never locked by quests; a quest only opens its
own page, and finishing is retroactive (it counts what you already did).

**Day 1, daylight: tools and a fire.** Flint tools by hand, four logs (Timber), a crafting
table, a spare flint axe for the rest of the wood (An Axe to It), cobblestone (A Pile of Stone), then
stone pickaxe and axe (Stone in Hand). Hunt a rabbit or hen, make a
campfire (two logs over two cobblestone in the 2x2 grid) and cook it (First Night). Wild wheat
and herbs on the way (A Handful of Grain, Wild Harvest). The quest book is the guide: Look It
Up teaches the recipe search in its first line.

**Day 1, dusk: the first night.** Torches (Torchlight), the fire, a sleeping bag (A Bed of Your
Own). Monsters are capped low on night one (`first_night_monsters`). Something to Swing and
Small Game give a weapon for the morning.

**Day 2: choose where to live.** Gather hide (Hide and Seek), fish (Twine and Thong, Rod and
Line, First Catch), and tame a hen or rabbit. Clay (four) comes from a pond bed with a shovel;
then craft the Hearth (about 28 cobblestone) and light it. **Homestead Hearth ends Nomad**:
Farm quests open. It asks only for a bed (A Bed of Your Own) and a lit Hearth, so a player who
finds stone and clay beside the camp is never held back by where they have walked. Walking
three biomes (Where to Settle, then Lay of the Land for six) is its own exploration quest,
paying Farming, Mining and Fishing experience and two bread.

**Days 3 to 5, Farm: sustain yourself, then fire.** Plant wheat (First Harvest), keep hens
(Hens in a Row, Fresh Eggs), cook (Camp Cook, level 5), a flock (A Woolly Flock). The main line
is clay work: Clay Banks, A Pit Kiln, Fire the Clay (twelve fired clay), The Potter, Brick by
Brick (nineteen kiln bricks, about 40 fired clay: four make two), and Red Metal for the copper the crucible
needs. The Crucible then The Crucible Kiln, whose ring is tempered kiln bricks: four fired
clay and a straw, and straw comes of grain: a tuft of wild wheat picked gives one, a ripe
field's plant one or two. Twelve bricks take six tufts, so the first kiln waits on no
field's twelve minutes of growing (that wait left the line nothing new for ten minutes).
**Lighting it ends Farm**. Everything else
(husbandry, hunting, mail, home furnishings, ores, exploring) is optional breadth with its
own rewards, so a player can always see two or three things worth doing.

## Can a new player tell what to do?

Mostly yes, with these checks:

- **Every main step names its recipe.** The `why` of First Night, Stone in Hand, Hearth,
  Pit Kiln, Potter and Crucible gives the exact grid or counts; the recipe viewer (Look It Up)
  fills the rest. Each why now says where the material comes from (clay from pond beds,
  wheat for twine), not just what to craft.
- **No dead ends**: every Goal and reward name is checked against the content by the data
  test; every `after` exists; the main-line level walk (`content.rs`) still passes.
- **Sizes are honest**: the Hearth needs about 28 cobblestone and 4 clay; the Kiln about
  91 fired clay between the Potter and the Kiln. That is a long clay session; Clay Banks and
  Fire the Clay split it into steps with rewards so it reads as progress.

## The first day of each age, read as a newcomer (Oct 14)

The first in-game day of each age, followed using only quest text, recipes and what is on
screen, stopped at these points; each is fixed in the words (en and ja):

| Where | What stopped a newcomer | Now |
|---|---|---|
| First tip | Nothing named the inventory key, and Look It Up starts "Open the inventory" | `tip.quests` also names `{inventory}` (bound key) |
| Timber | "Hold the attack button" names no button | the left mouse button, on the trunk |
| Crafting Table | "Set it down" did not say how a block is placed | hold it and right-click the ground, then right-click the table |
| First Night | "Swing the stone axe", while a fresh player has none | swing an axe; a stone one hits three times a fist |
| A Bed of Your Own | made a bag but never said to place and use it, which is what sets where you wake | set it down where you mean to stay and right-click it |
| Homestead Hearth | "a shovel" with no recipe on the main line; "a ring of eight stone" read as smooth stone only | shovel recipe given; stone or cobblestone, level with the hearthstone |
| A Chopping Block | flint from gravel, but not where gravel is | stony slopes, game trails, dry stream beds |
| First Harvest | "keep water within four blocks", with no way yet to carry water | farm beside a river, pond or lake |
| First Harvest | seeds named without a source | wild wheat gives them |
| Bigger Game | asks for red deer and wild boar, while its words said "deer and boar" | names them as the game does |
| Copper Kit | "six times as fast", where the tool tiers now give seven | seven, and a tool's tooltip says how fast it works |
| A Varied Table (pacing audit) | 12 cooked meat, 8 fish, 6 bread: about 11 min of the same few actions | 6 meat, 4 fish, 3 bread, about 4 min |
| Trail Rations (pacing audit) | 12 jerky | 8 jerky |
| A Handful of Grain (pacing audit) | "the odd ear of wheat" | "often an ear of wheat" (wild wheat now gives an ear 6 times in 10) |

A check keeps it so: `gate::newcomer_misses` walks every quest before the lit hearth and the
Farm quests that open with it, and lists any item or creature a goal asks for that has no
recipe in the book and is not named in that quest's words or an earlier one's (a crop picked
counts by what it gives). The client test `a_newcomer_finds_what_the_opening_quests_ask_for`
runs it in English and Japanese, and the gate's Quests step runs it on the live words
("quests: a newcomer's way"). It found First Harvest's wheat crop (now counted by its wheat)
and Bigger Game's deer and boar.

Checked and fine: the start pins (Timber, Look It Up, First Night) are reachable bare-handed
(stone breaks to cobblestone by hand, `tools.ron`); every main step names its recipe; the
Farm's first steps (Pit Kiln, Clay Banks, Fire the Clay) say where clay is and how to fire it.

## Gaps found, and where each stands

1. **Nothing said "open the quest book".** Fixed: a first-time tip names the bound key
   (`tip.quests`), and a new player's book starts with Look It Up and First Night pinned
   (`tracker: (start_pins: [...])` in `quests.ron`; pinned once per install, only when nothing is done or
   pinned, so unpinning is respected).
2. **First Night counted any cooking**, so charcoal, fired clay or an ingot satisfied it.
   Fixed (Codex's contract, ported): it needs a campfire crafted and food cooked at a
   campfire (`CookAt`, tallied by station and item).
3. **The Kiln needed no fuel or light action.** Fixed (Codex's contract, ported): lighting
   needs a standing kiln and a full charge of 32 charcoal or 24 coal in hand (`Lit`, fuels
   in `multiblocks.ron`), and smelting needs a live fire.
4. **Food Enough (design F01) was absent.** Added as a Farm quest with four routes: wheat
   plus carrots or rye harvested, four animals kept at condition 75 or better
   (`Thriving`; a newly tamed animal starts at 60, so it takes a day of food, water, room
   and shelter), or forty fish. The condition goal counts what is kept now, not a streak.
5. **The Ranged guide advertised a sling that does not exist.** Removed; no bow or other
   ranged weapon exists either, so the rest of that guide is still all future.
6. **Worldgen never places the locked age chests**, so no quest depends on them.
7. **The quern and stove are not built.** No quest asks for them. Prayers and the altar
   came later and have their quests (Altar Rites, A Prayer in the Fight).
8. **Bedding is crafted but never used**: fixed by [home.md](home.md): sleeping gives a rest, and a bed, light and hearth start a ladder of home comfort.
9. **Clay was only mentioned by Farm quests** though the Hearth needs it: the Hearth quest
   now says where to dig it.
10. **The First Night reward never arrived in Codex's last live gate run.** The server side
    passes in `first_night_needs_a_crafted_campfire_and_food_cooked_on_it` (same craft, cook
    and reward path), so the cause is in the gate step. The step now waits for the crafted
    campfire before cooking and its failure line says whether food or the quest is missing
    (with the quest's goal counts). The Mac run will show which.

11. **Balance defaults** (measured below): burning and cracking start at a quarter at level
    1 and reach nothing by the mid-teens of the skill (a cracked clay is clay again); the
    level-1 sleeping bag is two feathers and two hides, so a new player has a bed on day
    one; Homestead Hearth no longer waits for three biomes (Where to Settle is its own
    exploration quest).

12. **Finding animals took no effort** (playtest): they were found from 16 blocks off,
    through walls. Now an animal is found only within 3 blocks with nothing in between
    (`seen_within` in `core/journal.ron`), for every quest that counts found animals.
13. **Wild Harvest counted any five picks** (playtest), so one flower bed did it. It now
    asks for five different plants (`Kinds(Plants, "any", 5)`, a general goal for N
    different entries of a journal page).

14. **Nothing said where things are, and wild wheat was nearly absent** (playtest: "no
    help about where to find wheat"). A census (`rare_herb_census` with `WILD=wild_wheat`,
    seeds 7 and 1) found about one tuft per 30,000 columns on plains: it grew as a flower
    drift, so it waited on blooms and was thinned with the flowers. It now grows alone
    and is named by the grassland biomes (`plants.ron`, `biomes.ron`): one tuft in about
    400 columns on plains, 480 on steppe, 550 on meadows, 920 in flower meadows. Every
    gather and find step's quest text now says where its thing is found, checked against
    the biomes, creature habitats, ore veins and that census (wild wheat on grassland and
    in village fields; copper and coal under their ore samples; tin below copper; herbs,
    berries and flowers by biome; each animal by its habitat).

15. **Steps asked for things the text never showed how to make** (Oct 13 walk of every
    Nomad quest in order, then Farm up to the lit Crucible Kiln, checking each ask against
    `recipes.ron`, skill unlocks and where things are found). Fixed in the quest text:
    Crafting Table names its four planks; Stone in Hand says a wooden pickaxe breaks stone
    into cobblestone; Torchlight gives coal and a stick and where coal shows; Pockets names
    hide and twine and Crafting 3; First Ore says Mining 5 comes from coal and now follows
    Coal and Cinders; A Friend in the Wild says where wild carrots grow; Break Ground and
    First Night say where cobblestone comes from; Tools for Animals names the wild herds
    (mouflon, mountain goats, reindeer, aurochs) instead of farm animals the world lacks;
    Red Metal, Copper Kit and The Crucible give the ingot recipe (copper ore over coal or
    charcoal, Engineering 5) and where Engineering comes from; Crucible Kiln gives the
    layout (a ring of eight kiln bricks and four corner pillars) and the charge; The Potter
    names Crafting 2; A Woolly Flock says wheat is the favourite food. Checked and right as
    written: the hearth and chimney, sleeping bag, bread, shears, pail, hide armour,
    buckler, knives, shovel, rod, pit kiln, kiln bricks, crucible, clay pot, charcoal at a
    campfire and tin at Mining 10.

Next (Mac): run `tools/gate` (the cloud cannot build the client's graphics stack and has
no GPU), then play the first three days once in a fresh survival world and note where you
stalled.

## The new-player bot

`a_new_player_follows_the_quest_book_to_the_lit_crucible_kiln` (crates/server/tests/gameplay.rs)
runs in every test run and guards the loop. A scripted player starts with nothing and follows
the main line in the book's order: Look It Up, the Nomad quests to the lit Homestead Hearth,
then A Pit Kiln, Fire the Clay, The Potter, Charcoal, Red Metal, Brick by Brick, The Crucible
and the lit Crucible Kiln. It gathers, crafts with the recipes it has unlocked, fires clay,
burns charcoal, hunts, and claims each quest's rewards in the book as it finishes, since the
levels later steps need come from those (Red Metal's copper takes Mining 5, and all the
mining before it gives Mining 2; Charcoal's reward brings the rest). Nothing is given: the plot
is laid out with /fill and /summon, standing in for terrain, and the only other shortcut is
a /tp across the plot. Each quest must show done at its step, so a step whose text and
recipes cannot be followed fails here.

Its messages are stamped with the game's clock (`Fresh::now`), so mining, cooking, walking and
blows go at the test server's ticks, and the server runs in lockstep with the bot
(`ServerConfig::lockstep`): it ticks only once the bot has taken in the tick before, as quick
as the bot goes. The run takes about 4 s of wall time for some seven minutes of game time,
and a bot starved of the cores on a busy machine loses no ticks: the game time is the bot's
own however loaded the machine. For that, a test server's swings land by the
latest stamp heard when it is later than the clock (`tick_fights`), which over a network it
never is.

### The bot's timeline

The bot prints a timeline (`timeline` in gameplay.rs, `--nocapture`): each milestone's server
seconds, what the phase before it went on, the levels after it, and the side quests the way
finished, which it claims as a player opening the book would. It plays at its own
efficient pace and knows the way, so a new player takes several times longer; the shape
is what counts. Medians of three runs on 2026-10-13, with the range:

| Milestone | Server s | Range | What the phase went on |
|---|---|---|---|
| Look It Up | 2 | 2 | The recipe viewer. |
| Timber, Crafting Table | 41 | 40 to 42 | Sixteen logs punched by hand (35 s). |
| Stone in Hand | 53 | 53 to 57 | Nine cobblestone: stone broken with the flint pickaxe into two loose stones each, four loose stones to two cobblestone in the 2×2 grid. |
| First Night | 73 | 66 to 73 | Hunting in the lane, two seconds a cooking. |
| A Bed of Your Own, Torchlight | 85 | 77 to 90 | Two feathers and two hides; two coal. |
| Homestead Hearth lit | 118 | 106 to 119 | 28 cobblestone (loose stones from stone, four to two in the 2×2 grid) and 4 clay (A Pile of Stone and Dig In fall on the way; Make Camp with the hearth). |
| A Pit Kiln | 122 | 113 to 127 | Seven cobblestone (from loose stones, four to two), a campfire. |
| Fire the Clay | 175 | 171 to 180 | 28 clay dug (Clay Banks on the way), twelve fired with cracks at Crafting 1 to 3. |
| The Potter | 183 | 179 to 194 | Three more fired, three crafts. |
| Charcoal | 260 | 258 to 268 | 52 logs chopped for all the charcoal ahead (33 s), sixteen burnt (35 s). |
| Red Metal | 271 | 269 to 279 | Nine copper ores, three ingots, the pickaxe. Charcoal's claimed reward takes Mining from 3 to 5 and more. |
| A Kiln Load | 375 | 371 to 379 | Firing on to forty in all (59 s of firing). |
| Brick by Brick | 478 | 468 to 484 | Sixty more fired for fifteen bricks (97 s of firing). |
| The Crucible, Crucible Kiln lit | 489 | 479 to 495 | The crucible, twelve bricks set, three logs burnt to make up the charge. |

Coal at tier 2 (Oct 20): coal ore asks a stone pickaxe (copper and tin ore too), and Torchlight waits on Black Flecks
(a coal sample lifted with the flint pickaxe, 55 s; one coal ore dug from a cliff or shaft
does as well, since samples are shared and never regrow) and Coal and Cinders (twelve coal, eleven
from the plot's scattered ores with the stone pickaxe, 139 s). One run on the flint and
toolstone plot reached Torchlight at 139 s, inside its 220 s budget, and the lit Crucible Kiln
at 402 s.

Where the grind was, and what changed (Oct 13, from the bot's first timeline):

- **Brick by Brick was 216 s of the 540, 36% of the whole line**, with no reward from
  Red Metal to the end: 76 fired clay at two seconds each and some cracks. A Kiln Load
  (pottery, after The Potter) now falls halfway, at forty clay fired in all, and pays
  four kiln bricks; Brick by Brick asks for nineteen bricks in hand, so the reward
  counts. The stretch is now two halves of 95 and 113 s with a reward between.
- **The kiln's charge was another 44 s of burning logs** after the crucible. The Crucible
  now pays sixteen charcoal, half the charge, and its text says so: the reward teaches
  the next step. That stretch is now 9 s.
- **Mining 2 to 5 before Red Metal.** All the mining on the way gives Mining 3; Charcoal's
  reward brings the rest once claimed, as Red Metal's text now says (PR 86).
- Still long, and left as they are: punching the first logs by hand (40 s; the first tool
  needs the table) and Charcoal's 75 s, which chops the wood for every later charge too.
  The whole line went from 540 to 489 server seconds.
- **A full pack.** Cooked food takes a slot each (core's `stacking.ron`, as in RuneScape,
  so what a player carries into a fight is a choice), and Where to Settle and Homestead
  Hearth paid ten bread between them, so by Charcoal the bot's 36 slots were full: A Kiln
  Load's bricks, a copper ingot or dug clay then had nowhere to go (a claim or craft
  refused). Those two now pay three (two and one), and the bot still throws away its spare
  (burnt food, feathers, the wooden pickaxe, raw meat) at Charcoal if the pack fills.

### Quick upgrades on common resources

Oct 13, from the bot's timeline: the first upgrade for each resource a new player gathers
in the first two ages, when the bot reaches it, what it costs and how much faster it is.
Mining time is the block's hardness over the tool's speed (tools.ron), so a tool's
`speed` is the whole of the gain.

| Resource | Bare | First upgrade (bot reaches it) | Cost | Faster by | Next |
|---|---|---|---|---|---|
| Wood (log 2.0) | 2.0 s | Wooden axe (32 s, was never made) | 3 planks, 2 sticks | x2 | Stone axe at 44 s, x4 |
| Stone (1.5) | 1.5 s | Wooden pickaxe (13 s) | 3 planks, 2 sticks | x2 | Stone pickaxe at 44 s, x4; copper at 233 s, x7 |
| Clay (0.6) | 0.6 s | Stone shovel (Dig In, about 100 s) | 1 cobblestone, 2 sticks | x4 | Copper shovel, x7 |
| Coal ore (3.0) | none | Wooden pickaxe (13 s) | as above | needs a pickaxe | Stone pickaxe, x2 more |
| Twine (wild wheat) | 3 wheat for 2; wild wheat gives an ear 6 times in 10, a tuft in about 400 columns | Any knife on tall grass (Oct 14) | a plank or cobblestone over a stick | 10 twine (Twine and Thong) from about 50 tufts to about 40 cuts with a stone knife | Sown wheat in the Farm age |
| Wheat (a sown field) | a cut each | Stone hoe reaps 3×3 (Oct 14) | 1 cobblestone, 2 sticks | up to x9 cuts | Iron hoe, 5×5 |
| Meat (hunting) | max hit 1 | Stone axe or sword (44 s) | 3 or 2 cobblestone, sticks | x3 max hit | Copper sword, max hit 5 |
| Charcoal (a log in the fire) | 2 s each | none: coal ore instead (Charcoal's other route) | | | The Crucible pays 16 |

What changed:
- **Wood was the late one.** Timber asked for eight logs by hand, and nothing asked for the
  wooden axe, so a player (and the bot) punched every log until the stone axe. Timber now
  asks for four, exactly the planks for the table, sticks, wooden pickaxe and axe, and
  says to chop the rest with the axe. A new side quest, An Axe to It (after Crafting
  Table), asks for the wooden axe and eight logs, pays four sticks toward Stone in Hand,
  and says the stone axe halves the time again. The first upgrade is now felt within the
  first minute: twelve logs by axe take about 19 s where punching them took about 30.
- **Hunting.** The stone axe made for Stone in Hand already hits three times a fist, but
  nothing said so. First Night's text now tells the player to swing it.
- Stone, clay and coal were already quick: the wooden pickaxe comes with the table, and
  Dig In asks for the stone shovel before the hearth's clay.
- Charcoal has no faster tier, and none was added (no new systems): coal ore is the other
  route, and The Crucible's sixteen charcoal now covers half the kiln's charge. The bot had
  also been chopping 52 logs for 20 it used; it now chops 24, which takes the Charcoal
  phase from 75 to 49 s. That is the bot's own waste, not the game's.

The bot's timeline after this (three runs, Oct 13), against the one above:

| Milestone | Before | After |
|---|---|---|
| Timber | 41 | 13 (four logs) |
| An Axe to It | | 32 to 33 |
| Stone in Hand | 53 | 44 to 50 |
| First Night | 73 | 59 to 71 |
| Homestead Hearth lit | 118 | 100 to 112 |
| Fire the Clay | 175 | 162 to 184 |
| Charcoal | 260 | 222 to 242 |
| Red Metal | 271 | 233 to 252 |
| A Kiln Load | 375 | 317 to 344 |
| Brick by Brick | 478 | 439 to 449 |
| Crucible Kiln lit | 489 | 450 to 459 |

### Pacing pass with everything landed (Oct 14)

On main cc0ccf78 (storage, stations, chests, bees, the Rootmother, ranged, the teaching
quests all landed), the bot's line was unchanged by any of them: none of them sits on the
main line, so they are side content a player picks up in the waits. Medians of five runs
on main, then twelve with the earth clamp (docs/stations.md); "at fire" is the server
seconds the bot stood at a fire or kiln in that phase.

| Milestone | Main | At fire | With the clamp | At fire |
|---|---|---|---|---|
| Homestead Hearth lit | 107 | 0 | 109 | 0 |
| Fire the Clay | 167 | 35 | 171 | 35 |
| The Potter | 176 | 6 | 185 | 6 |
| An Earth Clamp made | | | 206 (196 to 219) | 0 |
| Charcoal | 226 | 35 | 272 | 48 |
| Red Metal | 236 | 0 | 283 | 0 |
| A Kiln Load | 341 | 68 | 317 | 17 |
| Brick by Brick | 440 | 80 | 397 | 55 |
| Crucible Kiln lit | 450 (430 to 478) | 230 in all | 408 (396 to 438) | 167 in all |

The stall: from Fire the Clay to Brick by Brick, half the line (230 of 450 s) was standing
at a fire with one clay or log in hand, and from Red Metal to Brick by Brick (204 s) nothing
new came but the brick recipe. Nothing in it was a quick upgrade or a new thing to learn.

What filled it: the earth clamp, a home station of eight dirt round a log (Construction 3),
named by a new quest, An Earth Clamp (after The Potter), and by Charcoal's and Brick by
Brick's text. It fires sixteen clay (never cracked) or chars sixteen logs in a minute with
nobody by it, and quests count what it gives as cooked. It is slower than the hand, so it
is no replacement: the player keeps it smouldering while they fire by hand, dig and mine.
The line is 42 s shorter, 63 s less of it is spent at a fire, and the longest stretch with
nothing new (Red Metal to Brick by Brick) is 114 s instead of 204. Charcoal comes later (the
clamp's minute is spent firing clay toward A Kiln Load, which then comes sooner).

Still long, and left: Fire the Clay (about 60 s, 35 of it firing, before the clamp is known)
and punching the first logs. The clamp could open with A Pit Kiln to cover Fire the Clay
too; that is the next step if the first Farm minutes read as slow in play.

### Fire the Clay and the Nomad pass (Oct 14)

Medians of twelve bot runs each, before lockstep (game seconds; the earlier columns are the
clamp after The Potter, the later ones the clamp after A Pit Kiln, then A Tempting Bite too).

| Milestone | Clamp after Potter | After A Pit Kiln | And A Tempting Bite |
|---|---|---|---|
| First Night | 61.5 | 61.8 | 62.1 |
| A Tempting Bite | | | 71.3 |
| A Bed of Your Own | 68.7 | 67.6 | 78.8 |
| Homestead Hearth lit | 104.2 | 104.4 | 116.8 |
| An Earth Clamp made | 198.9 | 121.4 | 133.5 |
| Fire the Clay | 166.9 (56.1 in it, 34 firing) | 175.1 (53.8) | 187.4 (57.2) |
| A Kiln Load | 318.8 (32.5 in it) | 285.6 (0.8) | 297.9 (0.8) |
| Crucible Kiln lit | 410.8 | 376.0 | 388.6 |

Fire the Clay: the player stood at the pit kiln for most of a minute with nothing to learn.
The clamp now opens with A Pit Kiln, and Fire the Clay's text sends the player to heap one
while they wait. The stretch is no shorter (the clamp is built inside it), but it now
teaches a station, and the line to the Crucible Kiln is 35 s shorter because A Kiln Load's
wait is gone.

Nomad: the bot's longest stretch with nothing new is the Hearth's 28 cobblestone (about 25
s), which A Pile of Stone and Dig In already fill. For a real player the stall is the hunt
for A Bed of Your Own: rabbits run at 7 blocks a second, and the bot's stocked lane hides
that. A Tempting Bite (hunter, after First Night) teaches bait: hold the favourite food (a
carrot from wild carrot for rabbits, wheat seeds from wild wheat for junglefowl) and they
walk up instead of running. A new `Lured` goal counts each wild creature drawn within three
blocks once. It costs the bot about 9 s, since its lane needs no chase, and saves a player
the chase.

In lockstep (twelve runs, against the clamp after The Potter in lockstep): Homestead Hearth
lit 98.6 (was 89.8), An Earth Clamp made 112.2 (177.7), Fire the Clay 158.5 (148.2), A Kiln
Load 266.4 (269.9), Crucible Kiln lit 351.7 (341 to 357; was 361.2), and 145 s at a fire or
kiln in all (167).

In lockstep (Oct 14) the bot loses no ticks to its own turns, which a server ticking at 60
times the clock's pace ran on through, about a tenth of each step even on a calm machine
(Timber 13 to 12, An Axe to It 34 to 30). Five runs: Timber 11 to 12, An Axe to It 29 to 30,
Stone in Hand 39 to 40 (the same each run, as the rest would be but for the hunt and the
firing's cracks), First Night 52 to 60, Homestead Hearth lit 82 to 95, Fire the Clay 137 to
148, Charcoal 196 to 207, Red Metal 205 to 216, A Kiln Load 292 to 316, Brick by Brick 381 to
408, Crucible Kiln lit 392 to 418.

### First-hour pacing (Oct 14)

A pass over every Nomad quest for stretches of more than about three minutes of the same
gathering, from the bot's main line (lit hearth at 81 s of action, nothing near three
minutes) and, for side quests, drop chances, tool speeds and a census of the land around
five spawns (the table is in the project's design/first-hour-pacing.md). Wild wheat is the
one that was long: lone tufts some 25 blocks apart on grassland, none in most woods, and
three ears in ten made Daily Bread's eight wheat about 27 tufts. Foraging now gives an ear
six times in ten (`crops.ron`), about 13 tufts; sown wheat stays the bulk source
(`wild_wheat_bakes_bread_in_a_short_walk`). A Varied Table (12 meat, 8 fish, 6 bread,
about 11 minutes) and Trail Rations (12 jerky) were long by their counts, which the quest
book's owners set.

### Farm pacing (Oct 14)

The same pass over the Farm age, from the lit hearth to the lit Crucible Kiln (the table is
in the project's design/farm-pacing.md). Firing clay for the kiln was the one long stretch
of a single action: Brick by Brick's nineteen bricks were 76 fired clay, 91 s of the
quest-book bot's 394. Four fired clay now make two bricks (`recipes.ron`, the same
Crafting experience a brick), and Brick by Brick takes 16 s; the kiln is lit at 319 s.
`hunt_pace_probe` (crates/server/src/creatures.rs) measures a kill in the wild at 5 to 9 s
on level ground, and a cast lands two times in five, about 12.5 s a fish. Crops take 12
minutes of growth (wheat; carrots 14) day and night, and while they grow the main line,
husbandry and the home quests are open.

### Pacing: new things per three minutes (Oct 20)

The quest-book bot also counts what is new to the player as it goes (`Pacing` in
gameplay.rs): an item first in the pack, a place (a biome stood in, a cave, ruin or village
entered, from the journal), a creature first met (the journal's animals, monsters and
bosses), and a station first worked at (a block tagged `station`, a home station from
`stations.ron`, or a multiblock's core). It prints them for each three minutes of the run,
the longest wait with nothing new, and the longest stretch of one action over and over (the
same action on the same block, creature or held item, until the player does anything else).
It fails if a whole three minutes brings fewer than five new things (`PACING_NEW`) or one
action goes on for more than a minute (`PACING_STRETCH`).

32 runs on main 3930bb29 (server seconds):

| Measure | Range | Median | What it was |
|---|---|---|---|
| New things, first three minutes | 27 to 43 | 36 | Tools, the first foods, the fire, the first two creatures and two biomes. |
| New things, the rest | 9 to 19 | 15.5 | The bed, clay, the Hearth, the pit kiln and clamp; at least 14 when the window is a whole three minutes. |
| Longest wait with nothing new | 49 to 170 | 88 | Firing clay toward A Kiln Load while the clamp chars (Charcoal), 80 to 106 s in 31 runs; once the hunt for A Bed of Your Own's hides (170 s, 109 of it hunting). |
| Longest single-action stretch | 29 to 40 | 31 | Firing clay at the pit kiln, 13 to 17 in a row (Fire the Clay). |
| The lit Crucible Kiln | 314 to 401 | 356 | |

The target is 20 to 30 server minutes from a new world to the Farm age's end. The bot is
a floor: it knows the way, its plot stands in for terrain, and it has no menus or
reading, so 5 to 7 minutes for the bot is in line with a player several times slower.
What the report shows, and is left for the books' owners:

- **The Charcoal stretch.** From The Potter to the clamp's sixteen charcoal, about 85 s
  bring nothing new: the bot fires clay by hand while the clamp works. That is the next
  place for a new thing (a side quest or a station that opens there).
- **The hunt's tail.** The bed's two hides take 26 to 171 s; the slow runs are the chase,
  not the drop (rabbit and junglefowl hides drop 0.8). A Tempting Bite (bait) is the
  answer the book already gives; a real player is slower still.
- Nothing past the first window is a place or a creature: the plot is one or two biomes
  and a lane of two kinds. In a real world the walks add both, so the second and third
  windows are a floor too.

### One charcoal route (Oct 20)

Charcoal comes only from the charcoal clamp now: the earth clamp is retired (its blocks load
as oak logs) and the campfire no longer chars logs. The quest-book bot builds the clamp as
Charcoal says: eight logs, a flint dug from the gravel bank for the chopping block, ten
firewood split on it (nine laid), kindling, twenty-four dirt for the walls and roof, lit
from a torch. The bot's clock runs about 75 s a game hour.

At eight game hours the clamp failed the pacing check above: about 600 s of the bot's time
with nothing new and the bot idle (0 new things in three windows, one stretch of 440 s). It
smoulders two game hours now (`smoulder.hours` in multiblocks.ron), and while it does the
bot works on Brick by Brick, open since The Potter: clay fired to A Kiln Load's forty, then
kiln bricks crafted between firings. Once the clamp is spent it digs out the charcoal and
does Red Metal, then finishes the bricks. Seven runs: the lit Crucible Kiln at 465 to 520 s;
the window from 360 s brings 7 new things (kiln bricks, charcoal, copper ore, ingot and
pickaxe, the crucible and its station); the longest wait with nothing new is about 150 s
(firing clay); the longest single-action stretch is 39 to 40 s (17 firings in a row).

### The kiln stretch filled (Oct 21)

On main the window from 360 s held only 4 or 5 new things (the chest, kiln bricks,
charcoal, the crucible and its station) and failed about one run in three, when the walk
outlasted 540 s. The bot now does what the book has open
between firings and while the clamp chars, all of it quests a player meets there:
Earthenware (bowls and a jar) and A Table for Two (two stools and a table, set by the
hearth), Straw for the Kiln and the tempered bricks; and once the bricks are shaped, the
far side of The Kiln Ring, Shelves and Cupboards (a shelf and a cupboard) and A Place to
Pray (cobblestone fired to stone in the free pit kiln, cut into stone bricks, an altar). The
pit kiln fires a dozen clay at a time while the bot digs the next load. Six runs: the lit
Crucible Kiln at 473 to 545 s; the window from 360 s brings 14 to 16 new things; the longest
single-action stretch is 39 s (49 gravel dug in a row for the clamp's flint).

### Farm pacing from the hearth (Oct 21)

From the lit hearth to the lit Crucible Kiln, the quest-book bot went 71 to 75 s with nothing
new in four runs of five (47 s in the other). That was A Kiln Load, firing forty clay, and it
ended with the four kiln bricks the quest gives. A Kiln Load's own text says to make crockery
between loads, but Earthenware opened only after it. Earthenware now opens after The Potter,
and the bot makes the bowls after one load and the jar after the next. Five runs: the longest
wait with nothing new from the hearth is 32 to 46 s, now the wait for the charcoal.
The test fails the Farm line past a minute with nothing new from the hearth (`PACING_WAIT`,
as long as `PACING_STRETCH`). The longest single action there is the 30 to 35 s idle wait for
the clamp.

### Farm chapters (Oct 27)

The Farm walk now also fails a chapter (from one milestone to the next, from the lit hearth
on) that runs 30 s or longer with fewer new things than the 30 s stretches it began
(`PACING_CHAPTER`). A Kiln Load failed it in three runs of four: firing forty clay over 71 to
72 s brought only the bowls and the jar. Between loads the bot now also takes A Pot on the
Chimney, once Earthenware is done (it opens with The Potter): two chimney pots of fired clay at the table, one set
on the chimney, the spare put by with the crockery. A Kiln Load then runs 53 to 57 s with
three new things.

The book now says so too: A Kiln Load's text points to the chimney pot while a load fires,
and its `meanwhile` list (Earthenware, A Pot on the Chimney, A Place to Pray) is load-checked
against the text and the order of the book (docs/quests.md).

### Farm waits, twenty walks (Oct 27)

Twenty Farm walks on 592 showed three failing the single-action floor on the bed hunt
(attacking rabbits for 66 to 69 s): a struck rabbit at the lane's far end slips past the
player and, with the mouth open, out of the lane, so a walk ran down two dozen rabbits for
two hides. The hunt now shuts the mouth behind the player (two stone, opened after): the bed
hunt ran 21 to 69 s and now 13 to 35 s. In five walks of twenty A Kiln Load had only two
loads after the clay fired before, so the jar took the last gap and the chimney pot was
skipped (36 to 37 s, two new against the two needed); what is left between loads is now done
once the last load is out, and all twenty bring three new (38 to 57 s). Brick by Brick's
tempered loads ran 38 to 42 s with nothing new in every walk; A Table for Two now comes
halfway through them. Its `meanwhile` names it, and Charcoal's names A Place to Pray, which
the bot builds while the clamp chars. Over twenty walks after: all pass; from the lit hearth
the longest wait with nothing new is 25 to 34 s (ended by the chopping block); Brick by Brick
44 to 47 s with three new, Charcoal 48 to 52 s with six, A Kiln Load 38 to 57 s with three;
the lit Crucible Kiln at 437 to 461 s (447 to 493 s before).

The Potter's load firing was a wait with one new thing in 17 to 24 s, and Fuel to Hand's
forty logs another 22 to 26 s with one. The Potter's `meanwhile` now names Fuel to Hand and
its text says to fell trees while the clay fires; the bot (`fire_clay_while`) fells a trunk
at a time while a load fires. Over twenty walks: The Potter 16 to 25 s with the same one new
and a dozen logs felled, Fuel to Hand 10 to 16 s, the longest wait with nothing new from the
lit hearth 24 to 25 s (25 to 34 s before), and the lit Crucible Kiln at 418 to 441 s.

The flint tools took 49 s in every walk, 39 s of it digging about fifty gravel by hand, the
longest single action of both walks: the plot's levelling cleared away the spawn kit's loose
flint (spawn_kit.ron lays four to six by every spawn), which Timber's text sends a new player
to first. The plot now lays the kit's least, four (read from spawn_kit.ron by `SpawnKit::least`), and the bot picks them
up before digging gravel for the last two. Over twenty Farm walks: the flint tools in 21 to 25
s, the longest single action 16 to 17 s (stone mined), the lit hearth at 124 to 148 s (148 to
178 s before), the lit Crucible Kiln at 382 to 416 s.

### Nomad pacing (Oct 21)

The Nomad walk now runs the same pacing check as the Farm walk, by the same floors. Two runs:
the lit Homestead Hearth at 167 to 190 s; the first three minutes bring 37 to 43 new things
(the floor is 5); the longest single-action stretch is 34 s (50 gravel dug for the flint
tools; the floor is 60); the longest wait with nothing new is 29 s (the same digging) or 34 s
(the hunt for the bag's hides, ended by the first raw hide). Luring the first rabbit with a
wild carrot, as A Tempting Bite teaches, was tried for that hunt and made it longer (four
runs, 37 to 83 s against 34 to 58 s), since a rabbit takes its time to come, so the walk
still runs the animals down.

## Measured pacing

Run it with `cargo test -p voxmar_server --test gameplay a_fresh_survival -- --ignored --nocapture`
(about three minutes of real server time, so it is ignored in ordinary runs); run it after
changing early-age quests, recipes or cooking. It shares its script with the bot above and
claims each quest's rewards as it finishes.

`a_fresh_survival_player_reaches_each_nomad_milestone` (crates/server/tests/gameplay.rs) plays
the start of a fresh survival game headless, with only actions a player can propose: mine at
real tool speed, collect drops, craft, place, cook (2 s each), light, strike animals. Nothing
comes from a command: no /give, /skill, /xp, /clear, no /tp of the player, no fill into the
inventory. Times are server seconds (20 ticks per second, counted from the server's own tick
counter, never wall clock), measured from the first action. The test runs in real time
because mining and cooking are timed by message arrival, so it takes 3 to 4 minutes of wall
time. It asserts the budget table at the top of the test (generous ceilings, so a
regression such as a recipe that suddenly needs ten times the work fails it) and the Farm
walk's pacing floors (`PACING_NEW`, `PACING_STRETCH`, below), and prints one summary block
and the pacing report to stderr (`--nocapture`).

Medians of three runs each. "Before" is the first measurement (four runs, with the old
starting kit and before the balance defaults below); "Kit" is after the balance defaults,
still with the wooden tools, bread, torches and planks of the old kit; "Now" starts with
nothing, bare hands on the first trees. "Range" is the fastest and slowest run of "Now".

| Milestone (quest) | Before | Kit | Now | Range now | What the time went on |
|---|---|---|---|---|---|
| 8 logs (Timber) | 14.8 s | 14.8 s | 35.2 s | 35.2 | Punching 16 logs by hand (33 s; the axe made it 13), 2 s of walking between trunks. |
| Crafting table | 14.8 s | 14.8 s | 35.2 s | 35.2 | Four logs to sixteen planks, the table, sticks and a wooden pickaxe: crafting takes no server time. |
| Stone pickaxe and axe (Stone in Hand) | 23.9 s | 23.9 s | 44.3 s | 44.3 to 44.8 | 9 cobble from loose stones, stone broken with the flint pickaxe and four loose stones to two cobble in the 2×2 grid (about 7 s of mining), then crafting. |
| Campfire and a cooked meal (First Night) | 66 s | 53.5 s | 76.2 s | 74 to 81 | Walking to and chasing animals, killing rabbits and junglefowl, 2 s per cook. |
| Torches and sleeping bag (A Bed of Your Own) | 89 s | 56.8 s | 84.7 s | 82 to 106 | Two feathers and two hides, crafted in the hand grid. Torches add 4 to 10 s (2 coal). |
| Hearth materials (28 cobble, 4 clay) | 113 s | 83.2 s | 110.1 s | 110 to 134 | About 15 s of mining stone into loose stones (two each, four to two cobble), clay from the pond bank with a stone shovel, 6 to 8 s of walking. |
| Homestead Hearth built and lit | 117 s | 86.2 s | 113.6 s | 113 to 138 | 3 s: ring of 8 cobble, hearthstone, 2 chimneys, light. Home is set ("your home"). |
| Pit kiln built | 124 s | 92.4 s | 119.7 s | 120 to 144 | 6 s: 7 more cobble, a campfire, the kiln recipe. |
| 12 fired clay (Fire the Clay) | 176 s | 145.8 s | 168.5 s | 164 to 197 | 28 clay to dig (7 s), then 31 to 40 s of cooking: about a fifth of the attempts crack, and a cracked clay comes back as clay. |

The "before" Hearth rows are when the Hearth was built and lit; the quest itself stayed held
until three biomes were walked, which the plot cannot do (see "What the run showed"). Now the
run ends with Homestead Hearth, A Pit Kiln and Fire the Clay all done, with the biomes seen at
2 of 3.

Blocks mined over the whole run: about 90. Animals killed: 7 to 8 (no restock of the lane
was ever needed). By the Hearth the player has spent roughly 35% of the time mining, 45%
walking and 20% hunting and cooking. Everything up to the Hearth is under two minutes in a
typical run, i.e. a small part of day one (a day is 24000 ticks, 1200 s); the whole
Nomad opening, including 12 fired clay, fits in about three minutes.

### Assumptions (read before trusting the numbers)

- **The player stands beside a plot built by /fill and /setblock** (trees, stone, coal, a clay
  pond, a table-sized clearing) and /summon puts 10 animals in a 1-wide lane beside it.
  These stand in for terrain. Real worlds have to be explored for them.
- **Walking between biomes is not modelled.** Real stone, clay, coal and herds can be a long
  walk away; the "walking" figures here are only the few metres inside the plot. Add your own
  estimate for finding each resource. Because of this the numbers are a floor, not a forecast.
- **Animals come by command.** No herd search, no flight, no waiting for spawns. The lane is
  stocked at the start (and would be restocked if empty).
- Mining uses real tool speed, so stone with the stone pickaxe, clay with the stone shovel
  and logs with the axe are all honest. A drop has a 0.5 s pickup delay and a 2.5 block magnet.
- The player does perfect inputs: no hesitation, menus, misclicks or reading. Real players
  will be slower, mostly on the first two minutes.

### What the run showed

- **Cooking burned half of the attempts at Cooking level 1 and the raw item was lost; now it
  burns a quarter** (`BURN_AT_START` in `engine/src/cooking.rs`, or a recipe's `burn_start`),
  falling in a straight line to nothing at `stop_burning`, the mid-teens for the first foods
  (15 for meat, fish and potatoes, 12 for eggs and clay). That was the largest source of
  variance in First Night (47 to 101 s, now 45 to 56 s).
- **Fired clay is still the slowest step**, but a cracked clay now comes back as clay
  (`burnt: "clay"`), so a crack costs two seconds, not the dig. 12 fired clay took about 20
  attempts (35 to 40 s) against about 26 (33 to 55 s) before.
- **The sleeping bag is two feathers and two hides at Crafting level 1** (the hand grid, no
  table). It was seven feathers and two hides in a three by three. Wool and hide or fur still
  need Crafting 5, so the first bed is a junglefowl and rabbit hunt, not a sheep.
- **The Homestead Hearth quest could not finish on the plot, and now can.** It had `after:
  ["a_bed_of_your_own", "where_to_settle"]` and Where to Settle needs three biomes visited;
  the plot is one, sometimes two, so the quest stayed "held, not done" and the farm quests
  chained on it (`a_pit_kiln`, `fire_the_clay`) were held too. Biome visits no longer gate
  the core chain: Homestead Hearth waits only for A Bed of Your Own. Where to Settle is an
  exploration quest of its own with a reward worth the walk.
- **Starting with nothing costs about 20 s, all of it on the first trees**: bare hands punch
  a log in about 2 s against the wooden axe's 1. After the wooden pickaxe the run keeps pace
  with the kit runs. The first night has no torches until Torchlight's coal.
