#!/usr/bin/env python3
"""Source of truth for Claudia's crab pixel art.

Style: the flat Claude mascot — a single-colour rectangle body, square black
eyes, square hand nubs and four thin legs, animated through bobbing, leaning,
leg stretch/squash and jumps rather than shading or detail.

Edit the parts / choreography below, then run:

    python3 tools/make_crab_sprites.py

It writes assets/crab/crab.json, the portable sprite sheet every frontend
loads (format documented in docs/protocol.md, validated by
crates/claudia-protocol/tests/assets.rs).
"""
import json
import os

W, H = 26, 28
# Parts are authored with the crab's body top at y=4 and the ground at y=19;
# everything is drawn 8px lower, leaving headroom for jumps and effects
# (effects can therefore be authored at negative y).
Y_OFF = 8
GROUND = 19

PALETTE = {
    "o": "#DD775B",  # crab
    "f": "#C96A50",  # hand in front of the body
    "k": "#1F1D1C",  # eyes, "!", outlines
    "W": "#FFFFFF",
    "z": "#8EA4C8",  # z's
    "c": "#8A8F98",  # rain cloud
    "d": "#6BBBE0",  # rain drop
    "r": "#E5484D",
    "b": "#4A90D9",
    "y": "#FFD166",
    "g": "#5BBE6A",
    "q": "#9B7BEA",
    "A": "#5F6672",  # laptop / dark metal
    "m": "#24272E",  # screen
    "G": "#6EE7A0",  # terminal text
    "a": "#A7AEB8",  # light metal
    "n": "#F5F1E8",  # paper
    "l": "#A39C90",  # paper lines
    "e": "#F2C14E",  # pencil
    "t": "#3A3A3A",  # graphite
    "x": "#F28B9A",  # eraser
}

PARTS = {}


def part(name, x, y, rows):
    widths = {len(r) for r in rows}
    assert len(widths) == 1, f"{name}: ragged rows {widths}"
    PARTS[name] = {"x": x, "y": y + Y_OFF, "rows": rows}


def pixels(name, points):
    """Part from a list of (x, y, colour) points."""
    xs = [p[0] for p in points]
    ys = [p[1] for p in points]
    x0, y0 = min(xs), min(ys)
    grid = [["."] * (max(xs) - x0 + 1) for _ in range(max(ys) - y0 + 1)]
    for px, py, c in points:
        grid[py - y0][px - x0] = c
    part(name, x0, y0, ["".join(r) for r in grid])


def two_eyes(name, eye_rows, ox=0, oy=0):
    """Place the same eye pattern at both eye positions (x 7 and 17, y 8)."""
    gap = 10 - len(eye_rows[0])
    part(name, 7 + ox, 8 + oy, [r + "." * gap + r for r in eye_rows])


# ─────────────────────────── crab ───────────────────────────
part("body", 3, 4, ["o" * 20] * 12)

LEG_X = [5, 9, 15, 19]
for n in range(1, 5):
    part(f"leg.{n}", 0, GROUND - n + 1, ["oo"] * n)  # standing on the ground
    part(f"legup.{n}", 0, 16, ["oo"] * n)             # hanging from the hip (lifted foot)

HAND = ["oo", "oo", "oo"]
part("hand.l.down", 1, 11, HAND)
part("hand.r.down", 23, 11, HAND)
part("hand.l.mid", 1, 6, HAND)
part("hand.r.mid", 23, 6, HAND)
part("hand.l.droop", 1, 13, HAND)
part("hand.r.droop", 23, 13, HAND)
part("hand.l.up", 1, 1, HAND + [".o", ".o"])
part("hand.r.up", 23, 1, HAND + ["o.", "o."])
part("hand.r.front", 19, 12, ["fff"] * 3)
part("hand.r.type", 23, 12, ["oo", "oo"])

two_eyes("eyes.open", ["kk", "kk"])
two_eyes("eyes.closed", ["kk"], oy=1)
two_eyes("eyes.up", ["kk", "kk"], ox=1, oy=-1)
two_eyes("eyes.happy", [".kk.", "k..k"], ox=-1)
two_eyes("eyes.x", ["k.k", ".k.", "k.k"], oy=-1)
two_eyes("eyes.down", ["kk", "kk"], oy=1)

