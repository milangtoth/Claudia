#!/usr/bin/env python3
"""Source of truth for Claudia's crab pixel art.

Edit the parts / choreography below, then run:

    python3 tools/make_crab_sprites.py

It writes assets/crab/crab.json, the portable sprite sheet every frontend
loads (format documented in docs/protocol.md, validated by
crates/claudia-protocol/tests/assets.rs).
"""
import json
import os

W, H = 32, 24
# Parts are authored on a 28x22 grid and drawn 2px right / 2px lower,
# leaving room for hops, the scuttle sway and props at the edges.
X_OFF, Y_OFF = 2, 2

PALETTE = {
    "o": "#D97757",  # body
    "h": "#E8957A",  # highlight
    "H": "#F2B39C",  # top highlight
    "s": "#B85F42",  # shade
    "d": "#8F4530",  # deep shade
    "p": "#C4623F",  # pincer
    "P": "#EBA58A",  # pincer tip
    "k": "#1C1A19",  # eyes / outlines
    "w": "#FFFFFF",  # eye glint
    "b": "#F08F7E",  # blush
    "g": "#00000030",  # ground shadow
    "W": "#FFFFFF",
    "r": "#E5484D",
    "y": "#FFD166",
    "Y": "#F4A93B",
    "c": "#BFE6F7",  # bubble
    "C": "#6BBBE0",  # bubble rim
    "z": "#8EA4C8",
    "m": "#24272E",  # screen
    "G": "#6EE7A0",  # terminal text
    "a": "#A7AEB8",  # metal
    "A": "#5F6672",  # dark metal
    "n": "#F5F1E8",  # paper
    "l": "#A39C90",  # paper lines
    "e": "#F2C14E",  # pencil
    "t": "#3A3A3A",  # graphite
    "x": "#F28B9A",  # eraser
    "B": "#4A90D9",  # ocean
    "E": "#5BBE6A",  # land
    "q": "#9B7BEA",  # puzzle
}

PARTS = {}


def part(name, x, y, rows):
    widths = {len(r) for r in rows}
    assert len(widths) == 1, f"{name}: ragged rows {widths}"
    PARTS[name] = {"x": x + X_OFF, "y": y + Y_OFF, "rows": rows}


def mirror(src, dst):
    p = PARTS[src]
    w = len(p["rows"][0])
    PARTS[dst] = {"x": W - (p["x"] + w), "y": p["y"], "rows": [r[::-1] for r in p["rows"]]}


# ─────────────────────────── body ───────────────────────────
BODY = [
    ".hHHHHHHHHHHh.",
    "hoooooooooooos",
    "hoooooooooooos",
    "oooooooooooooo",
    "oooooooooooooo",
    "oooooooooooooo",
    "ooooooooooooos",
    "ssssssssssssss",
    ".dddddddddddd.",
]
part("body", 7, 8, BODY)
# breathe/crouch: one middle row removed, sits 1px lower
part("body.squash", 7, 9, BODY[:4] + BODY[5:])
# compacting: two rows removed, wider rim
part("body.squash2", 7, 10, BODY[:3] + BODY[5:])
# hop: one extra row
part("body.stretch", 7, 7, BODY[:4] + ["oooooooooooooo"] + BODY[4:])

# ─────────────────────────── eyes ───────────────────────────
part("eyes.open", 10, 10, ["kw....kw", "kk....kk", "kk....kk"])
part("eyes.blink", 10, 11, ["........", "kk....kk"])
part("eyes.wide", 10, 9, ["kw....kw", "kk....kk", "kk....kk", "kk....kk"])
part("eyes.up", 10, 9, ["kw....kw", "kk....kk"])
part("eyes.sleep", 9, 11, ["k..k..k..k", ".kk....kk."])
part("eyes.happy", 9, 10, [".kk....kk.", "k..k..k..k"])
part("eyes.spiral1", 9, 10, ["k.k....k.k", ".k......k.", "k.k....k.k"])
part("eyes.spiral2", 9, 10, [".k......k.", "kkk....kkk", ".k......k."])
part("eyes.squeeze", 9, 10, ["k........k", ".k......k.", "k........k"])
part("blush", 8, 13, ["bb........bb"])

