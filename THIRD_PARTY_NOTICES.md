# Third-party notices

Parts of voxmar are adapted from other open source projects. Each entry names the source,
its author and licence, what we took and where it lives in this repository, and the notice
the licence requires.

Projects we took only ideas from, without copying, are credited in
[INSPIRATIONS.md](INSPIRATIONS.md).

## RoadWeaver

- Source: https://github.com/shiroha-233/RoadWeaver
- Author: shiroha-233
- Licence: MIT
- What we adapted: the trail pathfinding cost model of its potential-field pathfinder
  (contour-following discount, soft and hard grade penalties, quadratic elevation cost,
  fall-line penalty), the trail snapping and merging with hysteresis, and the post-processing
  of paths (relaxing, Catmull-Rom centrelines, a two-pass rise limit, bridge spans and ramps,
  squared smootherstep banks that take the strongest trail rather than adding them). The
  code was rewritten in Rust and retuned for footpaths.
- Where: `crates/worldgen/src/trails/route.rs`, `network.rs` and `path.rs`.

```
MIT License

Copyright (c) 2025 shiroha-233

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Bevy (bloom)

- Source: https://github.com/bevyengine/bevy (`crates/bevy_post_process/src/bloom`, 0.19.1)
- Author: the Bevy contributors
- Licence: MIT or Apache-2.0, at our choice; we take it under MIT
- What we adapted: its bloom: the 13-tap downsample with Karis's firefly weighting on the
  first level, the soft threshold, the 3x3 tent upsample, the sizing of the chain and the
  energy-conserving blend between its levels. Bevy draws it as a render pass per level;
  ours runs the same filters as compute dispatches in one pass (rewritten in our own code).
- Where: `crates/client/src/render/bloom.wgsl`, `post.rs` and the bloom in `display.wgsl`.

```
MIT License

Copyright (c) the Bevy contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## FastNoiseLite

- Source: https://github.com/Auburn/FastNoiseLite (the Rust port, crate `fastnoise-lite` 1.1.1)
- Author: Jordan Peck and contributors
- Licence: MIT
- What we adapted: its 2D and 3D OpenSimplex2 noise, its fractal sums (Brownian motion and
  ridged) and its progressive OpenSimplex2 domain warp, with its gradient and random-vector
  tables and hashing constants, rewritten for NEON to evaluate four points (3D and 2D) or four
  octaves (2D) in step, with selects in place of branches. It returns exactly the crate's
  values; other noise still comes from the crate itself.
- Where: `crates/worldgen/src/noise.rs`.

```
MIT License

Copyright(c) 2023 Jordan Peck (jordan.me2@gmail.com)
Copyright(c) 2023 Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files(the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and / or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions :

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Glimmer shaders (water reflections, refraction and absorption)

- Source: https://github.com/jbritain/glimmer-shaders, files
  `shaders/lib/util/screenSpaceRayTrace.glsl` (itself after a public gist by Belmu),
  `shaders/program/c3_translucents.glsl` and `shaders/lib/water/waterFog.glsl`
- Author: Josh Britain (jbritain)
- Licence: MIT
- Became: `crates/client/src/render/water_surface.wgsl` (`trace`, the screen-space march
  for reflections with its binary refinement; the refraction in `shade_water`, which bends
  the view by the waves' departure from the face normal and keeps the straight view where
  the bent one lands on something in front of the water) and
  `crates/client/src/render/water.wgsl` (light through water as absorption plus
  in-scattering).
- Changed: written for reverse-Z depth, with steps that lengthen geometrically and a
  thickness test scaled for reverse-Z; absorption and scattering follow the biome's water
  colour and the shader pack; the haze in front of the surface is taken out of the scene
  behind before the water acts on it and put back after.

```
MIT License

Copyright (c) 2024 Josh Britain (jbritain)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Tectonic (terrain splines)

- Source: https://github.com/Apollounknowndev/tectonic (version 3.0.25, commit 34241bd)
- Author: Apollo (Apollounknowndev), with contributors HB Stratos, DawnKiro and Uni
- Licence: MIT, as declared in the project's build file (`build.gradle.kts`) and on its
  Modrinth page; the repository carries no licence file, so the notice below is the standard
  MIT text with the author named there.
- What we adapted: the structure and knot values of its terrain density functions: the
  continents, erosion and ridges fields (octave weights and scales, folded with `abs()`),
  the erosion sharpening curve, the continental offset spline over continentalness, erosion
  and ridges, the terrain regions (club, heart, spade and diamond: plateaus, single and
  double valleys, badlands ridges, rolling hills, wet plateaus, two-tier terraces, wetland)
  with their temperature and vegetation indices, the jaggedness on range spines with its
  gradient-shifted ridge detail, and the trench-and-ridge sea floor. Rewritten as our own
  RON expressions, with larger continents and ranges, valley floors kept above the sea for
  our own rivers, and lowlands lifted a few blocks. Minecraft's own data, which Tectonic
  builds on, was not copied.
- Where: `assets/content/base/land.ron`, evaluated by `crates/worldgen/src/router.rs`.