# ─────────────────────────── effects ───────────────────────────
part("fx.bang", 12, -4, ["kk", "kk", "kk", "kk", "..", "kk"])
for n in (1, 2, 3):
    dots = "".join("k" if i in (1, 3, 5)[:n] else "W" for i in range(7))
    part(f"fx.dots.{n}", 15, -6, [
        ".kkkkkkkkk",
        ".kWWWWWWWk",
        ".k" + dots + "k",
        ".kWWWWWWWk",
        ".kkkkkkkkk",
        "k.........",
    ])
part("fx.z", 21, -1, ["zz", "zz"])
part("fx.cloud", 8, -5, ["..ccc.cc..", ".cccccccc.", "cccccccccc"])
part("fx.drop", 0, 0, ["d"])
# empty battery; .1 shows a last red sliver (it blinks)
part("fx.battery.0", 10, 1, ["aaaaaa.", "a....aa", "a....aa", "aaaaaa."])
part("fx.battery.1", 10, 1, ["aaaaaa.", "ar...aa", "ar...aa", "aaaaaa."])

CONFETTI = [
    [(2, -4, "r"), (8, -6, "b"), (17, -5, "y"), (22, -3, "g"), (12, -2, "q")],
    [(4, -2, "y"), (10, -5, "r"), (15, -3, "b"), (21, -6, "q"), (1, -6, "g")],
    [(3, -1, "b"), (11, -3, "g"), (19, -1, "r"), (24, -4, "y"), (7, -4, "q")],
]
for i, pts in enumerate(CONFETTI, start=1):
    pixels(f"fx.confetti.{i}", pts)

# ─────────────────────────── props (flat) ───────────────────────────
# Held props rest on the raised right hand (x 23–24, y 1–3).
for i, text in enumerate(["GmmG", "mGGm", "GGGm"], start=1):
    part(f"prop.laptop.{i}", 20, 13, ["AAAAAA", "A" + text + "A", "AmmmmA", "AAAAAA"])
part("prop.laptop.base", 19, 17, ["aaaaaaa"])
part("prop.pencil", 20, -3, ["...xx", "..ee.", ".ee..", "ee...", "t...."])
part("prop.page.1", 21, -3, ["nnnn", "nlln", "nnnn", "nlln", "nnnn"])
part("prop.page.2", 21, -3, ["nnnn", "nnnn", "nlln", "nnnn", "nlln"])
part("prop.magnifier", 20, -3, [".AAA.", "AnnnA", "AnnnA", ".AAA.", "....A"])
part("prop.globe.1", 20, -3, [".bbb.", "bggbb", "bgbbg", "bbbgb", ".bbb."])
part("prop.globe.2", 20, -3, [".bbb.", "bbggb", "gbbgb", "bgbbb", ".bbb."])
part("prop.gear.1", 20, -3, ["a.a.a", ".aaa.", "aaAaa", ".aaa.", "a.a.a"])
part("prop.gear.2", 20, -3, [".aaa.", "aaaaa", "aaAaa", "aaaaa", ".aaa."])
part("prop.clipboard", 21, -3, [".AA.", "nnnn", "nkln", "nnnn", "nkln"])
part("prop.clipboard.check", 21, -3, [".AA.", "nnnn", "ngln", "nnnn", "ngln"])
part("prop.puzzle", 20, -2, ["..q..", "qqqqq", "qqqq.", "qqqqq"])
part("prop.mini_crab.1", 20, -3, ["ooooo", "okoko", "ooooo", "o.o.o"])
part("prop.mini_crab.2", 20, -3, ["ooooo", "okoko", "ooooo", ".o.o."])

# ─────────────────────────── choreography ───────────────────────────


def L(name, dx=0, dy=0):
    return [name, dx, dy]


def crab(eyes="eyes.open", lh="down", rh="down", dx=0, dy=0, lift=0, legs=None, edx=0, edy=0,
         front=(), behind=()):
    """One composed frame.

    dy > 0 sinks the body onto the legs (legs shorten, feet stay planted);
    lift > 0 makes the whole crab airborne. `legs` overrides per-leg parts,
    e.g. ["leg.4", "legup.3", ...] for a walk step.
    """
    if legs is None:
        n = max(1, 4 - max(dy, 0)) if lift == 0 else 4
        legs = [f"leg.{n}"] * 4
    by = dy - lift
    out = list(behind)
    for name, lx in zip(legs, LEG_X):
        out.append(L(name, lx + dx, -lift))
    out.append(L("body", dx, by))
    if lh:
        out.append(L(f"hand.l.{lh}", dx, by))
    if rh:
        out.append(L(f"hand.r.{rh}", dx, by))
    out.append(L(eyes, dx + edx, by + edy))
    out += list(front)
    return out