# ─────────────────────────── claws ───────────────────────────
# chunky two-finger pincers: fingers (P tips), palm, then the arm (o)
part("claw.l.down", 0, 9, [
    "PP.PP..",
    "pp.pp..",
    "ppppooo",
    "ppppsss",
    ".pp....",
])
part("claw.l.snap", 0, 9, [
    ".PPP...",
    "ppppp..",
    "ppppooo",
    "ppppsss",
    ".pp....",
])
part("claw.l.up", 1, 1, [
    "PP.PP..",
    "pp.pp..",
    "ppppp..",
    "ppppp..",
    ".ppp...",
    "..oo...",
    "..ooo..",
    "...ooo.",
    "....ooo",
])
part("claw.l.wave", 0, 4, [
    "PP.PP..",
    "pp.pp..",
    "ppppp..",
    ".pppoo.",
    "...ooo.",
    ".....oo",
])
part("claw.l.droop", 1, 13, [
    "...ooo",
    ".pppp.",
    "pppps.",
    "PP.PP.",
])
for pose in ["down", "snap", "up", "wave", "droop"]:
    mirror(f"claw.l.{pose}", f"claw.r.{pose}")
# right claw holding a prop above it
part("claw.r.hold", 21, 8, [
    "..PP.PP",
    "..pp.pp",
    "..ppppp",
    "oooppps",
    "sss.pp.",
])
# right claw pointing down, typing on the terminal
part("claw.r.tap", 21, 9, [
    "oooppp.",
    "sssppp.",
    "..pp.pp",
    "..PP.PP",
])

# ─────────────────────────── legs ───────────────────────────
part("legs.stand", 8, 17, [".s.s....s.s.", ".s.s....s.s.", ".d.d....d.d."])
part("legs.step1", 8, 17, [".s.s....s.s.", ".s.s....s.s.", "...d......d."])
part("legs.step2", 8, 17, [".s.s....s.s.", "s.s....s.s..", "d.d....d.d.."])
part("legs.step3", 8, 17, [".s.s....s.s.", ".s.s....s.s.", ".d......d..."])
part("legs.step4", 8, 17, [".s.s....s.s.", "..s.s....s.s", "..d.d....d.d"])
part("legs.tap", 8, 17, [".s.s....s.s.", ".s.s....s.s.", ".d.d....d..."])
part("legs.tuck", 8, 17, [".d.d....d.d."])
part("legs.dangle", 8, 17, [".s.s....s.s.", ".d.d....d.d."])

# ─────────────────────────── props ───────────────────────────
part("prop.terminal.1", 21, 13, ["AAAAAAA", "AmGmmmA", "AmmGGmA", "AAAAAAA", "aaaaaaa"])
part("prop.terminal.2", 21, 13, ["AAAAAAA", "AmGmmmA", "AmmGGGA", "AAAAAAA", "aaaaaaa"])
part("prop.terminal.3", 21, 13, ["AAAAAAA", "AmGGmmA", "AmmmmmA", "AAAAAAA", "aaaaaaa"])
part("prop.pencil", 21, 3, [".....xx", "....eex", "...eee.", "..eee..", ".nee...", "tn....."])
part("prop.page.1", 22, 2, ["nnnnnl", "nllnnn", "nnnnnn", "nlllnn", "nnnnnn", "nllnnn"])
part("prop.page.2", 22, 2, ["nnnnnl", "nlllnn", "nnnnnn", "nllnnn", "nnnnnn", "nlllnn"])
part("prop.magnifier", 21, 2, [".AAA..", "AcccA.", "AcWcA.", "AcccA.", ".AAAa.", "....aa"])
part("prop.globe.1", 22, 3, [".BBBB.", "BEEBBB", "BEBBEB", "BBBEEB", "BBBBEB", ".BBBB."])
part("prop.globe.2", 22, 3, [".BBBB.", "BBEEBB", "EBBEBB", "EBBBEE", "BEBBBE", ".BBBB."])
part("prop.globe.3", 22, 3, [".BBBB.", "BBBEEB", "BEBBEB", "BEEBBB", "BEBBBB", ".BBBB."])
part("prop.gear.1", 22, 4, ["a.a.a", ".aaa.", "aaAaa", ".aaa.", "a.a.a"])
part("prop.gear.2", 22, 4, [".aaa.", "aaaaa", "aaAaa", "aaaaa", ".aaa."])
part("prop.clipboard", 22, 2, [".AAA.", "nnnnn", "nkllk", "nnnnn", "nkllk", "nnnnn"])
part("prop.clipboard.check", 22, 2, [".AAA.", "nnnnn", "nEnll", "nnnnn", "nkllk", "nnnnn"])
part("prop.puzzle", 22, 4, ["..q..", "qqqqq", "qqqq.", "qqqqq", "..q.."])
part("prop.mini_crab.1", 21, 15, ["P.....P", "p.hhh.p", "pokokop", ".sssss.", ".d...d."])
part("prop.mini_crab.2", 21, 15, ["P.....P", "p.hhh.p", "pokokop", ".sssss.", "..d.d.."])

