from kit.anim import Clip


def clips():
    return [Clip("idle", 1.0, True, [(0.0, {"al.pitch": 0})])]
