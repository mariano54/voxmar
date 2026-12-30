"""The capybara: a barrel on short legs with a square, serene face."""

import numpy as np

from family import hoofed
from family.hide import Ground
from kit.actions import Carriage, pose
from kit.model import Model
from kit.skin import Skin, clumps, ragged, steps

COAT, PALE, DARK, SNOUT, NOSE, MOUTH, BLACK, GLINT, TOE = range(9)
PALETTE = [
    {"name": "coat", "of": 0},
    {"name": "pale", "of": 1},
    {"name": "dark", "of": 2},
    {"name": "snout", "of": 0, "tint": [0.72, 0.66, 0.64], "plain": 0.7},
    {"name": "nose", "rgb": [50, 38, 38]},
    {"name": "mouth", "rgb": [150, 80, 80]},
    {"name": "black", "rgb": [28, 18, 18]},
    {"name": "glint", "rgb": [255, 250, 236]},
    {"name": "toe", "rgb": [74, 58, 50]},
]
COLOURS = [[156, 110, 70], [180, 138, 96], [74, 54, 42]]

BUILD = hoofed.Build(
    pelvis=(0.38, 0.24), chest=(0.37, -0.16), neck=[(0.42, -0.27)], head=(0.475, -0.33),
    fore=[(0.32, -0.20), (0.205, -0.145), (0.115, -0.165), (0.035, -0.175), (0.012, -0.225)],
    hind=[(0.34, 0.235), (0.22, 0.165), (0.13, 0.275), (0.035, 0.235), (0.012, 0.185)], x=0.125, scapula=(0.48, -0.16),
    trunk=[
        (0.36, 0.46, 0.30, 0.06), (0.32, 0.525, 0.235, 0.15, dict(tuck=0.86)), (0.20, 0.565, 0.18, 0.205, dict(tuck=0.90)), (0.04, 0.565, 0.155, 0.22, dict(tuck=0.92)),
        (-0.10, 0.555, 0.165, 0.21, dict(tuck=0.90)), (-0.22, 0.555, 0.215, 0.18, dict(tuck=0.86)), (-0.30, 0.55, 0.30, 0.13, dict(tuck=0.86)),
    ],
    throat=[(0.4, 0.16, 0.14, 0.16), (1.0, 0.15, 0.13, 0.145), (1.8, 0.125, 0.115, 0.125)],
    skull=[
        (0.06, 0.09, -0.10, 0.10), (0.01, 0.112, -0.115, 0.122, dict(up=0.68, low=0.36)), (-0.09, 0.100, -0.115, 0.120, dict(flat=0.66, up=0.72, low=0.34, tuck=0.92)),
        (-0.17, 0.076, -0.108, 0.104, dict(flat=0.7, up=0.74, low=0.30, tuck=0.96)), (-0.25, 0.052, -0.100, 0.094, dict(flat=0.72, base=0.85, up=0.74, low=0.25, tuck=1.0)), (-0.305, 0.034, -0.090, 0.082, dict(flat=0.76, base=0.85, up=0.74, low=0.25, tuck=1.0)),
    ],
    jaw=[(-0.03, -0.095, -0.150, 0.085, dict(flat=0.9, base=0.6)), (-0.15, -0.092, -0.142, 0.074, dict(flat=0.9, base=0.6)), (-0.275, -0.088, -0.125, 0.060, dict(flat=0.9, base=0.6))],
    jaw_at=(-0.07, -0.05), nose=[(-0.296, 0.040, -0.020, 0.062, dict(flat=0.8, base=0.7)), (-0.318, 0.030, -0.018, 0.054, dict(flat=0.8, base=0.7))],
    eye=((0.120, 0.040, -0.09), (0.104, 0.028, -0.17), (0.1104, -0.042, -0.09), (0.0998, -0.053, -0.17)), eye_at=((0.05, -0.28), (0.82, -0.22), (0.82, 0.50), (0.05, 0.46)), eye_size=(2, 2),
    ear=((0.085, 0.092, 0.025), (0.040, 0.060, 0.02), 0.030, 0.026), tail=[(0.42, 0.35)], tail_wide=[],
    fore_limb=[(0.12, 0.05, 0.09, 0.08), (0.75, 0.074, 0.105, 0.105), (1.4, 0.060, 0.070, 0.076), (2.0, 0.044, 0.046, 0.050), (3.0, 0.040, 0.040, 0.042), (3.9, 0.040, 0.038, 0.042)],
    hind_limb=[(0.0, 0.055, 0.105, 0.10), (0.45, 0.084, 0.125, 0.125), (0.95, 0.066, 0.075, 0.095), (1.5, 0.047, 0.047, 0.056), (2.0, 0.042, 0.042, 0.050), (2.9, 0.040, 0.038, 0.042)],
    hoof=0.056, hoof_high=0.048, cleft=True, lids=0.17,
)


