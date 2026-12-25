"""Makes the sample platformer's pictures, clips, effects, moments, project file and level.

Run from the sample's folder: `python3 tools/make.py`. Game code (`code/`)
and the play-through (`playthrough.txt`) are written by hand; everything
this makes can be made again at any time.
"""
import hashlib, os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ART = os.path.join(ROOT, "art")
PER_UNIT = 16


# IDs given before these files had the names they have now.
KEPT = {
    "hero.canim": "f98f6158b82a2414",
    "slime.canim": "6caa6eb70539883a",
    "level.clevel": "cdf75425768a047f",
}


def pid(name):
    if name in KEPT:
        return KEPT[name]
    return hashlib.sha1(("sample-platformer/" + name).encode()).hexdigest()[:16]


def sidecar(path, name, pieces=()):
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    lines = ['id = "%s"' % pid(name), 'hash = "%s"' % digest]
    for p in pieces:
        lines += ["", "[[piece]]", 'name = "%s"' % p[0], "x = %d" % p[1], "y = %d" % p[2], "w = %d" % p[3], "h = %d" % p[4]]
    open(path + ".cmeta", "w").write("\n".join(lines) + "\n")
    return pid(name)


def save_picture(img, name, pieces=()):
    path = os.path.join(ART, name + ".png")
    img.save(path)
    return sidecar(path, name, pieces)


def sheet(frames):
    """Frames (name, picture) side by side on one sheet: it and its pieces."""
    w = sum(f.width + 1 for _, f in frames)
    h = max(f.height for _, f in frames)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    pieces, x = [], 0
    for name, f in frames:
        out.alpha_composite(f, (x, 0))
        pieces.append((name, x, 0, f.width, f.height))
        x += f.width + 1
    return out, pieces


# The hero: 32 by 24, standing on the middle of its bottom edge, facing right.
SKIN, TUNIC, BOOTS, HAIR, STEEL = (238, 196, 160, 255), (64, 132, 92, 255), (70, 50, 40, 255), (120, 72, 40, 255), (220, 226, 236, 255)


def hero(step=0, crouch=0, sword=None):
    img = Image.new("RGBA", (32, 24), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    top = 2 + crouch
    d.rectangle([13, top, 18, top + 5], fill=SKIN)          # head
    d.rectangle([13, top, 18, top + 1], fill=HAIR)
    d.rectangle([12, top + 6, 19, top + 14], fill=TUNIC)    # body
    legs = [(13, 15), (12, 16), (14, 14), (13, 17)][step % 4]
    d.rectangle([legs[0], top + 15, legs[0] + 1, 23], fill=BOOTS)
    d.rectangle([legs[1] + 1, top + 15, legs[1] + 2, 23], fill=BOOTS)
    if sword == "up":
        d.line([17, top + 8, 14, top - 2], fill=STEEL, width=2)
    elif sword == "out":
        d.line([19, top + 9, 31, top + 7], fill=STEEL, width=2)
    elif sword == "down":
        d.line([19, top + 10, 29, top + 15], fill=STEEL, width=2)
    else:
        d.line([19, top + 9, 21, top + 3], fill=STEEL, width=1)
    return img


def slime(squash=0):
    img = Image.new("RGBA", (16, 12), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse([1 - squash, 2 + squash, 14 + squash, 11], fill=(110, 200, 90, 255))
    d.rectangle([5, 5 + squash, 6, 6 + squash], fill=(20, 40, 20, 255))
    d.rectangle([9, 5 + squash, 10, 6 + squash], fill=(20, 40, 20, 255))
    return img


def tile(kind):
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    if kind == "Grass":
        d.rectangle([0, 0, 15, 15], fill=(120, 84, 56, 255))
        d.rectangle([0, 0, 15, 4], fill=(96, 170, 72, 255))
    elif kind == "Dirt":
        d.rectangle([0, 0, 15, 15], fill=(120, 84, 56, 255))
        d.point([(3, 4), (10, 9), (6, 12)], fill=(96, 66, 44, 255))
    elif kind == "Stone":
        d.rectangle([0, 0, 15, 15], fill=(110, 110, 124, 255))
        d.line([0, 7, 15, 7], fill=(90, 90, 104, 255))
    elif kind == "Spikes":
        for x in range(0, 16, 4):
            d.polygon([(x, 15), (x + 2, 6), (x + 3, 15)], fill=(200, 200, 210, 255))
    return img


def plain(size, colour, draw=None):
    img = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, size[0] - 1, size[1] - 1], fill=colour)
    if draw:
        draw(d)
    return img


