#!/usr/bin/env python3
"""Has CLAP say blind what our finished clips are, to find the ones that miss.

    blind.py [WORD...]      for each kind of clip, where what it should be came among all kinds

A clip is scored against every kind's words at once. `1/40` is named first. It is a sieve, not
an ear (see audition.py): a low place says look again, not that it is wrong; a layered blow is
like several things.
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from audition import Ear  # noqa: E402
from dsp import RATE, load  # noqa: E402
from kit import CONTENT  # noqa: E402

B, C = "base/sounds/", "core/sounds/combat/"
KINDS = {
    "a footstep on stone": [B + "blocks/stone_step", B + "materials/brick_step"],
    "a footstep on a wooden floor": [B + "blocks/wood_step", B + "materials/timber_step"],
    "a footstep on dirt": [B + "blocks/soil_step"],
    "a footstep on grass": [B + "blocks/grass_step"],
    "a footstep on sand": [B + "blocks/sand_step"],
    "a footstep on gravel": [B + "blocks/gravel_step"],
    "a footstep in snow": [B + "blocks/snow_step"],
    "dry leaves rustling underfoot": [B + "blocks/leaves_step", B + "blocks/leaves_break"],
    "a wet squelch in mud": [B + "blocks/mud_step", B + "work/shape_clay"],
    "splashing water": [B + "blocks/water_step", B + "blocks/water_land", B + "swim"],
    "a pickaxe hitting rock": [B + "blocks/stone_hit"],
    "rocks breaking and falling": [B + "blocks/stone_break", B + "materials/cobble_break"],
    "an axe chopping wood": [B + "blocks/wood_hit"],
    "wood cracking and splintering": [B + "blocks/wood_break", B + "tool_break"],
    "a shovel digging earth": [B + "blocks/soil_hit", B + "blocks/gravel_hit", B + "blocks/sand_hit"],
    "glass breaking": [B + "blocks/glass_break"],
    "a sword whooshing through the air": [C + "swing_sword", C + "swing_axe", C + "swing_mace", C + "swing_dagger", C + "whiff"],
    "a punch, a heavy thud on a body": [C + "hit", C + "hit_crush", C + "hurt", C + "kill"],
    "a blade slicing flesh": [C + "hit_slash", C + "hit_stab"],
    "metal clanging, swords clashing": [C + "perfect", C + "counter"],
    "a sword drawn from its sheath": [B + "player/equip_sword", B + "player/equip_dagger"],
    "a bow string and an arrow": [C + "loose_bow", C + "draw_bow"],
    "a heartbeat": [B + "player/heartbeat"],
    "someone eating crunchy food": [B + "eat"],
    "someone drinking": [B + "drink"],
    "meat sizzling in a pan": [B + "cook"],
    "a wooden door opening or closing": [B + "door", B + "shut"],
    "coins clinking": [B + "quest_claim"],
    "a page of a book turned": [B + "page", B + "ui/tab"],
    "a bell or a singing bowl": [B + "pray", B + "ambience/bell"],
    "a hammer on an anvil": [B + "ambience/anvil", B + "work/ingot"],
    "a hand saw cutting wood": [B + "ambience/saw"],
    "wind": [B + "ambience/breeze", B + "ambience/gale", B + "ambience/gust"],
    "crickets at night": [B + "ambience/crickets", B + "ambience/cricket"],
    "ocean waves": [B + "ambience/surf"],
    "a fire crackling": [B + "ambience/fire", B + "ambience/blaze", B + "ambience/snap"],
    "rain": [B + "ambience/rain_thatch", B + "ambience/rain_stone", B + "ambience/rain_glass"],
    "a bird singing": [B + "ambience/warbler", B + "ambience/thrush", B + "ambience/whistler"],
    "an owl hooting": [B + "ambience/owl"],
    "a frog croaking": [B + "ambience/frog"],
    "a wolf growling or howling": [C + "tell_snarl", B + "ambience/wolves_far"],
    "bees buzzing": [B + "ambience/bees"],
    "people talking far away": [B + "ambience/murmur"],
}


def as_played(files):
    """Long clips each alone; short ones one after another, half a second apart, as they are
    heard (one footstep alone is a knock)."""
    takes = [load(f, length=8) for f in files]
    if min(len(t) for t in takes) > RATE:
        return takes
    out = np.zeros(int(RATE * 9))
    at = 0.1
    for take in takes * 3:
        start = int(at * RATE)
        if start + len(take) > len(out):
            break
        out[start : start + len(take)] += take
        at += max(0.5, len(take) / RATE + 0.15)
    return [out[: int(at * RATE)]]


def main():
    ear = Ear()
    words = ear.words([f"the sound of {kind}" for kind in KINDS])
    places = []
    for k, stems in enumerate(KINDS.values()):
        for stem in stems:
            if len(sys.argv) > 1 and not any(word in stem for word in sys.argv[1:]):
                continue
            files = sorted((CONTENT / stem).parent.glob(Path(stem).name + "_[0-9]*.*"))
            heard = np.mean([ear.sound(sound) for sound in as_played(files)], axis=0)
            order = np.argsort(-(words @ heard))
            place = int(np.nonzero(order == k)[0][0]) + 1
            places.append(place)
            print(f"{stem:<38} {place:2}/{len(KINDS)}  heard as: {', '.join(list(KINDS)[o] for o in order[:2])}")
    places = np.array(places)
    print(f"\nnamed first {np.mean(places == 1):.0%}, in the first three {np.mean(places <= 3):.0%}, in the first six {np.mean(places <= 6):.0%}, of {len(places)} (chance: 2%, 7%, 14%)")


if __name__ == "__main__":
    main()