# ─────────────────────────── effects ───────────────────────────
part("fx.shadow", 7, 20, ["..gggggggggg..", "....gggggg...."])
part("fx.shadow.small", 9, 20, ["..gggggg..", "...gggg..."])
part("fx.z", 21, 6, ["zzz", ".z.", "zzz"])
part("fx.Z", 23, 1, ["zzzz", "..z.", ".z..", "zzzz"])
part("fx.bubble.1", 21, 11, ["c"])
part("fx.bubble.2", 21, 10, ["Cc", "cC"])
part("fx.bubble.3", 21, 8, [".CC.", "CWcC", "CccC", ".CC."])
part("fx.pop", 21, 8, ["c..c", ".W..", "..W.", "c..c"])
part("fx.bang", 11, 0, [".kkk.", "kWrWk", "kWrWk", "kWWWk", "kWrWk", ".kkk."])
for i, filled in enumerate(["kWAWWWWWk", "kWAWAWWWk", "kWAWAWAWk"], start=1):
    part(f"fx.dots.{i}", 18, 0, [".kkkkkkk.", "kWWWWWWWk", filled, "kWWWWWWWk", ".kkkkkkk.", "..k......", ".k......."])
part("fx.sparkle", 11, 0, ["..y..", "..y..", "yyYyy", "..y..", "..y.."])
part("fx.sparkle.small", 3, 3, [".y.", "yYy", ".y."])
part("fx.star", 0, 0, [".y.", "yYy", ".y."])
part("fx.spark.l", 4, 12, ["y.", ".y", "y."])
part("fx.spark.r", 22, 12, [".y", "y.", ".y"])
part("fx.confetti.1", 2, 0, [
    "...r.........B.........y",
    "........y...............",
    ".E..............q.......",
    "..........r.............",
    "....................E...",
])
part("fx.confetti.2", 2, 0, [
    "..........B.............",
    ".y..................r...",
    ".......q................",
    "...r.............E......",
    "..............y.........",
])
part("fx.confetti.3", 2, 0, [
    "......E...........r.....",
    "..............q.........",
    "...........y............",
    ".r......................",
    "........B............y..",
])

# ─────────────────────────── choreography ───────────────────────────


def L(name, dx=0, dy=0):
    return [name, dx, dy]


def crab(eyes="eyes.open", lc="claw.l.down", rc="claw.r.down", legs="legs.stand", body="body",
         dx=0, dy=0, eye_dx=0, eye_dy=0, blush=False, shadow="fx.shadow", behind=(), front=(),
         lc_d=(0, 0), rc_d=(0, 0)):
    """One composed frame. dy < 0 lifts the whole crab (legs too);
    dy > 0 lowers the body onto the legs (crouch/slump)."""
    air = min(dy, 0)
    out = []
    if shadow:
        out.append(L(shadow))
    out += list(behind)
    out.append(L(legs, dx, air))
    out.append(L(body, dx, dy))
    if lc:
        out.append(L(lc, dx + lc_d[0], dy + lc_d[1]))
    if rc:
        out.append(L(rc, dx + rc_d[0], dy + rc_d[1]))
    out.append(L(eyes, dx + eye_dx, dy + eye_dy))
    if blush:
        out.append(L("blush", dx, dy))
    out += list(front)
    return out


def F(ms, layers):
    return {"ms": ms, "layers": layers}


ANIMS = {}


def anim(name, frames, loop=True):
    ANIMS[name] = {"loop": loop, "frames": frames}


# idle: breathe, blink, glance around, snap a claw
breathe_in = crab()
breathe_out = crab(body="body.squash", eye_dy=1, lc_d=(0, 1), rc_d=(0, 1))
anim("idle", [
    F(700, breathe_in), F(700, breathe_out),
    F(700, breathe_in), F(120, crab(eyes="eyes.blink")), F(580, breathe_out),
    F(500, crab(eye_dx=-1)), F(500, crab(eye_dx=-1, body="body.squash", eye_dy=1, lc_d=(0, 1), rc_d=(0, 1))),
    F(500, crab(eye_dx=1)), F(300, crab()),
    F(140, crab(rc="claw.r.snap")), F(140, crab()), F(140, crab(rc="claw.r.snap")), F(500, breathe_out),
    F(700, breathe_in), F(120, crab(eyes="eyes.blink")), F(700, breathe_out),
])