def main():
    os.makedirs(ART, exist_ok=True)
    names = ["Grass", "Dirt", "Stone", "Spikes"]
    tiles, tile_pieces = sheet([(n, tile(n)) for n in names])
    tiles_id = save_picture(tiles, "tiles", tile_pieces)

    frames = [
        ("Idle1", hero()), ("Idle2", hero(crouch=1)),
        ("Run1", hero(0)), ("Run2", hero(1)), ("Run3", hero(2)), ("Run4", hero(3)),
        ("Jump", hero(2)),
        ("Slash1", hero(sword="up")), ("Slash2", hero(sword="out")), ("Slash3", hero(sword="out")), ("Slash4", hero(sword="down")),
    ]
    hero_img, hero_pieces = sheet(frames)
    hero_id = save_picture(hero_img, "hero", hero_pieces)

    slime_img, slime_pieces = sheet([("Slime1", slime()), ("Slime2", slime(1))])
    slime_id = save_picture(slime_img, "slime", slime_pieces)

    coin_id = save_picture(plain((8, 8), (240, 200, 60, 255)), "coin")
    key_id = save_picture(plain((12, 6), (220, 70, 60, 255), lambda d: d.rectangle([0, 0, 3, 5], fill=(250, 120, 100, 255))), "key")
    door_id = save_picture(plain((16, 48), (140, 60, 50, 255), lambda d: d.rectangle([11, 22, 13, 25], fill=(230, 200, 80, 255))), "door")
    flag_id = save_picture(plain((12, 32), (0, 0, 0, 0), lambda d: (d.rectangle([0, 0, 1, 31], fill=(200, 200, 200, 255)), d.rectangle([2, 0, 11, 7], fill=(240, 200, 60, 255)))), "flag")
    goal_id = save_picture(plain((12, 32), (0, 0, 0, 0), lambda d: (d.rectangle([0, 0, 1, 31], fill=(200, 200, 200, 255)), d.rectangle([2, 0, 11, 7], fill=(80, 160, 240, 255)))), "goal")
    platform_id = save_picture(plain((32, 8), (150, 120, 90, 255), lambda d: d.rectangle([0, 0, 31, 1], fill=(190, 160, 120, 255))), "platform")
    sky = Image.new("RGBA", (320, 180))
    d = ImageDraw.Draw(sky)
    for y in range(180):
        t = y / 179
        d.line([0, y, 319, y], fill=(int(90 + 80 * t), int(140 + 60 * t), int(210 + 30 * t), 255))
    sky_id = save_picture(sky, "sky")

    # Clips: the hero's (its sword's hitbox on the swing's two middle
    # frames) and the slime's.
    hero_clips = f'''format = 1
picture = "{hero_id}"

[[clip]]
name = "Idle"
fps = 2.0
loop = true

[[clip.direction]]
facing = "Right"
frames = ["Idle1", "Idle2"]

[[clip]]
name = "Run"
fps = 10.0
loop = true

[[clip.direction]]
facing = "Right"
frames = ["Run1", "Run2", "Run3", "Run4"]

[[clip]]
name = "Jump"
fps = 1.0
loop = true

[[clip.direction]]
facing = "Right"
frames = ["Jump"]

[[clip]]
name = "Slash"
fps = 16.0
loop = false
trail = [2, 3]

[[clip.direction]]
facing = "Right"
frames = ["Slash1", "Slash2", "Slash3", "Slash4"]

[[clip.hitbox]]
name = "Sword"
size = [1.0, 0.8]
offset = [1.0, 0.75]
frames = [2, 3]
layers = 2
'''
    path = os.path.join(ART, "hero.canim")
    open(path, "w").write(hero_clips)
    hero_clips_id = sidecar(path, "hero.canim")
    slime_clips = f'''format = 1
picture = "{slime_id}"

[[clip]]
name = "Crawl"
fps = 4.0
loop = true

[[clip.direction]]
facing = "Right"
frames = ["Slime1", "Slime2"]
'''
    path = os.path.join(ART, "slime.canim")
    open(path, "w").write(slime_clips)
    slime_clips_id = sidecar(path, "slime.canim")

    feel()

    # The project.
    open(os.path.join(ROOT, "Platformer.cge"), "w").write('''format = 1
name = "Platformer"
main = "level.clevel"
tags = ["Player"]

[game]
resolution = [320, 180]
per_unit = 16.0
scaling = "pixel-perfect"
ticks_per_second = 60

[[actions]]
name = "Move"
kind = "axis"
left = ["A", "Left"]
right = ["D", "Right"]
down = ["S", "Down"]
up = ["W", "Up"]

[[actions]]
name = "Jump"
kind = "button"
inputs = ["Space"]

[[actions]]
name = "Attack"
kind = "button"
inputs = ["J", "Mouse Left"]
''')

    level(tiles_id, hero_id, hero_clips_id, slime_id, slime_clips_id, coin_id, key_id, door_id, flag_id, goal_id, platform_id, sky_id)


