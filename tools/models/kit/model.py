"""What a species' script returns: its skeleton, mesh, painted skin, palette and clips."""

from dataclasses import dataclass, field


@dataclass
class Model:
    name: str
    rig: object
    mesh: object
    skin: object
    # Slots in order: {"name", "of": n} is the body's colour n (creatures.ron), "tint" it
    # multiplied, "plain" how much of the tint a plain coat keeps; {"name", "rgb"} a fixed
    # colour.
    palette: list
    # The colours of creatures.ron the default look is drawn in.
    colours: list
    clips: list
    meta: dict = field(default_factory=dict)

    def default_colours(self):
        out = []
        for p in self.palette:
            if "rgb" in p:
                out.append([c / 255 for c in p["rgb"]])
            else:
                base = [c / 255 for c in self.colours[p["of"]]]
                out.append([min(c * t, 1.0) for c, t in zip(base, p.get("tint", (1, 1, 1)))])
        return out