# sleeping: tucked, slow breath, bubble from the mouth, rising z's
def sleepy(body="body", front=()):
    lift = 1 if body == "body" else 0
    return crab(eyes="eyes.sleep", legs="legs.tuck", body=body, dy=1 + (0 if body == "body" else 0), blush=True,
                lc="claw.l.droop", rc="claw.r.droop", lc_d=(0, -1), rc_d=(0, -1), front=front,
                eye_dy=0 if lift else 1)


anim("sleeping", [
    F(800, sleepy(front=[L("fx.bubble.1")])),
    F(800, sleepy("body.squash", front=[L("fx.bubble.2"), L("fx.z")])),
    F(800, sleepy(front=[L("fx.bubble.3"), L("fx.z", 1, -2)])),
    F(250, sleepy("body.squash", front=[L("fx.pop"), L("fx.z", 2, -4), L("fx.Z")])),
    F(800, sleepy("body.squash", front=[L("fx.Z", 1, -1)])),
    F(800, sleepy(front=[])),
])

# thinking: claw to chin, eyes up, dots fill in, foot tap
def think(dots, legs="legs.stand", eye_dx=1):
    # pondering: the left pincer clicks while a foot taps
    lc = "claw.l.snap" if legs == "legs.tap" else "claw.l.down"
    return crab(eyes="eyes.up", lc=lc, legs=legs, eye_dx=eye_dx, front=[L(f"fx.dots.{dots}")])


anim("thinking", [
    F(380, think(1)), F(380, think(1, "legs.tap")),
    F(380, think(2)), F(380, think(2, "legs.tap")),
    F(380, think(3)), F(380, think(3, "legs.tap", 0)),
    F(380, think(3, eye_dx=0)), F(380, think(1, "legs.tap", 0)),
])

# compacting: squeezed like a sponge
anim("compacting", [
    F(220, crab(eyes="eyes.squeeze", body="body.squash", eye_dy=1, lc_d=(1, 1), rc_d=(-1, 1))),
    F(220, crab(eyes="eyes.squeeze", body="body.squash2", eye_dy=1, lc_d=(2, 2), rc_d=(-2, 2),
                front=[L("fx.spark.l"), L("fx.spark.r")])),
    F(220, crab(eyes="eyes.squeeze", body="body.squash", eye_dy=1, lc_d=(1, 1), rc_d=(-1, 1))),
    F(260, crab(eyes="eyes.blink")),
])

# needs input: crouch → hop → land, claws waving, "!" bubble
bang = lambda dy=0: [L("fx.bang", 0, dy)]
anim("needs_input", [
    F(110, crab(eyes="eyes.wide", body="body.squash", eye_dy=1, dy=0, lc_d=(0, 1), rc_d=(0, 1), front=bang(1))),
    F(90, crab(eyes="eyes.wide", body="body.stretch", lc="claw.l.up", rc="claw.r.up", eye_dy=-1, dy=-1,
               shadow="fx.shadow.small", front=bang(-1))),
    F(170, crab(eyes="eyes.wide", lc="claw.l.up", rc="claw.r.wave", legs="legs.dangle", dy=-2,
                shadow="fx.shadow.small", front=bang(-1))),
    F(170, crab(eyes="eyes.wide", lc="claw.l.wave", rc="claw.r.up", legs="legs.dangle", dy=-2,
                shadow="fx.shadow.small", front=bang(-1))),
    F(110, crab(eyes="eyes.wide", body="body.squash", eye_dy=1, lc_d=(0, 1), rc_d=(0, 1), front=bang(1))),
    F(320, crab(eyes="eyes.wide", lc="claw.l.up", rc="claw.r.wave", front=bang())),
    F(320, crab(eyes="eyes.wide", lc="claw.l.wave", rc="claw.r.up", front=bang())),
    F(320, crab(eyes="eyes.wide", lc="claw.l.up", rc="claw.r.wave", front=bang())),
    F(120, crab(eyes="eyes.blink", lc="claw.l.wave", rc="claw.r.up", front=bang())),
    F(320, crab(eyes="eyes.wide", lc="claw.l.wave", rc="claw.r.up", front=bang())),
])
anim("surprise", [
    F(90, crab(eyes="eyes.blink")),
    F(140, crab(eyes="eyes.wide", body="body.stretch", lc="claw.l.up", rc="claw.r.up", eye_dy=-1, dy=-2,
                legs="legs.dangle", shadow="fx.shadow.small")),
    F(120, crab(eyes="eyes.wide", body="body.squash", eye_dy=1, lc_d=(0, 1), rc_d=(0, 1))),
], loop=False)