def effect(name, count, life, speed, up, spread, size, pull, first, last, more=""):
    """An effect of one burst: `up` and `spread` in degrees, its colour from
    `first` to `last`, and `more` of the emitter's cards."""
    path = os.path.join(ROOT, "effects", name + ".ceffect")
    open(path, "w").write(f'''format = 1

[[emitter]]
name = "{name}"
on = true

[emitter.burst]
count = {count}

[emitter.particle]
lifetime = [{life[0]}, {life[1]}]
speed = [{speed[0]}, {speed[1]}]
direction = {up}
spread = {spread}
size = [{size[0]}, {size[1]}]

[emitter.gravity]
pull = {pull}

[emitter.colour]

[[emitter.colour.stop]]
at = 0.0
colour = {first}

[[emitter.colour.stop]]
at = 1.0
colour = {last}

[emitter.look]
shape = "square"
blend = "normal"
{more}''')
    return sidecar(path, name + ".ceffect")


def moment(name, far, parts):
    """A moment of `parts`: each when it starts, how long it lasts, what it
    does, and its settings."""
    out = ["format = 1", "strength = 1.0", "far = %s" % far]
    for at, lasts, does, *settings in parts:
        out += ["", "[[part]]", "at = %s" % at, "lasts = %s" % lasts, 'does = "%s"' % does, *settings]
    path = os.path.join(ROOT, "moments", name + ".cmoment")
    open(path, "w").write("\n".join(out) + "\n")
    sidecar(path, name + ".cmoment")


def feel():
    """The effects, and the moments that play them: the slime cut down, and
    the goal reached."""
    for folder in ("effects", "moments"):
        os.makedirs(os.path.join(ROOT, folder), exist_ok=True)
    drip = effect("Drip", 3, (0.15, 0.3), (15.0, 35.0), 90.0, 120.0, (1.0, 1.0), -150.0,
                  [0.45, 0.85, 0.4, 0.9], [0.3, 0.65, 0.3, 0.0])
    splat = effect("Splat", 18, (0.9, 1.5), (50.0, 130.0), 80.0, 130.0, (1.0, 3.0), -380.0,
                   [0.5, 0.9, 0.42, 1.0], [0.3, 0.65, 0.3, 0.7], f'''
[emitter.size]
from = 1.0
to = 0.4

[emitter.hits]
on = true
then = "bounces"
back = 0.35
slides = 0.5

[emitter.another]
when = "hits"
effect = "{drip}"
often = 0.4
''')
    cheer = effect("Cheer", 28, (1.0, 1.6), (90.0, 190.0), 90.0, 70.0, (1.0, 2.0), -220.0,
                   [1.0, 0.95, 0.6, 1.0], [0.4, 0.6, 1.0, 0.0], '''
[emitter.trail]
lasts = 0.15
''')
    moment("SlimeCut", 20.0, [
        (0.0, 0.06, "freeze"),
        (0.06, 0.2, "shake", "strength = 0.1"),
        (0.06, 0.0, "effect", 'effect = "%s"' % splat),
    ])
    moment("Goal", 30.0, [
        (0.0, 0.0, "effect", 'effect = "%s"' % cheer),
        (0.0, 0.9, "zoom", "by = 0.12"),
        (0.25, 0.0, "effect", 'effect = "%s"' % cheer),
    ])