def F(ms, layers):
    return {"ms": ms, "layers": layers}


ANIMS = {}


def anim(name, frames, loop=True):
    ANIMS[name] = {"loop": loop, "frames": frames}


# idle: a slow 1px bob, a blink, a glance each way
anim("idle", [
    F(700, crab()),
    F(700, crab(dy=1)),
    F(700, crab()),
    F(130, crab(eyes="eyes.closed")),
    F(570, crab(dy=1)),
    F(700, crab(edx=-1)),
    F(700, crab(edx=-1, dy=1)),
    F(700, crab(edx=1)),
    F(700, crab(dy=1)),
])


# sleeping: deliberately calm — a slow breath and one faint z
def sleepy(dy, z=None):
    return crab(eyes="eyes.closed", lh="droop", rh="droop", dy=dy, front=[L("fx.z", *z)] if z else [])


anim("sleeping", [
    F(800, sleepy(2, (0, 0))),
    F(800, sleepy(2, (0, -1))),
    F(800, sleepy(3, (1, -2))),
    F(800, sleepy(3)),
])


# thinking: hand at the chin, eyes up, dots fill in, one foot taps
def think(n, tap):
    legs = ["leg.4", "leg.4", "leg.4", "legup.3" if tap else "leg.4"]
    return crab(eyes="eyes.up", rh="front", legs=legs, front=[L(f"fx.dots.{n}")])


anim("thinking", [F(380, think(1 + (i % 3), i % 2 == 1)) for i in range(6)])

# compacting: squash down and pop back
anim("compacting", [
    F(220, crab(eyes="eyes.closed", dy=1)),
    F(220, crab(eyes="eyes.closed", dy=2, lh="droop", rh="droop")),
    F(220, crab(eyes="eyes.closed", dy=1)),
    F(260, crab()),
])


# needs input: crouch → jump on an arc → land → wave, "!" above the head
def alert(ms, **kw):
    lift, dy = kw.get("lift", 0), kw.get("dy", 0)
    return F(ms, crab(front=[L("fx.bang", 0, dy - lift)], **kw))


anim("needs_input", [
    alert(140, dy=1),
    alert(90, lift=2, lh="up", rh="up"),
    alert(170, lift=3, lh="up", rh="up"),
    alert(90, lift=2, lh="up", rh="up"),
    alert(100, dy=1, lh="up", rh="up"),
    alert(300, lh="up", rh="mid"),
    alert(300, lh="mid", rh="up"),
    alert(300, lh="up", rh="mid"),
    alert(120, eyes="eyes.closed", lh="mid", rh="up"),
    alert(300, lh="mid", rh="up"),
])
anim("surprise", [
    F(90, crab(eyes="eyes.closed")),
    F(150, crab(lift=3, lh="up", rh="up")),
    F(120, crab(dy=1)),
], loop=False)

# done: the celebration — hands up/down every 450ms, ^ ^ eyes, confetti
anim("done", [
    F(450, crab(eyes="eyes.happy", lh="up" if i % 2 == 0 else "down", rh="up" if i % 2 == 0 else "down",
                lift=1 if i % 2 == 0 else 0, behind=[L(f"fx.confetti.{i % 3 + 1}", 0, i % 2)]))
    for i in range(4)
])

# error: slumped under a little rain cloud — no yellow, no raised hands
DROP_X = [10, 13, 16]


def gloomy(i):
    shake = -1 if i == 0 else 1 if i == 1 else 0
    drops = [L("fx.drop", x, -1 + ((i + k * 2) % 4)) for k, x in enumerate(DROP_X)]
    return crab(eyes="eyes.x", lh="droop", rh="droop", dy=2, dx=shake, front=[L("fx.cloud")] + drops)


anim("error", [F(220, gloomy(i)) for i in range(8)])