def paint(skin, rig):
    g = Ground(skin, rig)
    edge = ragged(g.p, 2, 1, 1.6) + clumps(g.p, 7, 3) * 0.04
    body = g.is_("trunk", "neck")
    g.put(body & (g.y < 0.27 + edge), PALE)
    g.put(g.legs & (g.y < 0.15 + ragged(g.p, 0, 6, 1.0)), DARK)
    g.put(g.hooves, TOE)
    skull = g.is_("head")
    g.put(skull & (g.hz < -0.18 + ragged(g.p, 1, 5, 1.0)), SNOUT)
    g.put(g.is_("jaw"), np.where(g.hz < -0.17, SNOUT, PALE))
    g.put(skull & (np.abs(g.n[:, 0]) > 0.4) & (np.abs(g.hy - 0.012) < 0.05) & (g.hz < -0.06) & (g.hz > -0.18), PALE)
    g.put(g.is_("nose"), NOSE)
    g.put((g.is_("jaw") & (g.n[:, 1] > 0.6) & (g.hz < -0.12)) | (skull & (g.n[:, 1] < -0.6) & (g.hz < -0.16) & (g.hx < 0.055)), MOUTH)
    g.put(g.ears | g.in_ears, DARK)
    shade = steps(g.shade(strength=0.12, length=4.0, keep=0.30, patches=0.06, belly=0.25, size=7, flows={"trunk": (0, -0.5, 0.86)}))
    shade = np.where(g.is_("nose"), np.where(g.n[:, 1] > 0.5, 1.6, 1.0), shade)
    shade = np.where(g.slot == MOUTH, 0.75, shade)
    skin.paint(g.slot, shade)
    legend = {"k": (BLACK, 1.0), "b": (BLACK, 2.4), "g": (GLINT, 1.0), "c": (COAT, 0.9), "d": (COAT, 0.5)}
    skin.paint_decal("eye_r", ["kg", "bk"], legend)
    skin.paint_decal("eye_l", ["gk", "kb"], legend)
    for lid in ("lid_l", "lid_r"):
        skin.paint_decal(lid, ["cc", "dd"], legend)


def make():
    rig = hoofed.skeleton(BUILD)
    mesh = hoofed.body(rig, BUILD)
    skin = Skin(mesh, bias={"*": (1.15, 1.0, 1.0)})
    paint(skin, rig)
    c = Carriage(
        neck=-4, head=-8, k=0.52, weight=1.8, lying=0.26, middle=0.58, turns=0.7, tears=0.5, chews=0.6, ears=1.0,
        feet={"fl.z": -0.03, "fr.z": 0.03, "hl.z": 0.05, "hr.z": -0.03},
        graze=pose(neck__pitch=-46, head__pitch=-46, chest__pitch=-10, y=-0.05, ears=8, fl__z=-0.10, fr__z=0.04),
        listens=pose(neck__pitch=12, head__pitch=2, chest__pitch=3, y=0.01, ears=-16),
        lies=hoofed.lying(0.30, neck=-4, head=-4, turned=6),
    )
    clips = hoofed.clips(c, walk=dict(stride=0.94, seconds=0.60, nod=2.6), trot=dict(stride=1.45, seconds=0.38, duty=0.42, spring=0.020), gallop=dict(stride=3.0, seconds=0.35, duty=0.21, neck=-10, rock=1.0, spine=0.9, spring=1.4), more=[])
    return Model("capybara", rig, mesh, skin, PALETTE, COLOURS, clips)