def level(tiles_id, hero_id, hero_clips_id, slime_id, slime_clips_id, coin_id, key_id, door_id, flag_id, goal_id, platform_id, sky_id):
    """Two rooms side by side, each a camera area: the first with a coin, a
    checkpoint, a pit of spikes with a platform across it and a slime on
    patrol; the second with a lift up to a ledge holding the key, a door it
    opens, and the goal."""
    cells = []
    pit = range(9, 12)
    for x in range(-1, 41):
        if x in pit:
            cells.append([x, -3, 3])            # spikes at the pit's bottom
            cells.append([x, -4, 1])
        else:
            cells.append([x, -1, 0])
            cells.append([x, -2, 1])
            cells.append([x, -3, 1])
            cells.append([x, -4, 1])
    for y in range(0, 11):                       # the walls at both ends
        cells.append([-1, y, 2])
        cells.append([40, y, 2])
    for x in range(24, 32):                      # the ledge with the key, beside the lift
        cells.append([x, 3, 2])

    out = ['format = 1', 'categories = ["Rooms", "Hero", "Things"]', '']
    n = {}

    def entity(name, at, body, category=None):
        n[name] = len(n)
        out.append("[[entity]]")
        out.append('name = "%s"' % name)
        if category:
            out.append('category = "%s"' % category)
        out.append("position = [%s, %s]" % (float(at[0]), float(at[1])))
        out.extend(body)
        out.append("")

    entity("Sky", (0, 0), ['look = { picture = "%s" }' % sky_id, "[entity.parallax]", "scroll = [0.0, 0.0]", "repeat_across = true"])
    entity("Ground", (0, 0), [
        "[entity.tiles]", 'picture = "%s"' % tiles_id, "cell = [16, 16]",
        'names = ["Grass", "Dirt", "Stone", "Spikes"]',
        "cells = %s" % cells,
        "[entity.collider]", "tiles = true",
    ])
    entity("Room 1", (9.5, 3.0), ["[entity.camera_area]", "size = [21.0, 11.25]", "slide = 0.4"], "Rooms")
    entity("Room 2", (30.0, 3.0), ["[entity.camera_area]", "size = [20.0, 11.25]", "slide = 0.4"], "Rooms")
    entity("Hero", (1.0, 0.0), [
        'tags = ["Player"]',
        'look = { picture = "%s", clips = { file = "%s", clip = "Idle" } }' % (hero_id, hero_clips_id),
        "[entity.collider]", "size = [0.75, 1.4]", "offset = [0.0, 0.7]", "layers = [1]",
        "[entity.trail]", "copies = 4", "plain = true", "lasts = 0.25", "colour = [0.86, 0.9, 1.0, 0.7]",
        "[entity.character]", "run_speed = 6.0", "speed_up = 0.08", "slow_down = 0.05", "jump_height = 3.0",
        "time_up = 0.35", "lower_jump = true", "grace = 0.1", "early_press = 0.1", "fastest_fall = 20.0",
        'moves = "Move"', 'jump = "Jump"',
        "[[entity.code]]", 'module = "Health"', "values = { most = 3 }",
        "[[entity.code]]", 'module = "Player"',
        "[[entity.code]]", 'module = "Hero"',
    ], "Hero")
    entity("Camera", (9.5, 3.0), [
        "[entity.camera]", "active = true", "follows = %d" % n["Hero"], "dead_zone = [1.0, 1.0]",
        "smoothing = 0.1", "areas = true",
    ], "Hero")

    def zone(size, offset=(0.0, 0.0), layers=(1,)):
        return ["[entity.zone]", "size = [%s, %s]" % size, "offset = [%s, %s]" % offset, "layers = %s" % list(layers)]

    def coin(name, at):
        entity(name, at, ['look = { picture = "%s" }' % coin_id] + zone((0.6, 0.6), (0.0, 0.25)) + ["[[entity.code]]", 'module = "Coin"'], "Things")

    coin("Coin 1", (4.0, 0.25))
    entity("Checkpoint", (6.0, 0.0), ['look = { picture = "%s" }' % flag_id] + zone((1.0, 3.0), (0.0, 1.5)) + ["[[entity.code]]", 'module = "Checkpoint"'], "Things")
    entity("Spikes", (10.5, -2.0), zone((3.0, 0.8), (0.0, 0.0)) + ["[[entity.code]]", 'module = "Hazard"'], "Things")
    entity("Pit path", (10.5, 0.0), ["[entity.path]", "points = [[-0.5, 0.0], [0.5, 0.0]]"], "Things")
    entity("Pit platform", (10.0, 0.0), [
        'look = { picture = "%s" }' % platform_id,
        "[entity.collider]", "size = [2.0, 0.5]", "offset = [0.0, -0.25]", "layers = [1]", "carries = true",
        "[entity.follows]", "path = %d" % n["Pit path"], "speed = 1.0", 'goes = "back and forth"', "wait = 0.5",
    ], "Things")
    coin("Coin 2", (14.0, 0.25))
    entity("Slime walk", (16.0, 0.0), ["[entity.path]", "points = [[-2.0, 0.0], [2.0, 0.0]]"], "Things")
    entity("Slime", (14.0, 0.0), [
        'look = { picture = "%s", clips = { file = "%s", clip = "Crawl" } }' % (slime_id, slime_clips_id),
        "[entity.collider]", "size = [0.9, 0.7]", "offset = [0.0, 0.35]", "layers = [2]",
    ] + zone((0.9, 0.7), (0.0, 0.35)) + [
        "[entity.follows]", "path = %d" % n["Slime walk"], "speed = 1.5", 'goes = "back and forth"',
        "[[entity.code]]", 'module = "Health"', "values = { most = 1 }",
        "[[entity.code]]", 'module = "Hazard"',
        "[[entity.code]]", 'module = "Slime"',
    ], "Things")
    entity("Lift path", (23.0, 0.0), ["[entity.path]", "points = [[0.0, 0.0], [0.0, 4.0]]"], "Things")
    entity("Lift", (23.0, 0.0), [
        'look = { picture = "%s" }' % platform_id,
        "[entity.collider]", "size = [2.0, 0.5]", "offset = [0.0, -0.25]", "layers = [1]", "carries = true",
        "[entity.follows]", "path = %d" % n["Lift path"], "speed = 2.0", 'goes = "back and forth"', "wait = 1.0",
    ], "Things")
    coin("Coin 3", (26.0, 4.25))
    entity("Key", (30.0, 4.0), ['look = { picture = "%s" }' % key_id] + zone((0.8, 0.8), (0.0, 0.4)) + ["[[entity.code]]", 'module = "Key"'], "Things")
    entity("Door", (35.0, 0.0), [
        'look = { picture = "%s" }' % door_id,
        "[entity.collider]", "size = [1.0, 3.0]", "offset = [0.0, 1.5]", "layers = [1]",
    ] + zone((1.6, 3.0), (0.0, 1.5)) + ["[[entity.code]]", 'module = "Door"'], "Things")
    entity("Goal", (38.0, 0.0), ['look = { picture = "%s" }' % goal_id] + zone((1.0, 3.0), (0.0, 1.5)) + ["[[entity.code]]", 'module = "Goal"'], "Things")

    path = os.path.join(ROOT, "level.clevel")
    open(path, "w").write("\n".join(out))
    sidecar(path, "level.clevel")


if __name__ == "__main__":
    main()