# wake up: stretch and blink
anim("wake", [
    F(160, sleepy(2)),
    F(260, crab(eyes="eyes.closed", lift=1, lh="up", rh="up")),
    F(120, crab()),
    F(120, crab(eyes="eyes.closed")),
], loop=False)

# usage exhausted: slumped low, hands hanging, eyes down, under an empty
# battery whose last red sliver blinks; now and then a sigh and a blink.
# Not sleeping (eyes open, no z) and not error (no cloud, no x eyes).
def spent(dy, battery, eyes="eyes.down"):
    return crab(eyes=eyes, lh="droop", rh="droop", dy=dy, front=[L(f"fx.battery.{battery}")])


anim("usage_exhausted", [
    F(700, spent(3, 1)),
    F(700, spent(3, 0)),
    F(700, spent(3, 1)),
    F(700, spent(3, 0)),
    F(500, spent(2, 1)),
    F(160, spent(2, 1, "eyes.closed")),
    F(700, spent(3, 0)),
])

# working: walk/lean cycle with a prop held up in the right hand
WALK_LEGS = [
    ["leg.4", "legup.3", "leg.4", "legup.3"],
    ["leg.4"] * 4,
    ["legup.3", "leg.4", "legup.3", "leg.4"],
    ["leg.4"] * 4,
]
WALK_DX = [0, 1, 0, -1]


def walk(props, ms=140, rh="up", edx=1):
    frames = []
    for i, p in enumerate(props):
        j = i % 4
        layers = [[n, x + WALK_DX[j], y] for n, x, y in p]
        frames.append(F(ms, crab(legs=WALK_LEGS[j], dx=WALK_DX[j], rh=rh, edx=edx, front=layers)))
    return frames


def laptop(i):
    return [L("prop.laptop.base"), L(f"prop.laptop.{i}")]


anim("work.run", [
    F(130, crab(rh=None, edx=1, front=laptop(1) + [L("hand.r.type")])),
    F(130, crab(rh=None, edx=1, front=laptop(2) + [L("hand.r.type", 0, 1)])),
    F(130, crab(rh=None, edx=1, dy=1, front=laptop(2) + [L("hand.r.type")])),
    F(130, crab(rh=None, edx=1, front=laptop(3) + [L("hand.r.type", 0, 1)])),
])
anim("work.edit", walk([[L("prop.pencil")], [L("prop.pencil", 1, 1)], [L("prop.pencil")], [L("prop.pencil", -1, 1)]]))
anim("work.read", [
    F(600, crab(rh="up", eyes="eyes.up", front=[L("prop.page.1")])),
    F(600, crab(rh="up", eyes="eyes.up", dy=1, front=[L("prop.page.1", 0, 1)])),
    F(130, crab(rh="up", eyes="eyes.closed", front=[L("prop.page.2")])),
    F(600, crab(rh="up", eyes="eyes.up", front=[L("prop.page.2")])),
    F(600, crab(rh="up", eyes="eyes.up", dy=1, front=[L("prop.page.1", 0, 1)])),
])
anim("work.search", walk([[L("prop.magnifier", -1, 0)], [L("prop.magnifier", 0, -1)],
                          [L("prop.magnifier", 1, 0)], [L("prop.magnifier", 0, 1)]], edx=0))
anim("work.web", walk([[L("prop.globe.1")], [L("prop.globe.2")], [L("prop.globe.1")], [L("prop.globe.2")]]))
anim("work.mcp", walk([[L("prop.puzzle")], [L("prop.puzzle", 0, -1)], [L("prop.puzzle")], [L("prop.puzzle", 0, 1)]]))
anim("work.plan", [
    F(500, crab(rh="up", edx=1, front=[L("prop.clipboard")])),
    F(500, crab(rh="up", edx=1, dy=1, front=[L("prop.clipboard", 0, 1)])),
    F(500, crab(rh="up", edx=1, front=[L("prop.clipboard.check")])),
    F(500, crab(rh="up", edx=1, dy=1, front=[L("prop.clipboard.check", 0, 1)])),
])
anim("work.other", walk([[L("prop.gear.1")], [L("prop.gear.2")], [L("prop.gear.1")], [L("prop.gear.2")]]))
anim("work.agent", walk([[L("prop.mini_crab.1")], [L("prop.mini_crab.2", 0, -1)],
                         [L("prop.mini_crab.1")], [L("prop.mini_crab.2", 0, -1)]]))