```
MIT License

Copyright (c) Apollo (Apollounknowndev) and Tectonic contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Field recordings from Freesound (rain, thunder, water, hail, caves, lava)

Every recording below is dedicated to the public domain under Creative Commons CC0 1.0
Universal (https://creativecommons.org/publicdomain/zero/1.0/), which requires no notice;
we credit the recordists anyway. Licences were checked on each sound's page on 5 October
2026 (the last five rows on 6 October). We used Freesound's high-quality previews and changed them: cut into short pieces,
filtered (high- and low-pass), levelled, faded in and out, a mono recording made stereo
from two different stretches, a close thunder clap low-passed to sound farther off, and
encoded as MP3. The files are in `assets/content/base/sounds/` and are listed in
`ambience.ron` (rain, drips, stream, lake, waterfall, hail, cave air, lava) and `sounds.ron`
(thunder, swimming, splashes).

| Our files | Recording | Recordist | Source |
| --- | --- | --- | --- |
| `rain_light_1..3.mp3` | rain in the forest atmo field recording | Garuda1982 | https://freesound.org/s/536843/ |
| `rain_heavy_1..3.mp3` | heavy_rain_outside | Gustavo_C | https://freesound.org/s/768870/ |
| `rain_roof_1..3.mp3` | Rain On Tarp Texture.wav | dflee4 | https://freesound.org/s/685596/ |
| `drips_1..3.mp3` | forest drop rain.wav | bruno.auzet | https://freesound.org/s/670303/ |
| `brook_1..3.mp3` | Kervijen babbling creek travelling.wav | bruno.auzet | https://freesound.org/s/690326/ |
| `lake_1..3.mp3` | Waves gentle med cu lake water TTP 24-96 180618.wav | TRP | https://freesound.org/s/573191/ |
| `thunder_near_1.mp3`, `thunder_middle_1.mp3` | th_loud.wav | Pingel | https://freesound.org/s/2689/ |
| `thunder_near_2.mp3`, `thunder_middle_2.mp3` | thunder crack.wav | cognito perceptu | https://freesound.org/s/347853/ |
| `thunder_far_1..3.mp3` | Dry storm thunders | fran_marenco | https://freesound.org/s/796529/ |
| `waterfall_1..3.mp3` | Waterfall sound. | Tom_Kaszuba | https://freesound.org/s/660255/ |
| `hail_1..3.mp3` | Hail and Rain in the Courtyard | qubodup | https://freesound.org/s/162213/ |
| `cave_1..3.mp3` | Quarry Tunnel Ambience 1, Large Splash (a quiet stretch without the splash) | ecfike | https://freesound.org/s/476318/ |
| `lava_1..3.mp3` | Lava Loop 3 (a slowed, processed recording of a chemical boiling) | Fission9 | https://freesound.org/s/474851/ |

## Sound effects and ambience from CC0 recordings (Freesound and OpenGameArt)

The sounds of blocks, tools, actions, fights, the interface and most of the ambience
(`assets/content/base/sounds/` but for the files named above and the creatures' voices, and
`assets/content/core/sounds/`) are made from the recordings below by `tools/sfx/`: cut out,
cleaned, pitched, filtered, layered and levelled. `tools/sfx/used.json` says which recordings
each clip was made from, and `tools/sfx/sources.json` where each came from; a few creatures'
warnings are made from the voices credited in the next section. Every one of the recordings is
CC0 1.0 (public domain dedication, https://creativecommons.org/publicdomain/zero/1.0/), as its
own page said on 29 December 2026; no credit is asked for, and we give it gladly. Freesound's
are its high-quality previews.

<!-- tools/sfx/credits.py writes from here -->

| recordist | recordings |
|---|---|
| 0XMUSEX0 | [DoorCreak.wav](https://freesound.org/s/168650/) |
| 110110010 | [wood_hit.wav](https://freesound.org/s/66396/) |
| 13F_Panska_Koprivikova_Klara | [pouring bucket](https://freesound.org/s/378317/) |
| 13GPanska_Lakota_Jan | [Pumping bicycle air pump](https://freesound.org/s/378359/) |
| 14FPanskaSilovsky_Petr | [Chopping wood.wav](https://freesound.org/s/419928/) |
| 231372 | [Tile scraping](https://freesound.org/s/708905/) |
| abstraktgeneriert | [Breaking Glass #1.wav](https://freesound.org/s/233607/), [Pickaxe #2.wav](https://freesound.org/s/233630/) |
| Abyssmal | [slashkut.wav](https://freesound.org/s/35213/) |
| aerror | [campfire.wav](https://freesound.org/s/350757/) |
| aglinder | [Footsteps Dirt 01](https://freesound.org/s/264469/) |
| airtaxi | [Small bowl.wav](https://freesound.org/s/76888/) |
| alegemaate | [Tear Foliage Grass](https://freesound.org/s/364697/) |
| Ali_6868 | [Digging a Hole and Shovelling Soil/Dirt](https://freesound.org/s/384361/), [Digging a Hole and Shovelling Soil/Dirt 2](https://freesound.org/s/384362/), [Knight Right Footstep Forest/Grass 1 (With Chainmail)](https://freesound.org/s/384894/), [Knight Left Footstep Forest/Grass 4 (With Chainmail)](https://freesound.org/s/384902/) |
| altfuture | [Wood Knocking](https://freesound.org/s/174635/) |
| amholma | [Shower Curtain Slide](https://freesound.org/s/344363/), [Ocean Noise - Surf](https://freesound.org/s/372181/) |
| Andrew.soundscape | [robin song](https://freesound.org/s/671058/) |
| AnemoneBlondie | [E.spring, country lane, robin song.wav](https://freesound.org/s/179505/) |
| Anthousai | [paper - crumple 01.wav](https://freesound.org/s/398898/) |
| Argon098 | [Ghost Breath.wav](https://freesound.org/s/338344/) |
| audible-edge | [Winter wind whistling through window.mp3](https://freesound.org/s/69512/) |
| aUREa | [Wooden Crank, Handle with rope, winding.wav](https://freesound.org/s/491705/) |
| AurielPerson | [charcoal1.wav](https://freesound.org/s/362976/) |
| barkenov | [Heavy Rain and gutter.WAV](https://freesound.org/s/640651/), [soft rain and gutter.WAV](https://freesound.org/s/640652/) |
| bdunis4 | [Drinking.wav](https://freesound.org/s/271456/) |
| bdvictor | [Wheat in the Wind](https://freesound.org/s/240914/) |
| beatmad | [sizzling_frypan.WAV](https://freesound.org/s/201936/) |
| BenjaminNelan | [Frying Pan Sizzle](https://freesound.org/s/353124/) |
| Berwitz | [Watermill.wav](https://freesound.org/s/263583/) |
| betterchinese | [Frog croaking sound effect](https://freesound.org/s/354132/) |
| BillyPalmer | [Glass lid on.wav](https://freesound.org/s/434999/) |
| BinaryMonkFlint | [frog.mp3](https://freesound.org/s/251938/) |
| Bini_trns | [few small branches snapping, close up, high frequency,H6.wav](https://freesound.org/s/354103/) |
| blaukreuz | [imp_01.wav](https://freesound.org/s/52143/), [imp_02.wav](https://freesound.org/s/52144/) |
| blukotek | [hammer v4.wav](https://freesound.org/s/337813/) |
| BMacZero | [Bing1.wav](https://freesound.org/s/96132/) |
| bolkmar | [FX - Swoosh - heavy (for swords, sticks, punches, etc)](https://freesound.org/s/451128/), [FX - Swoosh - Super Slow](https://freesound.org/s/475134/), [FX - Swoosh - Low Pitch](https://freesound.org/s/475135/) |
| BonnyOrbit | [Light rain on street.wav](https://freesound.org/s/380651/) |
| Borgory | [Chewing Crunch Cornflakes Knuspern Schnurpsen Eating Essen Munch](https://freesound.org/s/548367/) |
| bowlingballout | [Cup and Saucer](https://freesound.org/s/568757/) |
| BranndyBottle | [fishingreel_throw.wav](https://freesound.org/s/464697/) |
| braqoon | [arrow_damage.wav](https://freesound.org/s/161098/) |
| Breviceps | [Mud Splat](https://freesound.org/s/445109/), [Cartoon Splat](https://freesound.org/s/445117/), [Cartoon - Splat!](https://freesound.org/s/445118/), [Cartoon - Bat / Mouse Squeak](https://freesound.org/s/445958/), [Chicken clucking](https://freesound.org/s/456803/), [Hot Bubbling Mud](https://freesound.org/s/456806/), [Poultry shears](https://freesound.org/s/457038/), [Owl Hoot](https://freesound.org/s/465697/), [Heavy Rain on  a tent](https://freesound.org/s/484724/) |
| Bricklover | [Water Squelch](https://freesound.org/s/560953/), [Shovel - Sand/Gravel/Snow](https://freesound.org/s/560957/) |
| brktkrgll | [Spectral Ghost Whisper Breeze Whoosh](https://freesound.org/s/856169/) |
| bruno.auzet | [5 meters dive.wav](https://freesound.org/s/529794/) |
| brunoboselli | [Generic Exterior Walla](https://freesound.org/s/634880/) |
| buzbe20 | [swishes.wav](https://freesound.org/s/389771/) |
| Caitlin_100 | [Swipe/Scrape](https://freesound.org/s/398404/) |
| calodas | [Blackbird_Sweden_short.wav](https://freesound.org/s/188370/) |
| cfran789 | [Crunching Leaves.m4a](https://freesound.org/s/444005/), [Breaking A Branch.m4a](https://freesound.org/s/444007/) |
| chathu1982 | [Hay roof burning](https://freesound.org/s/846861/) |
| Christian.Combrinck | [Flint and steel fire starter](https://freesound.org/s/764961/) |
| ChristopherJngs | [Splashing Footsteps Shallow Water](https://freesound.org/s/861369/) |
| Cinetony | [Blackbird singing in garden with rustling trees in background](https://freesound.org/s/565058/) |
| ClaudeDebussy | [Single cricket up close](https://freesound.org/s/428679/) |
| clif_creates | [Hard Candy / Bone Crunch](https://freesound.org/s/392883/) |
| CmdRobot | [Clicking Engine Cooldown](https://freesound.org/s/539514/) |
| cognito perceptu | [hammering 2.wav](https://freesound.org/s/17012/), [crunchy leaves.wav](https://freesound.org/s/17125/) |
| Cornwallis89 | [Gravel/Sand Walking 1](https://freesound.org/s/244590/) |
| craigsmith | [G56-22-Sandstorm.wav](https://freesound.org/s/438877/), [R17-45-Wood Carving.wav](https://freesound.org/s/481852/), [R22-41-Whittle Wood with Knife.wav](https://freesound.org/s/481889/), [R26-21-Metal Hand Tools on Stone.wav](https://freesound.org/s/487084/) |
| CraigSnedeker | [Ripping Clothing](https://freesound.org/s/221680/) |
| crashoverride6 | [Wind Gust](https://freesound.org/s/146932/) |
| D4XX | [Single Horse Galopp](https://freesound.org/s/564628/), [Wood Pigeon Call](https://freesound.org/s/607224/), [Great Tit](https://freesound.org/s/607242/) |
| daandraait | [SLOW HEARTBEAT](https://freesound.org/s/249716/) |
| dasebr | [Breaking a glass bottle](https://freesound.org/s/212698/) |
| Defelozedd94 | [Crickets At Night - Clean sound](https://freesound.org/s/522298/) |
| deleted_user_2104797 | [Crack of branch 3.wav](https://freesound.org/s/164472/), [Door open and close.wav](https://freesound.org/s/164524/), [Water_drop_4.wav](https://freesound.org/s/166318/), [Water_drop_6.wav](https://freesound.org/s/166320/), [Water_drop_9.wav](https://freesound.org/s/166325/), [Body fall 2.wav](https://freesound.org/s/325269/), [Body fall 1.wav](https://freesound.org/s/325270/), [Body fall_04.wav](https://freesound.org/s/346692/), [Body fall_03.wav](https://freesound.org/s/346693/), [Body fall_02.wav](https://freesound.org/s/346694/), [Body fall_01.wav](https://freesound.org/s/346695/) |
| deleted_user_958643 | [Raven call.wav](https://freesound.org/s/328846/) |
| Denis Chapon | [big wooden door open close.wav](https://freesound.org/s/191814/) |
| Department64 | [tree_creak_04.wav](https://freesound.org/s/95262/) |
| deraj | [Pop sound](https://freesound.org/s/202230/) |
| dethrok | [Cicadas](https://freesound.org/s/272168/) |
| dhallcomposer | [Looping Gentle Wind Ambience on an Open Desert Plain.wav](https://freesound.org/s/697217/) |
| dr19 | [Shovel_dirt.wav](https://freesound.org/s/353907/) |
| dragonmin | [walk_indoor_barefoot.mp3](https://freesound.org/s/554592/) |
| dslrguide | [Scraping Stone](https://freesound.org/s/321488/), [Tiny Splash](https://freesound.org/s/321490/) |
| dvdfu | [Kalimba C2](https://freesound.org/s/536550/) |
| Dvideoguy | [Hammering.wav](https://freesound.org/s/207782/) |
| ecfike | [A Tree Falling Down.wav](https://freesound.org/s/139952/) |
| egomassive | [Chop.ogg](https://freesound.org/s/536736/), [Frog.ogg](https://freesound.org/s/536759/) |
| Elanor1995 | [Tawny owl.wav](https://freesound.org/s/688869/) |
| Electroviolence | [Dripping water](https://freesound.org/s/234554/) |
| elle-trudgett | [Sigh1.wav](https://freesound.org/s/146769/) |
| elliott.klein | [Water pouring](https://freesound.org/s/162759/) |
| ericnorcross81 | [Bones Crushing (celery crushed in hand)](https://freesound.org/s/574751/), [Bone Breaks (celery snaps)](https://freesound.org/s/574752/) |
| ErikCruzDev | [Woosh](https://freesound.org/s/735900/), [Whip woosh](https://freesound.org/s/735907/) |
| esperar | [sheep 3.mp3](https://freesound.org/s/171149/), [sheep 2.mp3](https://freesound.org/s/171151/) |
| ethanchase7744 | [Epic Sword Clang 2.wav](https://freesound.org/s/439538/), [Sword Fast Unsheath.wav](https://freesound.org/s/468695/) |
| f3bbbo | [Digging in wet course sand (raw file)](https://freesound.org/s/651294/) |
| FairhavenCollection | [Cooing Doves](https://freesound.org/s/271038/), [Scuttling in the Bushes](https://freesound.org/s/874461/) |
| felix.blume | [Wind blowing into some cactus spine, on the top of the mountain, in the desert of Atacama (Chile).](https://freesound.org/s/156414/) |
| Fenodyrie | [rowing boat from inside.wav](https://freesound.org/s/588307/) |
| Fission9 | [Planks Clattering](https://freesound.org/s/478238/), [Underwater Ambience](https://freesound.org/s/504641/), [Hiking Boot Footsteps on Grass](https://freesound.org/s/521587/), [Hiking Boot Footsteps on Wooden Planks](https://freesound.org/s/521589/), [Hiking Boot Footsteps on Stone](https://freesound.org/s/521590/), [Rock Splash](https://freesound.org/s/583348/) |
| florianreichelt | [Footsteps on hollow wood](https://freesound.org/s/459970/), [bonfire flames sizzling](https://freesound.org/s/563764/) |
| FocusBay | [Falling In Dirt.wav](https://freesound.org/s/210867/) |
| fotoshop | [Fabric Rip.wav](https://freesound.org/s/93346/) |
| Framing_Noise | [Hawk,Cry,Bird,Ext.wav](https://freesound.org/s/319619/) |
| freefire66 | [My Sword Hit 1.wav.wav](https://freesound.org/s/175949/) |
| freemaster2 | [Robin](https://freesound.org/s/402381/) |
| Fugeni | [Empty Beer Bottles Clinking, Clanking.wav](https://freesound.org/s/416288/) |
| GameAudio | [Click - Wooden 2](https://freesound.org/s/220196/), [Basic Click Wooden](https://freesound.org/s/220200/) |
| Garuda1982 | [Meadow with many insects chirps atmo field recording](https://freesound.org/s/529573/) |
| GaussTheWizard | [swing.mp3](https://freesound.org/s/367182/) |
| giddster | [Frying meat](https://freesound.org/s/387968/), [Raindrops on window sill 2](https://freesound.org/s/394935/) |
| gladkiy | [breaking_glass_mirror_Rode_NTG3.wav](https://freesound.org/s/276938/), [Bako National Park, Borneo Island, Rain Forest Ambience daytime 01.10.2013 Roland R-26 OMNI Mics.wav](https://freesound.org/s/333225/) |
| greysound | [FrogsAndCrickets_ExcerptA_JMA_24Bit_48k.wav](https://freesound.org/s/32654/) |
| Gutek | [Snow removing.mp3](https://freesound.org/s/201888/) |
| guynoland | [Parrots.m4a](https://freesound.org/s/549881/) |
| Hakren | [Iron-Wood Slam](https://freesound.org/s/372877/) |
| harrietniamh | [Wooden Chair Move.mp3](https://freesound.org/s/219677/) |
| haulaway | [Domestic Dove Coo](https://freesound.org/s/735366/) |
| HECKFRICKER | [Single Cricket Chirping, Close Perspective 01](https://freesound.org/s/753271/) |
| i_luv_soundz | [Lake at night 1.aif](https://freesound.org/s/412942/) |
| iampagan | [Droplets in a cave](https://freesound.org/s/177031/) |
| iankath | [Furnace.WAV](https://freesound.org/s/173991/) |
| IanStarGem | [Switch Flip #2](https://freesound.org/s/278204/) |
| IENBA | [Gore Cabbage](https://freesound.org/s/607909/), [Fabric Flapping](https://freesound.org/s/701647/) |
| ihitokage | [Slap 2](https://freesound.org/s/395347/), [Sword stab 4](https://freesound.org/s/395365/), [Sword stab 3](https://freesound.org/s/395372/), [Sword stab 2](https://freesound.org/s/395373/) |
| IJerry2595I | [Cracking](https://freesound.org/s/316603/) |
| IndigoRay | [Belt Buckle](https://freesound.org/s/331719/) |
| indirect | [Bucket drop into the well with water spilling Far](https://freesound.org/s/448115/) |
| inoshirodesign | [singing bowl strike sound](https://freesound.org/s/271370/) |
| iwanPlays | [Bricks/Stones/Rocks/Gravel Falling](https://freesound.org/s/567249/), [Dropping Rocks](https://freesound.org/s/567250/), [Stones Falling](https://freesound.org/s/567251/) |
| Jace | [Coin dropping.wav](https://freesound.org/s/17502/) |
| jackthemurray | [Brick dropped on other bricks](https://freesound.org/s/429402/) |
| Jae-Aye | [Bowl Put Down On Table.wav](https://freesound.org/s/528894/) |
| JarredGibb | [Door - Cupboard 08.wav](https://freesound.org/s/219484/), [Door - Cupboard 06.wav](https://freesound.org/s/219486/), [Door - Creak.wav](https://freesound.org/s/219499/), [Pig - Multiple Snorts 4 - 96kHz.wav](https://freesound.org/s/233181/), [Pig - Multiple Snorts 3 (2 pigs) - 96kHz.wav](https://freesound.org/s/233182/), [Pig - Multiple Snorts 2 (2 pigs) - 96kHz.wav](https://freesound.org/s/233183/) |
| JellyDaisies | [Pencil Scribble (9)](https://freesound.org/s/761665/) |
| jergonda | [Hang Man's Rope](https://freesound.org/s/254735/) |
| JHo3000 | [Coconuts hit together then fall onto a wood floor](https://freesound.org/s/693517/) |
| JKata | [CourtshipDrummingOfWoodpecker.wav](https://freesound.org/s/620236/) |
| Joao_Janz | [Roulette Wheel Spin Loop 1_1](https://freesound.org/s/482663/) |
| joedeshon | [squeak_01.wav](https://freesound.org/s/339184/) |
| JoeDinesSound | [ARROW_SHOOT_SINGLE_03](https://freesound.org/s/534940/), [ARROW_WOOD_IMPACT_SINGLE_ARCHERY_01](https://freesound.org/s/534956/) |
| Jofae | [Angry Pig Oinking](https://freesound.org/s/352698/) |
| JohnBuhr | [Sword_Clash (9).wav](https://freesound.org/s/326867/) |
| Johnny2810 | [cloth_rip.mp3](https://freesound.org/s/507756/) |
| jpnien | [Wind strong JPN.wav](https://freesound.org/s/97397/) |
| juancamiloorjuela | [Maraca Rolling](https://freesound.org/s/204658/) |
| Julien_Matthey | [JM_IMPACT_01c - Snow on cement.wav](https://freesound.org/s/167080/) |
| Kate_is_yellow | [Sawing into plank of wood using hand saw: Fast movement, scraping sounds, hollow sounding. Pauses in movement. Recorded with ZoomH6, with Rifle Microphone.](https://freesound.org/s/708202/) |
| katzlbt | [frog_quak.mp3](https://freesound.org/s/361117/) |
| kevinkace | [Barrel Break 3.wav](https://freesound.org/s/66771/) |
| keweldog | [breeze.wav](https://freesound.org/s/181801/) |
| Kingcornz | [Howling wolves](https://freesound.org/s/378334/) |
| kingsrow | [Fire Crackling 01.wav](https://freesound.org/s/181563/) |
| Kinoton | [Forest, Winter, Light Wind](https://freesound.org/s/352436/), [Clay Pottery Drop ’n’ Break](https://freesound.org/s/399080/), [Dark Cave Drone](https://freesound.org/s/421826/), [Big Tree Fall in Forest](https://freesound.org/s/494071/) |
| kvgarlic | [SummerNighthawkandInsects19August2014.wav](https://freesound.org/s/245393/), [HawkMP3VersionWinterJan22nd2017.mp3](https://freesound.org/s/377759/) |
| kyles | [wood window shutter very stiff heavy creak on offmic.flac](https://freesound.org/s/450381/) |
| LamaMakesMusic | [Wood_Bones_Break_Quick_Dry - 01.wav](https://freesound.org/s/403645/) |
| LampEight | [Wood panel small snap crack prise](https://freesound.org/s/400653/) |
| LanooskiProductions | [Ding.wav](https://freesound.org/s/394795/) |
| leonelmail | [BODY FALL - V HVY - DIRT](https://freesound.org/s/504626/) |
| lextrack | [Strong wind](https://freesound.org/s/344887/) |
| Lightnessko | [Creaking](https://freesound.org/s/390323/) |
| LilMati | [Page Turn 01](https://freesound.org/s/397548/) |
| lmr9 | [Wine glass clink deeper.wav](https://freesound.org/s/178178/) |
| LookIMadeAThing | [Basic Fire whoosh](https://freesound.org/s/260554/), [Basic Fire Whoosh 2](https://freesound.org/s/260555/) |
| loudernoises | [Sword Clash](https://freesound.org/s/334169/) |
| LozKaye | [BurmaBell.aif](https://freesound.org/s/94024/) |
| LucasDuff | [Squelch.mp3](https://freesound.org/s/516643/) |
| LuttoAudio | [Glass Ting.wav](https://freesound.org/s/170237/) |
| Lydmakeren | [Seagulls_short.wav](https://freesound.org/s/510917/) |
| m_delaparra | [Mug Breaking.wav](https://freesound.org/s/338018/) |
| Magdaadga | [walking the leaves](https://freesound.org/s/420390/) |
| magnuswaker | [Meaty Splosh](https://freesound.org/s/528834/) |
| mannhawks | [snow.wav](https://freesound.org/s/261615/) |
| matt_beer | [timber tree falling 2](https://freesound.org/s/515312/), [timber tree falling 1](https://freesound.org/s/515313/) |
| matthewHoldenSound | [OWI_Bow Srting 2.wav](https://freesound.org/s/542517/) |
| Mediaman57 | [Stone,Block,Drag,Wood,Grind.wav](https://freesound.org/s/347149/) |
| metrostock99 | [EARTHQUAKE OR DISTANT SPACE SHUTTLE RUMBLE.WAV](https://freesound.org/s/203281/) |
| MHockett | [SplittingWood.wav](https://freesound.org/s/249158/) |
| mhtaylor67 | [Gate Latch](https://freesound.org/s/126041/) |
| michorvath | [Anvil Hit 2](https://freesound.org/s/270588/), [Anvil Hit 1](https://freesound.org/s/270589/) |
| miekyj | [creaking floor OWI.wav](https://freesound.org/s/326460/) |
| monsterthing | [Boiling Pot of Water](https://freesound.org/s/456382/) |
| morganpurkis | [Volcano.wav](https://freesound.org/s/385098/) |
| morganveilleux | [water splash- small](https://freesound.org/s/390005/) |
| moxobna | [dishes.wav](https://freesound.org/s/33986/), [1103campfire1.wav](https://freesound.org/s/62487/) |
| mrmccormack | [MrM_CeleryBreaking.wav](https://freesound.org/s/116595/) |
| myrinvp | [Jungle, Tropical birds and insects](https://freesound.org/s/423711/) |
| nahmandub | [Bell at Daitokuji temple,kyoto.wav](https://freesound.org/s/131348/) |
| naturenotesuk | [Blue Tit and Great Tit](https://freesound.org/s/427402/), [Great Spotted Woodpecker](https://freesound.org/s/428146/) |
| NaturesTemper | [Wolf howl](https://freesound.org/s/398430/) |
| NearTheAtmoshphere | [Stretch - Short](https://freesound.org/s/676988/) |
| neilsher | [Knife Draw.wav](https://freesound.org/s/411741/) |
| NeoSpica | [Drawing knife](https://freesound.org/s/504609/), [Rock Smash](https://freesound.org/s/512243/) |
| newagesoup | [PUNCH-BOXING-04.wav](https://freesound.org/s/348241/), [PUNCH-BOXING-03.wav](https://freesound.org/s/348242/), [PUNCH-BOXING-02.wav](https://freesound.org/s/348243/), [PUNCH-BOXING-01.wav](https://freesound.org/s/348244/), [Graham Cracker Steps](https://freesound.org/s/414310/) |
| nigelcoop | [crow.wav](https://freesound.org/s/75162/) |
| Nightflame | [Glass Clink](https://freesound.org/s/397597/) |
| njjjjjjjjjjjjjjjjjjjjjjjj | [Tap on Shoulder](https://freesound.org/s/566685/) |
| NoisyRedFox | [Pickaxe3](https://freesound.org/s/760567/) |
| Noted451 | [Ocean Waves.wav](https://freesound.org/s/531015/) |
| Nox_Sound | [Footsteps_Mountain_Boots_Mud_Mono.wav](https://freesound.org/s/548384/), [Foley_Impact_Stones_Strong_Debris_Stereo_DS.wav](https://freesound.org/s/554148/), [Foley_Natural_Water_Jump_Mono.wav](https://freesound.org/s/585744/), [Footsteps_Mountain_Boots_Snow_Walk_Mono.wav](https://freesound.org/s/613849/) |
| odditonic | [Sip of coffee, swallow then "ah"](https://freesound.org/s/194808/) |
| omerbhatti34 | [Arrow Impact](https://freesound.org/s/521552/) |
| ondrosik | [water_wheel.wav](https://freesound.org/s/195324/) |
| operative311 | [New Recording dig.m4a](https://freesound.org/s/703165/) |
| OverlookHotelRecords | [Opening Antique Trunk - Latches and Opening.wav](https://freesound.org/s/271378/) |
| OwlStorm | [Kitchen Dish Clank](https://freesound.org/s/209009/), [Blanket Movement 3](https://freesound.org/s/320141/), [Blanket Movement 4](https://freesound.org/s/320142/), [Blanket Movement 5](https://freesound.org/s/320143/), [Blanket Movement 6](https://freesound.org/s/320144/) |
| Pagey1969 | [deeper saw wood.wav](https://freesound.org/s/566037/), [Saw wood 3.wav](https://freesound.org/s/566040/) |
| Paresh | [wolves.wav](https://freesound.org/s/158780/) |
| parkersenk | [Crunching Leaves](https://freesound.org/s/444485/) |
| partheeban | [turnPage.mp3](https://freesound.org/s/457767/) |
| patchytherat | [moving stone platform.wav](https://freesound.org/s/530988/) |
| paulprit | [Jungle River Sounds.wav](https://freesound.org/s/507106/) |
| Paveroux | [Bow Drawn](https://freesound.org/s/490556/) |
| phatcorns | [Apple Bite](https://freesound.org/s/250106/) |
| pillonoise | [bees - a lot of them](https://freesound.org/s/353198/) |
| PostProdDog | [Heavy stone door opens](https://freesound.org/s/578490/), [Heavy stone door opens 2](https://freesound.org/s/578491/) |
| ProductionNow | [Bubbling Mud with Steam](https://freesound.org/s/352904/) |
| Q.K. | [Crows_02.wav](https://freesound.org/s/56234/), [Water_Drink.wav](https://freesound.org/s/56270/) |
| Qat | [unsheath_sword.wav](https://freesound.org/s/107589/) |
| qubodup | [Sticky Mouth Sounds](https://freesound.org/s/50943/), [Swosh Sword Swing](https://freesound.org/s/59992/), [Sword or Bullet Swish/Swosh 12.flac](https://freesound.org/s/59999/), [Fast Sword Swing Sound](https://freesound.org/s/60004/), [Swipe Whoosh](https://freesound.org/s/60007/), [swosh-22.flac](https://freesound.org/s/60009/), [Whoosh](https://freesound.org/s/60013/), [Swosh swoosh whoosh air sound, free, high quality](https://freesound.org/s/60026/), [Rattle Egg](https://freesound.org/s/171935/), [Jump Landing (remix MentalSanityOff's jumping 148796)](https://freesound.org/s/172960/), [Whip Sound](https://freesound.org/s/182577/), [Gathering Stone Resources.flac](https://freesound.org/s/184383/), [Creaking Metal Wire of Wooden Gate](https://freesound.org/s/861827/) |
| Qvantor | [Short Punchy Boom](https://freesound.org/s/879261/), [Low Thud](https://freesound.org/s/879272/) |
| ralph.whitehead | [Coin Bag Jangling Shake.wav](https://freesound.org/s/565700/) |
| ramattahatta | [FishFlappingTail.wav](https://freesound.org/s/649003/) |
| rempen | [Forest dry leaves walk. .wav](https://freesound.org/s/274833/) |
| richwise | [Blackbird (isolated)](https://freesound.org/s/811988/) |
| Rickplayer | [Metal Impact](https://freesound.org/s/530486/) |
| ristooooo1 | [Bubbles 003.wav](https://freesound.org/s/539820/), [Bubbles 002.wav](https://freesound.org/s/539822/) |
| Rmutt | [Mooring Rope.wav](https://freesound.org/s/145721/) |
| rolandseer | [MONEY_001.wav](https://freesound.org/s/443334/) |
| RoofDog | [Apple Bite Quick.wav](https://freesound.org/s/79240/) |
| Rookster | [Paper_Flip_04](https://freesound.org/s/615334/), [Paper_Flip_03](https://freesound.org/s/615335/), [Paper_Flip_01](https://freesound.org/s/615337/) |
| Roxis_Boy | [Bottle clink](https://freesound.org/s/401620/) |
| Rudmer_Rotteveel | [Chicken Single Alarm Call](https://freesound.org/s/316920/), [Chicken Alarm Call full with Occasional bird sound](https://freesound.org/s/316921/), [Creaking Wood 4 Steps](https://freesound.org/s/502507/), [Small Padlock Opening](https://freesound.org/s/536414/) |
| RutgerMuller | [Curtains Opening or Closing.wav](https://freesound.org/s/51137/), [Curtains Opening or Closing 2.wav](https://freesound.org/s/51138/) |
| ryancacophony | [creaky chair.wav](https://freesound.org/s/201992/) |
| Ryding | [Skinnjacka.wav](https://freesound.org/s/97167/) |
| Sadiquecat | [Footsteps on light gravel path stride 1](https://freesound.org/s/688594/), [Footsteps on light gravel path stride 4](https://freesound.org/s/688596/) |
| samararaine | [Bonfire Being Lit](https://freesound.org/s/186374/) |
| SamsterBirdies | [Sword draw unsheathe](https://freesound.org/s/581594/) |
| SamuelGremaud | [FIRE - 2](https://freesound.org/s/459392/) |
| Sandermotions | [Nature sounds frog 1.WAV](https://freesound.org/s/278868/) |
| saturdaysoundguy | [Arrow Loose and Flyby](https://freesound.org/s/394180/), [ARCHERY flyby 2.wav](https://freesound.org/s/394181/), [Slingshot Fly by 2.wav](https://freesound.org/s/394186/) |
| savataivanov | [Foot_Step_grit_Sand.wav](https://freesound.org/s/384082/) |
| Selulance | [Cave Water Droplet 1.WAV](https://freesound.org/s/395258/), [Cave Water Droplet 2.wav](https://freesound.org/s/395259/) |
| Shamewap | [Tea Pot Lid; Opening.wav](https://freesound.org/s/389685/) |
| shaunhillyard | [Frog Croaking (UK Common Frog)](https://freesound.org/s/532235/) |
| Sheyvan | [Gravel Stone Dirt Debris Falling Small 1 3](https://freesound.org/s/569736/), [Gravel Stone Dirt Debris Falling Small 1 4](https://freesound.org/s/569737/), [Gravel Stone Dirt Debris Falling Small 1 12](https://freesound.org/s/569745/), [Gravel Stone Dirt Debris Falling Small 1 13](https://freesound.org/s/569746/) |
| slugzilla | [desertwind1FINAL.wav](https://freesound.org/s/112296/) |
| Snapper4298 | [sea gulls.wav](https://freesound.org/s/166703/) |
| SoundCollectah | [stone falls and breaks low pitch.aiff](https://freesound.org/s/109360/) |
| SoundDesignForYou | [Landing On The Ground (2)](https://freesound.org/s/646660/), [Landing On The Ground (1)](https://freesound.org/s/646661/) |
| SoundsForHim | [Slam door.MP3](https://freesound.org/s/395653/) |
| SpaceJoe | [Lock 3 - Open Lock 1.wav](https://freesound.org/s/342702/), [Lock 3 - Open Lock 2.wav](https://freesound.org/s/342707/), [Misc Lock Picks.wav](https://freesound.org/s/342712/) |
| spookymodem | [Chest Opening.wav](https://freesound.org/s/202092/) |
| spycrah | [Sword clash 1.wav](https://freesound.org/s/471095/) |
| squareal | [Match Sizzle 03](https://freesound.org/s/237406/), [Match Sizzle 02](https://freesound.org/s/237407/) |
| squashy555 | [wind whistling spooky haunted howling](https://freesound.org/s/331892/), [Seagull on beach](https://freesound.org/s/353416/) |
| stackpool | [baldeagle-flap_and_cry.ogg](https://freesound.org/s/39338/) |
| steffcaffrey | [Small Bell #2](https://freesound.org/s/452379/) |
| Stek59 | [Autumn wind and dry leaves.wav](https://freesound.org/s/457318/) |
| steprock | [Treasure Chest Open](https://freesound.org/s/771164/) |
| sterferny | [Stream.wav](https://freesound.org/s/382322/) |
| straget | [Going on a forest road gravel and grass.wav](https://freesound.org/s/411206/), [Great Tit.wav](https://freesound.org/s/418102/) |
| strangy | [wind in the grass small town](https://freesound.org/s/176252/) |
| sturmankin | [ceramic_17a_boots_walk.wav](https://freesound.org/s/272123/) |
| SubwaySandwitch420 | [door knock](https://freesound.org/s/540770/) |
| suonidigenova | [Boat_Chain_Creaking.wav](https://freesound.org/s/55034/) |
| surrey_film | [Nightjar short.aif](https://freesound.org/s/86343/) |
| swordofkings128 | [Splash](https://freesound.org/s/398032/) |
| szegvari | [Digging20200426-125956_01.wav](https://freesound.org/s/515087/) |
| Tairblenn | [Flint and Steel.mp3](https://freesound.org/s/538024/) |
| taman21 | [Shoveling Snow.mp3](https://freesound.org/s/506875/) |
| tammarpokk | [ice storm](https://freesound.org/s/420596/) |
| tbsounddesigns | [POOL SWIMMING R-L](https://freesound.org/s/530158/) |
| tec_studio | [Walking1_gravel.wav](https://freesound.org/s/98491/), [temple_bell_002.wav](https://freesound.org/s/668647/) |
| the_semen_incident | [cig_extinguish.wav](https://freesound.org/s/155660/) |
| thedapperdan | [Biting an Apple](https://freesound.org/s/199923/) |
| thegoosington | [HOOT.wav](https://freesound.org/s/454842/) |
| TheWoodlandNomad | [Fire Crackle with Roaring Chimney](https://freesound.org/s/363091/), [Fire Crackle and Flames 002](https://freesound.org/s/363092/), [Fire Crackle and Flames 001](https://freesound.org/s/363093/) |
| TiesWijnen | [Cooking, boiling](https://freesound.org/s/364903/) |
| timgormly | [Spirit-Breath1.aif](https://freesound.org/s/152721/) |
| ToaTom | [tiles smashing.mp3](https://freesound.org/s/148036/) |
| toefur | [suitcase-down-3.aif](https://freesound.org/s/288938/), [suitcase-down-5.aif](https://freesound.org/s/288942/) |
| tom_woysky | [Bees in hive (beehive)](https://freesound.org/s/243011/) |
| tompallant | [Pig_Grunts_Snorts_Breathing_Hackney_City_Farm.wav](https://freesound.org/s/257858/) |
| Twisted_Euphoria | [Arrow Impact](https://freesound.org/s/205938/) |
| uagadugu | [Cracking Earthquake (cracking soil, cracking stone)](https://freesound.org/s/222521/) |
| unfa | [Glass Break](https://freesound.org/s/221528/) |
| Unicornaphobist | [Glass Tap.wav](https://freesound.org/s/262958/) |
| unkleceeg | [Chair creaking back and forth 01.wav](https://freesound.org/s/276473/) |
| v23 | [Angry big dog barking - Far (d15).wav](https://freesound.org/s/440865/) |
| ValentinPetiteau | [Cloth - heavy - shake - run - trouser.wav](https://freesound.org/s/624478/) |
| venaportae | [rain in tent.wav](https://freesound.org/s/174874/) |
| Veridiansunrise | [Log Split](https://freesound.org/s/177045/) |
| vestibule-door | [heavy thumps on stone.wav](https://freesound.org/s/669719/) |
| vibe_crc | [pouring_water_3.wav](https://freesound.org/s/51432/) |
| VKProduktion | [Forest_Birds (loop) 02.wav](https://freesound.org/s/231537/) |
| Vrymaa | [Debris - Jar & clay tiles](https://freesound.org/s/734610/), [Body - Fall, heavy dangerous](https://freesound.org/s/734629/), [Ice - Lake fractures](https://freesound.org/s/737896/) |
| wadaltmon | [Bite (Apple)](https://freesound.org/s/275015/) |
| Wagna | [sandfall3.wav](https://freesound.org/s/326301/), [sandfall2.wav](https://freesound.org/s/326302/), [sandfall5.wav](https://freesound.org/s/326304/) |
| Walter_Odington | [chimney wind 2.wav](https://freesound.org/s/26190/) |
| WasabiWielder | [Clothes Rustling 2](https://freesound.org/s/334218/), [Clothes Rustling 1](https://freesound.org/s/334219/) |
| Wax_vibe | [Small dog barking.wav](https://freesound.org/s/635877/) |
| wjoojoo | [underwater_ambience_lake_lbj_08232013_1.flac](https://freesound.org/s/197751/) |
| wjtaylor | [door_close](https://freesound.org/s/266682/), [door_knock.wav](https://freesound.org/s/268500/) |
| xkeril | [Axe chopping wood](https://freesound.org/s/753925/) |
| Yin_Yang_Jake007 | [Swamp Gas.mp3](https://freesound.org/s/411887/), [Shovelling Dirt.mp3](https://freesound.org/s/415303/) |
| Yuval | [footsteps grass.wav](https://freesound.org/s/206030/) |
| Za-Games | [Flint Strike](https://freesound.org/s/539973/) |
| zachrau | [Sheep bleating](https://freesound.org/s/362283/), [Woodpecker drumming in a pine forest](https://freesound.org/s/867542/) |
| zepurple | [cut rope.wav](https://freesound.org/s/540266/), [tree shake.wav](https://freesound.org/s/540278/) |

| pack (OpenGameArt) | author | page |
|---|---|---|
| Swishes Sound Pack | artisticdude | https://opengameart.org/content/swishes-sound-pack |
| Fantozzi's Footsteps (Grass/Sand & Stone) | Fantozzi | https://opengameart.org/content/fantozzis-footsteps-grasssand-stone |
| 50 RPG sound effects | Kenney (kenney.nl) | https://opengameart.org/content/50-rpg-sound-effects |
| 75 CC0 breaking / falling / hit sfx | rubberduck | https://opengameart.org/content/75-cc0-breaking-falling-hit-sfx |
| 80 CC0 creature SFX | rubberduck | https://opengameart.org/content/80-cc0-creature-sfx |
| 100 CC0 metal and wood SFX | rubberduck | https://opengameart.org/content/100-cc0-metal-and-wood-sfx |
| 80 CC0 RPG SFX | rubberduck | https://opengameart.org/content/80-cc0-rpg-sfx |
| 40 CC0 water / splash / slime SFX | rubberduck | https://opengameart.org/content/40-cc0-water-splash-slime-sfx |

<!-- to here -->

## Creature sounds from Freesound (animal voices)

The creatures' voices (`assets/content/base/sounds/creatures/`, listed in
`assets/content/base/creature_sounds.ron`) were cut from the Freesound recordings below,
whose licences were checked on each sound's page on 6 October 2026. We used Freesound's
high-quality previews and changed them: cut into single calls, high-passed and lightly
denoised, faded in and out, levelled, some sped up or slowed down (hurt cries and dying
calls are made from calls), mixed to mono and encoded as Ogg Vorbis. The game also plays
them faster or slower for each creature's size and shimmers the aether creatures' ones.

Licensed under Creative Commons Attribution 4.0 International
(https://creativecommons.org/licenses/by/4.0/), each credited to its recordist as
Freesound asks; "Fox Call - Cleanup of sound by Janneair" is Copyright 2013 Iwan
Gabovitch (qubodup), CC-BY, cleaned up from Janneair's recording. The Finnish
Broadcasting Company's bear recording is "Karhut murisevat / A couple of bears growling,
brown bear" by Yle Arkisto (YleArkisto), recorded at Ähtäri zoo in 1975.

| Our files | Recording | Recordist | Source |
| --- | --- | --- | --- |
| `horse/` graze_1, graze_2, graze_3, graze_4, graze_5, graze_6 | Horse Eating 4416.wav | crattray1997 | https://freesound.org/people/crattray1997/sounds/578138/ |
| `deer/` death_2, ready_1, ready_2 | 20100912.22h.10m.roaring.wav | dobroide | https://freesound.org/people/dobroide/sounds/104655/ |
| `heron/` alert_1, alert_2, alert_3, alert_4, call_1, call_2, call_3, hurt_1 | 20081221.grey.heron.wav | dobroide | https://freesound.org/people/dobroide/sounds/65264/ |
| `squirrel/` alert_5, alert_6 | angry-squirrel1.wav | echobones | https://freesound.org/people/echobones/sounds/122261/ |
| `fox/` call_3, hurt_2 | Fox, Vocal Cry, Distant, 01.wav | InspectorJ | https://freesound.org/people/InspectorJ/sounds/485009/ |
| `grazer_small/` graze_1, graze_2, graze_3 | sheep eating close MONO 004.mp3 | klankbeeld | https://freesound.org/people/klankbeeld/sounds/625479/ |
| `toad/` idle_1 | Low Toad Groan | Metris | https://freesound.org/people/Metris/sounds/721978/ |
| `grazer_large/` graze_4, graze_5 | Cow Chewing On Grass | OpenWindow_2023_Group_14 | https://freesound.org/people/OpenWindow_2023_Group_14/sounds/707941/ |
| `fox/` call_1, call_2, idle_1, idle_2, idle_3 | Fox Call - Cleanup of sound by Janneair | qubodup | https://freesound.org/people/qubodup/sounds/192782/ |
| `pheasant/` alert_4, ready_1, ready_2 | Pheasant-male-crow with wing flap | Sonic-ranger | https://freesound.org/people/Sonic-ranger/sounds/234382/ |
| `bear/` alert_1, alert_2, attack_1, attack_2, attack_3, call_1, call_2, death_1, hurt_1, idle_1, idle_2, idle_3 | Karhut murisevat / A couple of bears growling, brown bear | YleArkisto | https://freesound.org/people/YleArkisto/sounds/249441/ |

Dedicated to the public domain under Creative Commons CC0 1.0 Universal
(https://creativecommons.org/publicdomain/zero/1.0/), which requires no notice; we credit
the recordists anyway. Many come from TheKingOfGeeks360's "Critter Zone" pack of zoo and
farm recordings.

| Our files | Recording | Recordist | Source |
| --- | --- | --- | --- |
| `camel/` alert_1, call_1, death_1, hurt_1 | Camelids - Dromedary; Single; Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/801959/ |
| `camel/` idle_1 | Camelids - Dromedary; Single; Medium Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/848099/ |
| `camel/` idle_2 | Camelids - Alpaca; Moan, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/840890/ |
| `camel/` idle_3 | Camelids - Alpaca; Two Moans, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/839524/ |
| `parrot/` alert_1, idle_2 | Parrots - Sulfur-crested Cockatoo | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/844340/ |
| `parrot/` call_1, call_2 | Parrots - Blue-and-Gold Macaw; Long Calls, Medium Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/846538/ |
| `parrot/` call_3, death_1 | Parrots - Blue-and-Gold Macaw; Long Call | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/844349/ |
| `parrot/` hurt_1, idle_1 | Parrots - Goffin's Cockatoo, Squawk | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/759965/ |
| `cavy/` idle_1, idle_2, idle_3 | capybara | %D0%9A%D0%B0%D0%BF%D1%8B%D0%B1%D0%B0%D1%80%D0%B0_12345 | https://freesound.org/people/%D0%9A%D0%B0%D0%BF%D1%8B%D0%B1%D0%B0%D1%80%D0%B0_12345/sounds/849980/ |
| `wolf/` alert_4 | dog_growling 2.wav | 15GPanskaBokstefflova_Nicola | https://freesound.org/people/15GPanskaBokstefflova_Nicola/sounds/461518/ |
| `wolf/` death_1, idle_1, idle_2, ready_1, ready_2 | dog_whining 1.wav | 15GPanskaBokstefflova_Nicola | https://freesound.org/people/15GPanskaBokstefflova_Nicola/sounds/461527/ |
| `slime/` hurt_1 | Slime 27.wav | Archos | https://freesound.org/people/Archos/sounds/433840/ |
| `zombie/` attack_1 | Zombie gargles | Breviceps | https://freesound.org/people/Breviceps/sounds/445983/ |
| `wolf/` attack_1, attack_2, death_2, idle_4 | Whining Dog | Breviceps | https://freesound.org/people/Breviceps/sounds/462660/ |
| `toad/` hurt_1, hurt_2, hurt_3, hurt_4, hurt_5 | Common toad (Bufo bufo) | Breviceps | https://freesound.org/people/Breviceps/sounds/462863/ |
| `bear/` alert_3, hurt_2 | Bear Angry Growl | celldroid | https://freesound.org/people/celldroid/sounds/763026/ |
| `bat/` idle_5, idle_6, idle_7 | Bat chirp (close-up) | coelhoigor | https://freesound.org/people/coelhoigor/sounds/455593/ |
| `horse/` alert_1, idle_4, idle_5 | G38-16-Four Horse Snorts.wav | craigsmith | https://freesound.org/people/craigsmith/sounds/437111/ |
| `bat/` idle_1, idle_2, idle_3, idle_4 | G12-02-Bats Chirping.wav | craigsmith | https://freesound.org/people/craigsmith/sounds/437934/ |
| `croc/` alert_1, alert_2, attack_1, attack_2, call_1, hurt_1 | S27-21 Alligator hiss twice.wav | craigsmith | https://freesound.org/people/craigsmith/sounds/675513/ |
| `rabbit/` graze_1, graze_2, graze_3, graze_4 | A rabbit is eating a cucumber | davi-sh | https://freesound.org/people/davi-sh/sounds/482732/ |
| `duck/` alert_1, alert_2, hurt_2, idle_3, idle_4, idle_5 | Duck quacking.mp3 | DigPro120 | https://freesound.org/people/DigPro120/sounds/558858/ |
| `grazer_large/` graze_1, graze_2, graze_3, rest_1, rest_2 | Cow Breathing and Chewing | elricadavis | https://freesound.org/people/elricadavis/sounds/764587/ |
| `cattle/` call_1, death_1 | Cow mooing in south of France (Limousin) | felix.blume | https://freesound.org/people/felix.blume/sounds/163727/ |
| `horse/` call_1, death_1 | Horse neigh | felix.blume | https://freesound.org/people/felix.blume/sounds/385947/ |
| `deer/` alert_1, alert_2, alert_3 | Deer_Bark_5_s | ferventtorpor | https://freesound.org/people/ferventtorpor/sounds/696776/ |
| `hedgehog/` idle_1, idle_2, idle_3, idle_5 | Hedgehog smell and run.mp3 | ffdown | https://freesound.org/people/ffdown/sounds/570301/ |
| `hedgehog/` alert_1, alert_2, alert_3, alert_4, alert_5 | Angry hedgehog sniffing 1 | fthgurdy | https://freesound.org/people/fthgurdy/sounds/528183/ |
| `deer/` call_1, call_2, call_3, ready_4 | Bellowing deer - Animal - Nature - Hirsch - Röhren - Tiere - Wald | IchBinChrist | https://freesound.org/people/IchBinChrist/sounds/407631/ |
| `croc/` idle_1, idle_2, idle_3 | Tiny Croc Chirp | iwanPlays | https://freesound.org/people/iwanPlays/sounds/511430/ |
| `fowl/` ready_2 | Chicken - Buck 2 - 96kHz.wav | JarredGibb | https://freesound.org/people/JarredGibb/sounds/233097/ |
| `pig/` graze_1, graze_2, graze_3, graze_4, graze_5, graze_6 | Pig - Breathing and chewing 1 - 96kHz.wav | JarredGibb | https://freesound.org/people/JarredGibb/sounds/233111/ |
| `pig/` alert_4 | Pig - Multiple Snorts 2 (2 pigs) - 96kHz.wav | JarredGibb | https://freesound.org/people/JarredGibb/sounds/233183/ |
| `pig/` rest_2, rest_3, rest_4 | Pig - Multiple Breaths 1 - 96kHz.wav | JarredGibb | https://freesound.org/people/JarredGibb/sounds/233186/ |
| `pig/` rest_1 | Pig - Moan 1 - 96kHz.wav | JarredGibb | https://freesound.org/people/JarredGibb/sounds/233187/ |
| `pig/` alert_3, attack_1 | Angry Pig Oinking | Jofae | https://freesound.org/people/Jofae/sounds/352698/ |
| `rabbit/` alert_1, alert_2 | Rabbit Thump on Soil | kessir | https://freesound.org/people/kessir/sounds/386007/ |
| `goat/` call_1, call_2, death_1, hurt_2 | Single Goat Bleating 2x | Kinoton | https://freesound.org/people/Kinoton/sounds/581240/ |
| `cat/` attack_3, call_1, call_2, death_1, hurt_1, ready_1 | Angry Cat | Kinoton | https://freesound.org/people/Kinoton/sounds/656619/ |
| `wolf/` hurt_1, hurt_2 | bark yelp dog small int.flac | kyles | https://freesound.org/people/kyles/sounds/452180/ |
| `deer/` ready_3 | Deer rut - Brame Cerf 02.wav | L.Finck | https://freesound.org/people/L.Finck/sounds/653533/ |
| `rabbit/` idle_1 | bunny sneeze | lucyve | https://freesound.org/people/lucyve/sounds/205576/ |
| `horse/` attack_2, call_2, call_3, death_2, hurt_1, ready_2 | Horse_neighing.wav | Lydmakeren | https://freesound.org/people/Lydmakeren/sounds/510903/ |
| `deer/` death_1, hurt_1, hurt_2 | baby deer4.wav | motchka | https://freesound.org/people/motchka/sounds/369795/ |
| `pig/` death_1, death_2, hurt_1, hurt_2 | Pig in slop squealing | mrmunk | https://freesound.org/people/mrmunk/sounds/344972/ |
| `deer/` idle_1, idle_2, idle_3, idle_4, idle_5 | Deer Meewing 01.wav | msantoro11 | https://freesound.org/people/msantoro11/sounds/351113/ |
| `wolf/` alert_1, alert_2, alert_3, attack_3 | dog_growling_mono_4824.wav | Mystikuum | https://freesound.org/people/Mystikuum/sounds/401820/ |
| `moth/` idle_1, idle_2, idle_3, idle_4 | Flying moth 1.wav | nahmandub | https://freesound.org/people/nahmandub/sounds/131339/ |
| `wolf/` rest_1, rest_2, rest_3 | dog snoring | nielstii | https://freesound.org/people/nielstii/sounds/346319/ |
| `fox/` death_1, hurt_1, ready_1, ready_2, ready_3, ready_4 | Fox scream in the forest | nielstii | https://freesound.org/people/nielstii/sounds/554308/ |
| `horse/` alert_2, idle_3 | Horse(snort)_3.wav | o_ciz | https://freesound.org/people/o_ciz/sounds/475483/ |
| `wolf/` call_1 | wolfs.wav | ondrosik | https://freesound.org/people/ondrosik/sounds/143568/ |
| `zombie/` alert_1, attack_2 | Zombie Groan 0 | OwNathan | https://freesound.org/people/OwNathan/sounds/754438/ |
| `zombie/` alert_2, hurt_1 | Zombie Groan 3 | OwNathan | https://freesound.org/people/OwNathan/sounds/754441/ |
| `wolf/` call_2, idle_3 | Dog Long Greeting Yelp | qubodup | https://freesound.org/people/qubodup/sounds/827539/ |
| `wolf/` hurt_3 | Dog Growling and Running.wav | ross_sinc | https://freesound.org/people/ross_sinc/sounds/444789/ |
| `sheep/` alert_2 | Ewe Shetland Sheep Baa | satoristudios3 | https://freesound.org/people/satoristudios3/sounds/692900/ |
| `fox/` alert_4 | fox_barks_cut.wav | Setzilla | https://freesound.org/people/Setzilla/sounds/173188/ |
| `fox/` alert_1, alert_2, alert_3 | foxBark2.wav | Setzilla | https://freesound.org/people/Setzilla/sounds/173208/ |
| `frog/` idle_1, idle_2, idle_3, idle_4, idle_5, idle_6, idle_7 | Frog Croaking (UK Common Frog) | shaunhillyard | https://freesound.org/people/shaunhillyard/sounds/532235/ |
| `reindeer/` idle_6, idle_7 | Reindeer.mp3 | Stillerzzy | https://freesound.org/people/Stillerzzy/sounds/676278/ |
| `crab/` step_6, step_7, step_8 | crab walking | stuniverso | https://freesound.org/people/stuniverso/sounds/761559/ |
| `badger/` graze_1, graze_2, graze_3, graze_4, graze_5, graze_6; `tortoise/` graze_1, graze_2 | badger eating peanuts | TEDAgame | https://freesound.org/people/TEDAgame/sounds/527390/ |
| `reindeer/` idle_1, idle_2, idle_3, idle_4, idle_5, ready_1, ready_2 | Reindeer Sound Mating Male Park Japan | thabigm | https://freesound.org/people/thabigm/sounds/758377/ |
| `fowl/` hurt_1 | Fowl - Chickens, Rooster and Hen Clucking | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/735767/ |
| `frog/` call_1 | Frogs - Cope's Gray Tree Frog, Single Croak, Crickets in Background | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/744309/ |
| `raptor/` alert_1, alert_2, alert_3, hurt_1, idle_1, idle_2, idle_3, idle_4 | Birds of Prey - Bald Eagle Chirping, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/751269/ |
| `squirrel/` alert_1, alert_2, alert_3, alert_4 | Rodents - Eastern Gray Squirrel, Bark and Chatter, Slightly Reverberant, B/G Insects, Distant | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/753942/ |
| `bat/` alert_1 | Bats - Egyptian Fruit Bats | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/754020/ |
| `cat/` idle_3 | House Cats - Calico Queen Cat, Soft Meow and Purr | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/755363/ |
| `insect/` alert_4 | Insects - Madagascar Hissing Cockroach, Short Hiss | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/758900/ |
| `cavy/` idle_4, idle_5, idle_6, idle_7 | Rodents - American Guinea Pig, Rumble and Sniff, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/759812/ |
| `cattle/` alert_2, call_3, ready_1 | Bovines - Cattle; Bull Bellowing | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/768389/ |
| `badger/` idle_1, idle_2 | Small Mammals - Kusimanse Mongoose; Two Chirps | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/777591/ |
| `goat/` idle_3 | Goats - Goat Bleat; Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/777755/ |
| `cattle/` hurt_1, idle_3 | Bovines - Cattle; Cow Mooing | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/777756/ |
| `horse/` ready_1 | Horses - Quarter Horse; Soft Neigh, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/777763/ |
| `pig/` call_1 | Swine - Pig; Various Pig Grunts, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/778119/ |
| `badger/` alert_1, alert_2, alert_3, alert_4, attack_1, attack_2, attack_3, hurt_1, hurt_2 | Small Mammals - Kusimanse Mongoose; Two Mongooses Snarling, Budgies in Background | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/784607/ |
| `cattle/` hurt_2, idle_2 | Bovines - Cattle; Cow Mooing, Take 2 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/787562/ |
| `duck/` call_1, hurt_1, idle_1, idle_2 | Waterfowl - Mallard Drake Quack, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/792532/ |
| `mouse/` idle_5, idle_6, idle_7 | Rodents - Mouse; House Mouse, Chatter, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/796878/ |
| `sheep/` call_1, death_1 | Sheep - Bleat; Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/803460/ |
| `cat/` rest_1, rest_2, rest_3 | House Cats - Tom Cat, Purr | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/807969/ |
| `insect/` alert_1, alert_2, alert_3, attack_2, hurt_1 | Insects - Madagascar Hissing Cockroach, Several Hisses | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/811205/ |
| `pig/` idle_1, idle_10, idle_2, idle_3, idle_4, idle_5, idle_6, idle_7, idle_8, idle_9 | Swine - Pig; Various Pig Grunts, Close Perspective, Take 2 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/811457/ |
| `cavy/` hurt_1, hurt_2; `rabbit/` death_1, hurt_1, hurt_2, hurt_3 | Rodents - American Guinea Pig, Squealing, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/815837/ |
| `heron/` idle_1 | Water Birds - Anhinga; Croak and Flapping Wings | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/815872/ |
| `cat/` idle_1, idle_2 | House Cats - White Tomcat; Two Meows | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/815874/ |
| `goat/` call_3 | Goats - Billy Goat Bleat | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/825399/ |
| `pig/` idle_11 | Swine - Pig; Grunt | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/825614/ |
| `raptor/` call_1, call_2, call_3, call_4 | Birds of Prey - Red-shouldered Hawk | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/826045/ |
| `cattle/` alert_1, ready_2 | Bovines - Cattle; Loud Bellow from Hereford Bull | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/827111/ |
| `pheasant/` alert_1, alert_2, alert_3, idle_1, idle_2, idle_3, idle_4, idle_5 | Fowl - Silver Pheasant; Chatter and Squeal, Close Perspective, some Walla in Background | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/828647/ |
| `quail/` call_5 | Fowl - Japanese Quail; Trill, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/829980/ |
| `horse/` rest_1, rest_2 | Mules - Mule Breaths, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/832102/ |
| `duck/` alert_3, call_2, call_3, idle_6 | Waterfowl - Ducks; Various Domestic Ducks Quacking, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/832103/ |
| `horse/` ready_3 | Horses - Mini Horse or Pony, Short Neigh, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/839525/ |
| `zombie/` idle_1, idle_2, idle_3 | Swine - Pig; Almost Dinosaur-like Moans and some Grunts, Sheep in Background | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/839526/ |
| `fowl/` call_2 | Fowl - Chicken, Rooster Crow | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/839538/ |
| `pig/` call_2 | Swine - Warthog, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/839828/ |
| `cavy/` rest_1, rest_2, rest_3, rest_4 | Rodents - Guinea Pig, Coronet, Bubble, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/840081/ |
| `sheep/` hurt_1, idle_2 | Sheep - Bleat; Medium Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/840891/ |
| `fowl/` call_1 | Fowl - Chicken, Rooster Crow, Take 2 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842306/ |
| `goat/` hurt_1, idle_2 | Goats - Goat Bleat; Close Perspective, Take 2 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842307/ |
| `goat/` idle_1 | Goats - Goat Bleat; Close Perspective, Take 3 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842308/ |
| `quail/` call_3, call_4, hurt_1, idle_2, idle_3, idle_4 | Fowl - Japanese Quail; Three Trills, Various Perspectives | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842309/ |
| `quail/` call_2, idle_1 | Fowl - Japanese Quail; Trill | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842310/ |
| `quail/` call_1 | Fowl - Japanese Quail; Trill, Take 2 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842311/ |
| `pig/` alert_1, alert_2, attack_2 | Swine - Pig; Dinosaur-like Grunt | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/842313/ |
| `zombie/` death_1, idle_4 | Ratites - Cassowary, Groan | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/843486/ |
| `cat/` alert_4 | Wild Cats - Siberian Lynx, Huff | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/844316/ |
| `bison/` idle_4 | Bovines - Water Buffalo | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/844327/ |
| `sheep/` hurt_2, idle_1 | Sheep - Bleat; Medium Perspective, Take 2 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/844560/ |
| `fowl/` alert_1, alert_2, alert_3, alert_4, death_1, hurt_2 | Fowl - Chickens; Frantic Clucking | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/844569/ |
| `goat/` ready_1 | Goats - Billy in Rut | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/846010/ |
| `fowl/` call_4 | Fowl - Gray Junglefowl | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/846537/ |
| `sheep/` ready_2 | Sheep - Several Sheep Bleating | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/847403/ |
| `cattle/` idle_4 | Bovines - Cattle; Cow Mooing, Take 3 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/847404/ |
| `pheasant/` call_1 | Fowl - Common Pheasant, Crow | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/849184/ |
| `pheasant/` call_2, hurt_1 | Fowl - Golden Pheasant | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/849580/ |
| `tortoise/` ready_1 | Reptiles - Sulcata Tortoise; Breeding Croak from Male | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/850006/ |
| `fowl/` call_3, ready_1 | Fowl - Ceylon Junglefowl | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/850007/ |
| `squirrel/` idle_1, idle_2, idle_3, idle_4, idle_5, idle_6 | Rodents - Eastern Gray Squirrel; Chatter, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/852386/ |
| `cattle/` call_2, death_2, idle_1 | Bovines - Cattle; Cow Mooing, Take 4 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/856047/ |
| `horse/` call_4, hurt_2 | Horses - Palomino, Neigh | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/856359/ |
| `horse/` idle_2, rest_3 | Horses - Nicker, Single | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/861233/ |
| `horse/` idle_1 | Horses - Soft Nicker | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/861234/ |
| `goat/` ready_2 | Goats - Billy in Rut, Take 3 | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/861243/ |
| `goat/` attack_1 | Goats - Two Billies Sparring; Headbutt, Horns Clanking | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/866683/ |
| `frog/` call_2 | Frogs - Cope's Gray Tree Frog, Single | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/866772/ |
| `bison/` alert_1, idle_1, idle_2, idle_3 | Bovines - American Bison; Nasal Huffs, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/867549/ |
| `insect/` attack_1 | Rodents - African Crested Porcupine; Rattling Quills, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/867551/ |
| `cat/` alert_1 | Wild Cats - Serval, Hiss, some Room Tone, Close Perspective | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/867552/ |
| `toad/` call_1 | Frogs - Eastern Narrowmouth Toads; Several Calling in Puddle | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/868037/ |
| `horse/` attack_1, call_5, hurt_3 | Horses - High Neigh | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/868300/ |
| `horse/` alert_3, idle_6 | Horses - Snort; Distant | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/868302/ |
| `fowl/` idle_1, idle_10, idle_2, idle_3, idle_4, idle_5, idle_6, idle_7, idle_8, idle_9 | Fowl - Chickens; Cornish Hens Clucking | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/870780/ |
| `tortoise/` ready_2 | Reptiles - Sulcata Tortoise; Breeding Honk from Male | TheKingOfGeeks360 | https://freesound.org/people/TheKingOfGeeks360/sounds/871251/ |
| `slime/` death_1, hurt_2, hurt_3 | squelching.mp3 | tiddles451 | https://freesound.org/people/tiddles451/sounds/547446/ |
| `wings/` step_1, step_2, step_3 | Light Wing Flap | TurboFool | https://freesound.org/people/TurboFool/sounds/561009/ |
| `crab/` step_1, step_2, step_3, step_4, step_5 | Crab - Legs | Vrymaa | https://freesound.org/people/Vrymaa/sounds/770031/ |
| `cat/` alert_3, attack_1, attack_2, hurt_2 | Cat Growl into Hiss.aif | Wrenasmir | https://freesound.org/people/Wrenasmir/sounds/455495/ |
| `cat/` alert_2 | catHisses1.wav | Zabuhailo | https://freesound.org/people/Zabuhailo/sounds/146963/ |
| `sheep/` alert_1, call_2, call_3, call_4, death_2, hurt_3, idle_3, idle_4, idle_5, ready_1 | Sheep bleating | zachrau | https://freesound.org/people/zachrau/sounds/362283/ |
| `wings/` step_4, step_5, step_6 | short pigeon wing flap | zouzmusic | https://freesound.org/people/zouzmusic/sounds/414671/ |

The remaining 70 clips are synthesized (no recording): snail slime, moth wings, lizard
and tortoise hisses, crab and insect clicks, ember crackles, mouse, squirrel, hedgehog and
bat squeaks, and the wisps' chimes and whispers.

## Kenney UI Audio (interface sounds)

The interface's Micro switch sounds (the default click for buttons and sound for items) are
two recordings from Kenney's UI Audio pack, by Kenney Vleugels (https://kenney.nl/assets/ui-audio),
dedicated to the public domain under Creative Commons CC0 1.0 Universal
(https://creativecommons.org/publicdomain/zero/1.0/), which requires no notice; we credit
Kenney anyway. Licence checked in the pack's License.txt on 5 October 2026. Unchanged, renamed.

| Our files | Kenney's file |
| --- | --- |
| `assets/ui/sounds/micro_switch_click.ogg` | `switch13.ogg` |
| `assets/ui/sounds/micro_switch_item.ogg` | `switch14.ogg` |

## FluidR3 GM sound font (the quest and level fanfares, the home and settlement motifs)

The quest-finished, level-up, tenth-level and capstone fanfares (`assets/content/base/sounds/quest_done_1.ogg`,
`level_up_1.ogg`, `level_milestone_1.ogg`, `capstone_done_1.ogg`) are our own tunes, written as notes in
`tools/generate_jingles.py` and played offline by FluidSynth from the FluidR3 General MIDI
sound font, Copyright (c) 2000-2002, 2008 Frank Wen and (c) 2008 Toby Smithe, released under
the MIT licence (the font's README and COPYING; checked in the Ubuntu fluid-soundfont-gm
package on 14 October 2026). The font itself is not shipped. The home motif
(`assets/music/home/hearth_welcome.ogg`) is our own lullaby, written in
`tools/generate_home_motif.py` and played the same way, as is the settlement motif
(`assets/music/settlement/market_day.ogg`), our own tune in `tools/generate_settlement_motif.py`,
which records the font that played it (its name and SHA-256) in the clip's comment tag.

> Permission is hereby granted, free of charge, to any person obtaining a copy of this
> software and associated documentation files (the "Software"), to deal in the Software
> without restriction, including without limitation the rights to use, copy, modify, merge,
> publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
> to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
> INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
> PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE
> FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
> OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
> DEALINGS IN THE SOFTWARE.

## Fusion Pixel Font (Japanese text)

- Source: https://github.com/TakWolf/fusion-pixel-font (release 2026.09.25, 12 px monospaced, `ja` variant)
- Author: TakWolf, built from Ark Pixel Font (TakWolf), Galmuri (Lee Minseo) and Cubic 11
  (itself built on JF Dot M+H 12, M+ FONTS PROJECT, and the M+ bitmap fonts, COZ)
- Licence: SIL Open Font License 1.1; Galmuri OFL 1.1; Cubic 11 OFL 1.1 with the M+ fonts'
  licence (free use, copying and distribution, with or without changes) for the glyphs it
  takes from them. Licence checked in the release's
  `OFL.txt` and `LICENSES/` on 5 October 2026.
- What we use: the font file, unmodified, for every kana and kanji the interface writes. The
  game reads its glyphs at startup and merges them under the chosen interface font, its
  pixels drawn at three quarters of ours (`voxmar_texgen::font::import`); the file itself
  ships as released.
- Where: `assets/ui/fonts/japanese/fusion-pixel-12px-monospaced-ja.ttf`, with the font's
  `OFL.txt` and its sources' licences in `assets/ui/fonts/japanese/LICENSES/` beside it,
  listed in `assets/ui/fonts/fallback.ron`.

The full licence text is in `assets/ui/fonts/japanese/LICENSES/fusion-pixel/OFL.txt`. Its notice:

```
Copyright (c) 2022, TakWolf (https://takwolf.com).

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
https://openfontlicense.org
```

## BIZ UDGothic (Japanese text)

- Source: https://github.com/googlefonts/morisawa-biz-ud-gothic (the Regular weight as
  published in Google Fonts, `ofl/bizudgothic/BIZUDGothic-Regular.ttf`)
- Author: Morisawa Inc., The BIZ UDGothic Project Authors
- Licence: SIL Open Font License 1.1 (checked in the font's `OFL.txt` on 6 October 2026)
- What we use: the font file, unmodified, for any kana or kanji Fusion Pixel Font lacks.
  Text falls back to it for those scripts at the text's own size (`crates/client/src/lang.rs`).
- Where: `assets/ui/fonts/japanese/BIZUDGothic-Regular.ttf`, with its `OFL.txt` beside it,
  listed in `assets/ui/fonts/fallback.ron`.

The full licence text is in `assets/ui/fonts/japanese/OFL.txt`. Its notice:

```
Copyright 2022 The BIZ UDGothic Project Authors (https://github.com/googlefonts/morisawa-biz-ud-mincho)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
https://openfontlicense.org
```
