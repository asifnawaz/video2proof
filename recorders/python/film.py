"""Film writer for Python. No dependencies (standard library only).

Builds a film in memory, refuses numbers the reader would refuse, and writes JSON Lines.
See docs/FORMAT.md. Matrices are column-major (glTF, three.js): use mat4_from_rows for numpy and Blender matrices.
"""
import json
import math

NAME = "video2proof"  # the program that reads the films
IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
_DEFINITIONS = ("mesh", "material", "node", "rig", "ground")


def mat4_from_rows(rows):
    """[[a,b,c,d], ...] (numpy, mathutils.Matrix) to the flat column-major list of 16 numbers a film uses."""
    return [float(rows[r][c]) for c in range(4) for r in range(4)]


def frame_count(fps, duration):
    """Number of samples of a film with sampling "frames"."""
    return math.ceil(duration * fps - 1e-9)


def _round(x):
    if isinstance(x, bool) or x is None or isinstance(x, str):
        return x
    if isinstance(x, (int, float)):
        if not math.isfinite(x):
            raise ValueError("film: a number is not finite (%r)" % (x,))
        r = round(float(x), 6)
        r = 0.0 if r == 0 else r
        return int(r) if r == int(r) and abs(r) < 1e15 else r
    if isinstance(x, (list, tuple)):
        return [_round(v) for v in x]
    if isinstance(x, dict):
        # times keep nine digits: they must stay within a hundredth of a frame of k / fps over a long film
        return {k: (round(float(v), 9) + 0.0 if k == "t" and isinstance(v, (int, float)) and not isinstance(v, bool) else _round(v)) for k, v in x.items() if v is not None}
    # numpy scalars and arrays, mathutils vectors
    if hasattr(x, "tolist"):
        return _round(x.tolist())
    try:
        return [_round(v) for v in x]
    except TypeError:
        return _round(float(x))


class Film:
    def __init__(self, size, fps, duration, sampling="frames", **header):
        if not (fps > 0 and duration > 0 and len(size) == 2):
            raise ValueError("film: the header needs size [w, h], fps above 0 and duration above 0")
        self.header = {"type": "header", "format": 1, "size": list(size), "fps": fps, "duration": duration, "sampling": sampling}
        self.header.update(header)
        self.defs, self.intents, self.heard, self.samples, self.cuts = [], [], [], [], []

    def define(self, kind, **line):
        """kind is mesh, material, node, rig or ground; line holds its fields (see FORMAT.md)."""
        if kind not in _DEFINITIONS:
            raise ValueError("film: define takes %s, not %r" % (", ".join(_DEFINITIONS), kind))
        self.defs.append(dict(type=kind, **line))
        return self

    def intent(self, **line):
        self.intents.append(dict(type="intent", **line))
        return self

    def sound(self, **line):
        """What was measured in the sound (FORMAT.md, section 9). A video file brings it by itself."""
        self.heard = [dict(type="sound", **line)]
        return self

    def cut(self, t):
        self.cuts.append(t)
        return self

    def sample(self, t, **state):
        self.samples.append(dict(type="sample", t=t, **state))
        return self

    def lines(self):
        h = dict(self.header)
        if self.cuts:
            h["cuts"] = sorted(list(h.get("cuts", [])) + self.cuts)
        return [h] + self.defs + self.intents + self.heard + self.samples + [{"type": "end", "samples": len(self.samples)}]

    def to_jsonl(self):
        return "".join(json.dumps(_round(l), separators=(",", ":")) + "\n" for l in self.lines())

    def save(self, path):
        with open(path, "w", encoding="utf-8") as f:
            f.write(self.to_jsonl())
        return path