# "catch" one-shots when the tool changes: the prop is tossed up and caught
CATCH = {
    "run": (laptop(1), None),
    "edit": ([L("prop.pencil")], "up"),
    "read": ([L("prop.page.1")], "up"),
    "search": ([L("prop.magnifier")], "up"),
    "web": ([L("prop.globe.1")], "up"),
    "agent": ([L("prop.mini_crab.1")], "up"),
    "mcp": ([L("prop.puzzle")], "up"),
    "plan": ([L("prop.clipboard")], "up"),
    "other": ([L("prop.gear.1")], "up"),
}
for kind, (props, rh) in CATCH.items():
    frames = []
    for k, (oy, ms) in enumerate([(-3, 90), (-1, 90), (0, 110)]):
        layers = [[n, x, y + oy] for n, x, y in props]
        frames.append(F(ms, crab(rh=rh, edx=1, eyes="eyes.up" if k < 2 else "eyes.open",
                                 dy=1 if k == 2 else 0, front=layers)))
    anim(f"work.{kind}.catch", frames, loop=False)

ACTIVITY_ANIMATIONS = {
    "read": "work.read", "edit": "work.edit", "run": "work.run", "search": "work.search", "web": "work.web",
    "agent": "work.agent", "mcp": "work.mcp", "plan": "work.plan", "ask": "work.other", "other": "work.other",
}
MOOD_ANIMATIONS = {
    "sleeping": "sleeping", "idle": "idle", "thinking": "thinking", "compacting": "compacting",
    "working": "work.other", "needs_input": "needs_input", "done": "done", "error": "error",
}

# ─────────────────────────── emit ───────────────────────────
used = {c for p in PARTS.values() for r in p["rows"] for c in r if c != "."}
missing = used - PALETTE.keys()
assert not missing, f"undefined palette chars: {missing}"
for name, p in PARTS.items():
    assert p["x"] >= 0 and p["y"] >= 0, f"{name}: off canvas at {p['x']},{p['y']}"
    assert p["x"] + len(p["rows"][0]) <= W and p["y"] + len(p["rows"]) <= H, f"{name}: off canvas"
for name, a in ANIMS.items():
    for f in a["frames"]:
        for layer in f["layers"]:
            assert layer[0] in PARTS, f"{name}: unknown part {layer[0]}"

sheet = {
    "version": 2,
    "width": W,
    "height": H,
    "palette": PALETTE,
    "parts": PARTS,
    "animations": ANIMS,
    "moods": MOOD_ANIMATIONS,
    "activities": ACTIVITY_ANIMATIONS,
    # Looks the frontend derives itself rather than from the wire mood.
    "states": {"usage_exhausted": "usage_exhausted"},
    "transitions": {
        "enter_needs_input": "surprise",
        "leave_sleeping": "wake",
        "activity_change": "work.{kind}.catch",
    },
}

out = os.path.join(os.path.dirname(__file__), "..", "assets", "crab", "crab.json")
os.makedirs(os.path.dirname(out), exist_ok=True)


def dump(v, indent=0):
    """JSON with one sprite row / one frame's layer list per line (diff-friendly)."""
    pad = "  " * indent
    if isinstance(v, dict):
        items = [f'{pad}  {json.dumps(k)}: {dump(x, indent + 1).lstrip()}' for k, x in v.items()]
        return pad + "{\n" + ",\n".join(items) + "\n" + pad + "}"
    if isinstance(v, list) and v and all(isinstance(x, list) for x in v):
        return pad + "[" + ", ".join(json.dumps(x) for x in v) + "]"
    if isinstance(v, list) and v and all(isinstance(x, str) for x in v):
        return pad + "[\n" + ",\n".join(f"{pad}  {json.dumps(x)}" for x in v) + "\n" + pad + "]"
    if isinstance(v, list):
        return pad + "[\n" + ",\n".join(dump(x, indent + 1) for x in v) + "\n" + pad + "]"
    return pad + json.dumps(v)


with open(out, "w") as f:
    f.write(dump(sheet) + "\n")
print(f"wrote {os.path.normpath(out)}: {len(PARTS)} parts, {len(ANIMS)} animations")