# done: the celebration you liked — same rhythm, nicer art, confetti
def party(up, confetti, sparkle_dy=0):
    return crab(eyes="eyes.happy", lc="claw.l.up" if up else "claw.l.down", rc="claw.r.up" if up else "claw.r.down",
                dy=-1 if up else 0, blush=True, shadow="fx.shadow.small" if up else "fx.shadow",
                behind=[L(f"fx.confetti.{confetti}")], front=[L("fx.sparkle", 0, sparkle_dy)] if up else [])


anim("done", [
    F(450, party(True, 1)), F(450, party(False, 2)),
    F(450, party(True, 3, 1)), F(450, party(False, 1)),
])

# error: slumped, dizzy, stars orbiting the head
ORBIT = [(7, 6), (10, 3), (14, 2), (18, 3), (21, 6), (14, 7)]


def dizzy(i, eyes):
    stars = [L("fx.star", *ORBIT[(i + k * 2) % len(ORBIT)]) for k in range(3)]
    return crab(eyes=eyes, dy=1, lc="claw.l.droop", rc="claw.r.droop", body="body", front=stars,
                legs="legs.stand", dx=(-1 if i % 2 else 0))


anim("error", [F(170, dizzy(i, "eyes.spiral1" if i % 2 == 0 else "eyes.spiral2")) for i in range(6)])

# wake up: stretch and blink
anim("wake", [
    F(160, crab(eyes="eyes.sleep", legs="legs.tuck", dy=1)),
    F(260, crab(eyes="eyes.blink", body="body.stretch", lc="claw.l.up", rc="claw.r.up", eye_dy=-1)),
    F(120, crab(eyes="eyes.open")),
    F(120, crab(eyes="eyes.blink")),
], loop=False)

# working: one animation per activity kind
SCUTTLE = ["legs.step1", "legs.step2", "legs.step3", "legs.step4"]
SWAY = [0, -1, 0, 1]


def scuttle(props, eyes_dx=1, eye_dy=0, ms=140, lc_cycle=("claw.l.down", "claw.l.down", "claw.l.snap", "claw.l.down")):
    frames = []
    for i, prop in enumerate(props):
        j = i % 4
        p = prop if isinstance(prop, list) else [L(prop)]
        moved = [[n, dx + SWAY[j], dy] for n, dx, dy in p]
        frames.append(F(ms, crab(legs=SCUTTLE[j], dx=SWAY[j], rc="claw.r.hold", lc=lc_cycle[j],
                                 eye_dx=eyes_dx, eye_dy=eye_dy, front=moved)))
    return frames


anim("work.run", [
    F(130, crab(rc="claw.r.tap", eye_dx=1, front=[L("prop.terminal.1")])),
    F(130, crab(rc="claw.r.tap", rc_d=(0, 1), eye_dx=1, front=[L("prop.terminal.2")])),
    F(130, crab(rc="claw.r.tap", eye_dx=1, lc="claw.l.snap", front=[L("prop.terminal.2")])),
    F(130, crab(rc="claw.r.tap", rc_d=(0, 1), eye_dx=1, front=[L("prop.terminal.3")])),
    F(130, crab(rc="claw.r.tap", eye_dx=1, front=[L("prop.terminal.3")])),
    F(130, crab(rc="claw.r.tap", rc_d=(0, 1), eye_dx=1, body="body.squash", eye_dy=1, lc_d=(0, 1),
                front=[L("prop.terminal.1")])),
])
anim("work.edit", scuttle([
    [L("prop.pencil")], [L("prop.pencil", 1, 1)], [L("prop.pencil")], [L("prop.pencil", -1, 1)],
]))
anim("work.read", [
    F(600, crab(rc="claw.r.hold", eye_dx=1, eye_dy=-1, front=[L("prop.page.1")])),
    F(600, crab(rc="claw.r.hold", eye_dx=1, eye_dy=-1, body="body.squash", lc_d=(0, 1), front=[L("prop.page.1", 0, 1)])),
    F(120, crab(rc="claw.r.hold", eyes="eyes.blink", eye_dx=1, front=[L("prop.page.2")])),
    F(600, crab(rc="claw.r.hold", eye_dx=1, eye_dy=-1, front=[L("prop.page.2")])),
    F(600, crab(rc="claw.r.hold", eye_dx=1, eye_dy=-1, body="body.squash", lc_d=(0, 1), front=[L("prop.page.1", 0, 1)])),
])
anim("work.search", scuttle([
    [L("prop.magnifier", -1, 0)], [L("prop.magnifier", 0, -1)], [L("prop.magnifier", 1, 0)], [L("prop.magnifier", 0, 1)],
], eyes_dx=0))
anim("work.web", scuttle(["prop.globe.1", "prop.globe.2", "prop.globe.3", "prop.globe.2"]))
anim("work.agent", [
    F(150, crab(legs=SCUTTLE[i % 4], dx=SWAY[i % 4], eye_dx=1,
                front=[L("prop.mini_crab.1" if i % 2 == 0 else "prop.mini_crab.2", SWAY[(i + 2) % 4], 0)]))
    for i in range(4)
])
anim("work.mcp", scuttle([[L("prop.puzzle")], [L("prop.puzzle", 0, -1)], [L("prop.puzzle")], [L("prop.puzzle", 0, 1)]]))
anim("work.plan", [
    F(500, crab(rc="claw.r.hold", eye_dx=1, front=[L("prop.clipboard")])),
    F(500, crab(rc="claw.r.hold", eye_dx=1, body="body.squash", eye_dy=1, lc_d=(0, 1), front=[L("prop.clipboard", 0, 1)])),
    F(500, crab(rc="claw.r.hold", eye_dx=1, front=[L("prop.clipboard.check")])),
    F(500, crab(rc="claw.r.hold", eye_dx=1, body="body.squash", eye_dy=1, lc_d=(0, 1), front=[L("prop.clipboard.check", 0, 1)])),
])
anim("work.other", scuttle(["prop.gear.1", "prop.gear.2", "prop.gear.1", "prop.gear.2"]))

# "catch" one-shots played when the tool changes: the prop is tossed up
FIRST_PROP = {
    "run": "prop.terminal.1", "edit": "prop.pencil", "read": "prop.page.1", "search": "prop.magnifier",
    "web": "prop.globe.1", "agent": "prop.mini_crab.1", "mcp": "prop.puzzle", "plan": "prop.clipboard",
    "other": "prop.gear.1",
}
for kind, prop in FIRST_PROP.items():
    rc = "claw.r.tap" if kind == "run" else "claw.r.hold"
    if kind in ("run", "agent"):
        toss = [(0, -2), (0, -1), (0, 0)]
    else:
        toss = [(0, -4), (0, -2), (0, 0)]
    anim(f"work.{kind}.catch", [
        F(90, crab(rc="claw.r.up", eye_dx=1, eye_dy=-1, front=[L(prop, *toss[0])])),
        F(90, crab(rc="claw.r.up", eye_dx=1, eye_dy=-1, front=[L(prop, *toss[1])])),
        F(110, crab(rc=rc, body="body.squash", eye_dy=1, eye_dx=1, lc_d=(0, 1), front=[L(prop, *toss[2])])),
    ], loop=False)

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
for name, a in ANIMS.items():
    for f in a["frames"]:
        for layer in f["layers"]:
            assert layer[0] in PARTS, f"{name}: unknown part {layer[0]}"

sheet = {
    "version": 1,
    "width": W,
    "height": H,
    "palette": PALETTE,
    "parts": PARTS,
    "animations": ANIMS,
    "moods": MOOD_ANIMATIONS,
    "activities": ACTIVITY_ANIMATIONS,
    "transitions": {
        "enter_needs_input": "surprise",
        "leave_sleeping": "wake",
        "activity_change": "work.{kind}.catch",
    },
    "menu_bar": {"animation": "idle", "frame": 0, "hide": ["fx.shadow", "eyes.open"]},
}

out = os.path.join(os.path.dirname(__file__), "..", "assets", "crab", "crab.json")
os.makedirs(os.path.dirname(out), exist_ok=True)


def dump(v, indent=0):
    """JSON with one sprite row / one frame layer list per line (diff-friendly)."""
    pad = "  " * indent
    if isinstance(v, dict):
        items = [f'{pad}  {json.dumps(k)}: {dump(x, indent + 1).lstrip()}' for k, x in v.items()]
        return pad + "{\n" + ",\n".join(items) + "\n" + pad + "}"
    if isinstance(v, list) and v and all(isinstance(x, (str, int)) for x in v) and any(isinstance(x, int) for x in v):
        return pad + json.dumps(v)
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
