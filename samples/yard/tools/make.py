"""Makes the sample yard's pictures, skeleton, tiles, project file and level.

Run from the sample's folder: `python3 tools/make.py`. Game code (`code/`)
and the play-through (`playthrough.txt`) are written by hand; everything
this makes can be made again at any time.
"""
import hashlib, math, os, random, re
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLEAR = (0, 0, 0, 0)


def pid(name):
    return hashlib.sha1(("sample-yard/" + name).encode()).hexdigest()[:16]


def sidecar(path, name, pieces=()):
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    lines = ['id = "%s"' % pid(name), 'hash = "%s"' % digest]
    for p in pieces:
        lines += ["", "[[piece]]", 'name = "%s"' % p[0], "x = %d" % p[1], "y = %d" % p[2], "w = %d" % p[3], "h = %d" % p[4]]
    open(path + ".cmeta", "w").write("\n".join(lines) + "\n")
    return pid(name)


def text_file(folder, name, text):
    path = os.path.join(ROOT, folder, name)
    open(path, "w").write(text)
    return sidecar(path, name)


def save(img, name, pieces=()):
    path = os.path.join(ROOT, "art", name + ".png")
    img.save(path)
    return sidecar(path, name, pieces)


def sheet(frames):
    """Pictures (name, picture) side by side on one sheet: it and its pieces."""
    out = Image.new("RGBA", (sum(f.width + 1 for _, f in frames), max(f.height for _, f in frames)), CLEAR)
    pieces, x = [], 0
    for name, f in frames:
        out.alpha_composite(f, (x, 0))
        pieces.append((name, x, 0, f.width, f.height))
        x += f.width + 1
    return out, pieces


def shade(c, by):
    return tuple(max(0, min(255, int(v * by))) for v in c[:3]) + (255,)


def panel(size, colour, lines=()):
    """A block of `colour`, lit from above, with darker `lines` on it."""
    w, h = size
    img = Image.new("RGBA", size, colour)
    d = ImageDraw.Draw(img)
    for a, b in lines:
        d.line([a, b], fill=shade(colour, 0.8))
    d.rectangle([0, 0, w - 1, h - 1], outline=shade(colour, 0.55))
    d.line([(1, 1), (w - 2, 1)], fill=shade(colour, 1.2))
    return img


def ball(size, colour, stripe=None):
    img = Image.new("RGBA", (size, size), CLEAR)
    d = ImageDraw.Draw(img)
    d.ellipse([0, 0, size - 1, size - 1], fill=colour, outline=shade(colour, 0.55))
    if stripe:
        d.line([(size // 2, 1), (size // 2, size - 2)], fill=stripe, width=2)
        d.line([(1, size // 2), (size - 2, size // 2)], fill=stripe, width=2)
    d.ellipse([size // 4, size // 5, size // 4 + size // 5, size // 5 + size // 5], fill=shade(colour, 1.35))
    return img


WOOD, IRON, STONE, RED = (164, 116, 70, 255), (112, 120, 136, 255), (126, 124, 132, 255), (206, 72, 62, 255)
SKIN, SHIRT, TROUSERS, HAIR = (240, 200, 164, 255), (66, 122, 170, 255), (62, 60, 84, 255), (104, 62, 38, 255)


def limb(long, thick, colour, end=None):
    """A limb pointing right, its last pixels `end`."""
    img = Image.new("RGBA", (long + thick, thick), CLEAR)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, long + thick - 1, thick - 1], radius=thick // 2, fill=colour)
    if end:
        d.rectangle([long, 0, long + thick - 1, thick - 1], fill=end)
    d.line([(1, thick - 1), (long + thick - 2, thick - 1)], fill=shade(colour, 0.75))
    return img


def person():
    """The hero's pictures and skeleton: each piece drawn pointing right, as
    its bone does."""
    body = Image.new("RGBA", (13, 9), CLEAR)
    d = ImageDraw.Draw(body)
    d.rounded_rectangle([0, 0, 12, 8], radius=3, fill=SHIRT)
    d.line([(2, 8), (11, 8)], fill=shade(SHIRT, 0.75))
    head = Image.new("RGBA", (10, 10), CLEAR)
    d = ImageDraw.Draw(head)
    d.ellipse([0, 0, 9, 9], fill=SKIN)
    d.pieslice([0, 0, 9, 9], 185, 395, fill=HAIR)
    d.rectangle([3, 7, 5, 8], fill=(40, 30, 40, 255))
    img, pieces = sheet([
        ("Body", body), ("Head", head),
        ("Arm", limb(5, 4, SHIRT)), ("Hand", limb(5, 3, SKIN)),
        ("Leg", limb(5, 5, TROUSERS)), ("Foot", limb(5, 4, TROUSERS, (90, 58, 40, 255))),
    ])
    picture = save(img, "hero", pieces)
    out = ["format = 1"]

    def bone(name, parent, joint, length, turn, piece, pin, bends=None):
        out.extend(["", "[[bone]]", 'name = "%s"' % name])
        if parent:
            out.append('parent = "%s"' % parent)
        out.extend(["joint = [%s, %s]" % joint, "length = %s" % length, "turn = %s" % turn,
                    'picture = "%s"' % picture, 'piece = "%s"' % piece, "pin = [%s, %s]" % pin])
        if bends:
            out.append("bends = [%s, %s]" % bends)

    bone("ArmBack", "Body", (10.0, 0.0), 6.0, 180.0, "Arm", (2.0, 2.0), (-120.0, 120.0))
    bone("HandBack", "ArmBack", (6.0, 0.0), 6.0, 10.0, "Hand", (1.0, 1.5), (0.0, 130.0))
    bone("LegBack", None, (0.0, 12.0), 6.0, -90.0, "Leg", (2.0, 2.5), (-60.0, 100.0))
    bone("FootBack", "LegBack", (6.0, 0.0), 6.0, 0.0, "Foot", (1.0, 2.0), (-120.0, 0.0))
    bone("LegFront", None, (0.0, 12.0), 6.0, -90.0, "Leg", (2.0, 2.5), (-60.0, 100.0))
    bone("FootFront", "LegFront", (6.0, 0.0), 6.0, 0.0, "Foot", (1.0, 2.0), (-120.0, 0.0))
    bone("Body", None, (0.0, 11.0), 11.0, 90.0, "Body", (1.0, 4.5))
    bone("Head", "Body", (11.0, 0.0), 8.0, 0.0, "Head", (0.0, 5.0), (-40.0, 40.0))
    bone("ArmFront", "Body", (10.0, 0.0), 6.0, 180.0, "Arm", (2.0, 2.0), (-120.0, 120.0))
    bone("HandFront", "ArmFront", (6.0, 0.0), 6.0, 10.0, "Hand", (1.0, 1.5), (0.0, 130.0))
    order = ["ArmBack", "HandBack", "LegBack", "FootBack", "LegFront", "FootFront", "Body", "Head", "ArmFront", "HandFront"]
    rest = dict(zip(order, (180, 10, -90, 0, -90, 0, 90, 0, 180, 10)))

    def clip(name, length, poses, loop=True):
        out.extend(["", "[[clip]]", 'name = "%s"' % name, "length = %s" % length, "loop = %s" % str(loop).lower()])
        for at, turns in poses:
            turns = {**rest, **turns}
            told = ", ".join("%s = %.1f" % (k, turns[k]) for k in order)
            out.extend(["", "[[clip.pose]]", "at = %s" % at, "turns = { %s }" % told])

    clip("Idle", 1.6, [(0.0, {}), (0.8, {"Body": 88, "ArmBack": 186, "ArmFront": 176, "Head": 2})])

    def stride(a, b):
        """Mid-run: the front leg `a` round of its cycle, the back `b`."""
        def leg(t):
            return -90 + 42 * math.cos(t), -8 - 62 * max(0.0, math.sin(t))
        (lf, ff), (lb, fb) = leg(a), leg(b)
        return {"Body": 82, "LegFront": lf, "FootFront": ff, "LegBack": lb, "FootBack": fb,
                "ArmFront": 180 + 38 * math.cos(b), "HandFront": 55, "ArmBack": 180 + 38 * math.cos(a), "HandBack": 55}

    turns = [2 * math.pi * n / 8 for n in range(8)]
    clip("Run", 0.56, [(round(0.07 * n, 2), stride(-t, -t + math.pi)) for n, t in enumerate(turns)])
    clip("Jump", 0.5, [(0.0, {"LegFront": -50, "FootFront": -70, "LegBack": -110, "FootBack": -30, "ArmFront": 250, "ArmBack": 120, "HandFront": 30, "HandBack": 30})])
    clip("Hold", 1.0, [(0.0, {"ArmFront": 20, "HandFront": 20, "ArmBack": -10, "HandBack": 10})])
    return text_file("art", "Hero.cskeleton", "\n".join(out) + "\n")


def tiles():
    """The ground's tiles, their sheet and their map file: bricks break, and
    slopes are solid as they look."""
    grass, dirt, stone = (104, 164, 82, 255), (122, 88, 62, 255), (110, 108, 120, 255)
    rng = random.Random(4)

    def speckled(colour, marks=6):
        img = Image.new("RGBA", (16, 16), colour)
        d = ImageDraw.Draw(img)
        for _ in range(marks):
            x, y = rng.randrange(1, 14), rng.randrange(5, 15)
            d.line([(x, y), (x + rng.randrange(3), y)], fill=shade(colour, 0.85))
        return img

    def topped(points=None):
        img = speckled(dirt)
        d = ImageDraw.Draw(img)
        if not points:
            d.rectangle([0, 0, 15, 3], fill=grass)
            d.line([(0, 0), (15, 0)], fill=shade(grass, 1.2))
            return img
        out = Image.new("RGBA", (16, 16), CLEAR)
        mask = Image.new("L", (16, 16), 0)
        ImageDraw.Draw(mask).polygon(points, fill=255)
        out.paste(img, (0, 0), mask)
        px = out.load()
        for x in range(16):
            ys = [y for y in range(16) if px[x, y][3]]
            for n, y in enumerate(ys[:4]):
                px[x, y] = shade(grass, 1.2) if n == 0 else grass
        return out

    brick = Image.new("RGBA", (16, 16), (176, 92, 70, 255))
    d = ImageDraw.Draw(brick)
    for y in (0, 8):
        d.line([(0, y + 7), (15, y + 7)], fill=(206, 180, 160, 255))
        d.line([((y // 8) * 8 + 4, y), ((y // 8) * 8 + 4, y + 7)], fill=(206, 180, 160, 255))
    slab = panel((16, 16), stone, [((0, 8), (15, 8))])
    down = [[(0, 0), (16, 8), (16, 16), (0, 16)], [(0, 8), (16, 16), (0, 16)]]
    img, pieces = sheet([("Grass", topped()), ("Dirt", speckled(dirt)), ("Stone", slab), ("Brick", brick),
                         ("Down1", topped(down[0])), ("Down2", topped(down[1]))])
    picture = save(img, "ground", pieces)

    def setting(name, *more):
        return ["", "[[setting]]", 'name = "%s"' % name, 'picture = ""', "at = [0, 0]", *more]

    out = ["format = 9", 'picture = "%s"' % picture, "by_hand = true"]
    out += setting("Grass", 'material = "Earth"') + setting("Dirt", 'material = "Earth"')
    out += setting("Stone", 'material = "Stone"')
    out += setting("Brick", "strength = 9.0", 'material = "Stone"')
    for n, points in enumerate(down):
        shape = ", ".join("[%s.0, %s.0]" % p for p in points)
        out += setting("Down%d" % (n + 1), 'material = "Earth"', "outline = [%s]" % shape)
    for name, x, y, w, h in pieces:
        out += ["", "[[piece]]", 'name = "%s"' % name, "x = %d" % x, "y = %d" % y, "w = %d" % w, "h = %d" % h]
    of = text_file("art", "Ground.csheet", "\n".join(out) + "\n")
    return text_file("art", "Ground.cmap", 'format = 2\ncell = [16, 16]\nsheet = ["%s"]\n' % of)


def pictures():
    """Every other picture, by name."""
    crate = panel((16, 16), WOOD, [((2, 2), (13, 13)), ((2, 13), (13, 2))])
    glass = panel((16, 16), (150, 206, 214, 255), [((3, 10), (10, 3)), ((6, 12), (12, 6))])
    bomb = ball(12, (58, 58, 72, 255))
    fan = panel((48, 10), IRON, [((8, 4), (40, 4))])
    flag = Image.new("RGBA", (3, 48), (210, 210, 220, 255))
    axe = Image.new("RGBA", (40, 80), CLEAR)
    d = ImageDraw.Draw(axe)
    d.rectangle([18, 0, 21, 66], fill=WOOD)
    d.pieslice([2, 40, 37, 79], 0, 180, fill=IRON, outline=shade(IRON, 0.6))
    d.line([(4, 59), (35, 59)], fill=shade(IRON, 1.3))
    sky = Image.new("RGBA", (480, 480))
    d = ImageDraw.Draw(sky)
    for y in range(480):
        t = min(1.0, y / 300)
        d.line([0, y, 479, y], fill=(int(120 + 110 * t), int(170 + 50 * t), int(222 - 10 * t), 255))
    hills = Image.new("RGBA", (480, 200), CLEAR)
    d = ImageDraw.Draw(hills)
    for x in range(480):
        turn = 2 * math.pi * x / 480
        top = 40 - 18 * math.sin(turn * 2) - 12 * math.sin(turn * 5 + 1)
        d.line([(x, top), (x, 199)], fill=(134, 176, 168, 255))
    made = {
        "crate": crate, "glass": glass, "bomb": bomb, "fan": fan, "pole": flag, "axe": axe, "sky": sky, "hills": hills,
        "ball": ball(16, RED, (240, 232, 220, 255)), "iron": panel((14, 14), IRON, [((3, 7), (10, 7))]),
        "plank": panel((16, 4), WOOD), "seesaw": panel((96, 5), WOOD), "wheel": ball(13, (92, 72, 58, 255), WOOD),
        "cart": panel((40, 10), RED, [((0, 5), (39, 5))]), "raft": panel((48, 7), WOOD, [((16, 0), (16, 6)), ((32, 0), (32, 6))]),
        "stand": panel((12, 14), STONE), "lift": panel((40, 5), IRON),
    }
    return {name: save(img, name) for name, img in made.items()}


def boom():
    """What a bomb is seen and felt by."""
    puff = text_file("effects", "Puff.ceffect", '''format = 1

[[emitter]]
name = "Puff"
on = true

[emitter.burst]
count = 40

[emitter.particle]
lifetime = [0.3, 0.9]
speed = [30.0, 160.0]
direction = 90.0
spread = 360.0
size = [2.0, 6.0]

[emitter.gravity]
pull = 20.0

[emitter.colour]

[[emitter.colour.stop]]
at = 0.0
colour = [1.0, 0.86, 0.5, 1.0]

[[emitter.colour.stop]]
at = 1.0
colour = [0.4, 0.36, 0.38, 0.0]

[emitter.look]
shape = "dot"
blend = "normal"
''')
    text_file("moments", "Boom.cmoment", '''format = 1
strength = 1.0
far = 40.0

[[part]]
at = 0.0
lasts = 0.3
does = "shake"
strength = 0.3

[[part]]
at = 0.0
lasts = 0.0
does = "effect"
effect = "%s"
''' % puff)


PROJECT = '''format = 1
name = "Yard"
main = "level.clevel"
tags = ["Player", "Loose", "Axe"]

[game]
movement = "full"
resolution = [400, 225]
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
name = "Grab"
kind = "button"
inputs = ["E"]

[[actions]]
name = "Flop"
kind = "button"
inputs = ["Q"]

[[actions]]
name = "Drag"
kind = "button"
inputs = ["Mouse Left"]
'''


def materials():
    """The project's materials, and what they weigh."""
    out = []
    for name, grip, bounce, rolls, heavy in (
            ("Earth", 0.7, 0.0, 0.03, 2.0), ("Glass", 0.4, 0.05, 0.01, 1.2), ("Metal", 0.4, 0.1, 0.01, 4.0),
            ("Rubber", 1.0, 0.75, 0.01, 0.6), ("Stone", 0.7, 0.05, 0.02, 2.5), ("Wood", 0.55, 0.15, 0.02, 0.7)):
        out += ["", "[[material]]", 'name = "%s"' % name, "grip = %s" % grip, "bounce = %s" % bounce,
                "rolls = %s" % rolls, "heavy = %s" % heavy]
        if name == "Rubber":
            out.append("wins = true")
    return "\n".join(out) + "\n"


def level(pics, skeleton, ground):
    names = ["Grass", "Dirt", "Stone", "Brick", "Down1", "Down2"]
    cells = {}

    def fill(x0, x1, y0, y1, tile):
        for x in range(x0, x1):
            for y in range(y0, y1):
                cells[(x, y)] = names.index(tile)

    def land(x0, x1, top):
        fill(x0, x1, -10, top, "Dirt")
        fill(x0, x1, top - 1, top, "Grass")

    fill(-20, -2, -10, 10, "Stone")
    land(-2, 27, 0)
    fill(27, 37, -10, -5, "Stone")               # the pool's floor
    land(37, 48, 0)
    land(48, 56, 5)                             # the hill
    for n in range(5):                          # and its slope, down to the wall
        x, y = 56 + 2 * n, 4 - n
        fill(x, x + 2, -10, y, "Dirt")
        cells[(x, y)], cells[(x + 1, y)] = names.index("Down1"), names.index("Down2")
    land(66, 109, 0)
    fill(77, 79, 0, 4, "Brick")                 # a wall to break
    fill(76, 80, 4, 5, "Brick")
    fill(109, 127, -10, 10, "Stone")

    out = ["format = 2", 'categories = ["Land", "Hero", "Toys"]', ""]
    numbers = {}

    def e(name, at, *body, category="Toys", turn=0.0, tall=0.0):
        """An entity; `at` is where its middle is, for a picture `tall` units
        high: pictures stand on their entity's place, so what it's shaped by
        and joined at is told from its feet."""
        up = tall / 2
        at = (at[0] + math.sin(turn) * up, at[1] - math.cos(turn) * up)
        body = [re.sub(r"@\[([-\d.]+), ([-\d.]+)\]", lambda m: "[%s, %s]" % (m[1], round(float(m[2]) + up, 4)), b) for b in body]
        numbers[name] = len(numbers)
        out.extend(["[[entity]]", 'name = "%s"' % name, 'category = "%s"' % category,
                    "position = [%s, %s]" % (1.0 * round(at[0], 4), 1.0 * round(at[1], 4))])
        if turn:
            out.append("rotation = %s" % turn)
        out.extend(body)
        out.append("")

    def look(name, layer=None):
        return 'look = { picture = "%s" }' % pics[name]

    def box(w, h, of=None):
        return "\n".join(["[entity.collider]", "size = [%s, %s]" % (w, h), "offset = @[0.0, 0.0]", "turns = true"]
                         + (['surface = { material = "%s" }' % of] if of else []))

    def disc(r, of=None):
        return "\n".join(["[entity.collider]", "radius = %s" % r, "offset = @[0.0, 0.0]", "turns = true"]
                         + (['surface = { material = "%s" }' % of] if of else []))

    def body(*more):
        return "\n".join(["[entity.body]", *more])

    def joint(is_, *more, at="@[0.0, 0.0]"):
        more = ("at = " + at, *more)
        return "\n".join(["[entity.joint]", 'is = "%s"' % is_, *more])

    def code(module, values=""):
        return '[[entity.code]]\nmodule = "%s"' % module + ("\nvalues = { %s }" % values if values else "")

    def joined(name):
        return "joined_to = %d" % numbers[name]

    LOOSE = 'tags = ["Loose"]'
    e("Sky", (0, -15), look("sky"), "[entity.parallax]\nscroll = [0.0, 0.0]\nrepeat_across = true", category="Land")
    e("Hills", (0, -9), look("hills"), "[entity.parallax]\nscroll = [0.2, 0.1]\nrepeat_across = true", category="Land")
    e("Ground", (0, 0), "[entity.tiles]", 'file = "%s"' % ground, "names = [%s]" % ", ".join('"%s"' % n for n in names),
      "cells = %s" % [[x, y, n] for (x, y), n in sorted(cells.items())], "[entity.collider]\ntiles = true", category="Land")

    def grass(n, x, y):
        e("Grass%d" % n, (x, y), "[entity.strand]", "grows = true", "long = %s" % (0.5 + (n * 7 % 5) * 0.08), "count = 7", "across = 1.0",
          "thick = [0.12, 0.03]", "colour = [0.25, 0.46, 0.24, 1.0]", "tip = [0.52, 0.76, 0.36, 1.0]", "stiff = 0.3", "sways = 0.4", category="Land")

    spots = [(x, 0) for x in (-1.5, -0.5, 0.5, 3.5, 4.5, 12.5, 13.5, 14.5, 23.5, 24.5, 37.5, 46.5, 67.5, 68.5, 73.5, 74.5, 84.5, 85.5, 95.5, 99.5, 100.5)]
    for n, (x, y) in enumerate(spots + [(48.5, 5), (54.5, 5), (55.5, 5)]):
        grass(n + 1, x, y)

    e("Hero", (1, 0), 'tags = ["Player"]', '[entity.skeleton]\nfile = "%s"\nclip = "Idle"' % skeleton,
      "[entity.collider]\nsize = [0.7, 1.7]\noffset = [0.0, 0.85]",
      '[entity.character]\nrun_speed = 7.0\nspeed_up = 0.1\nslow_down = 0.08\njump_height = 3.0\ntime_up = 0.35\nlower_jump = true\ngrace = 0.1\nearly_press = 0.1\nfastest_fall = 22.0\npushes = 5.0\nmoves = "Move"\njump = "Jump"',
      code("Hero"), category="Hero")
    e("Camera", (6, 4), "[entity.camera]\nactive = true\nfollows = %d\ndead_zone = [2.0, 1.5]\nsmoothing = 0.15\noffset = [0.0, -2.5]" % numbers["Hero"],
      code("Mouse"), category="Hero")

    def sign(name, x, words, y=0.0):
        e(name, (x, y + 5.5), '[entity.text]\nwords = "%s"\nsize = 10.0\ncolour = [0.16, 0.2, 0.3, 1.0]' % words, category="Land")

    sign("Sign1", 5, "E: pick up, and throw. The mouse drags things.")
    n = 0
    for row in range(3):                        # a pyramid of crates
        for i in range(3 - row):
            n += 1
            e("Crate%d" % n, (7 + i * 1.05 + row * 0.525, 0.5 + row * 1.0), LOOSE, look("crate"), box(1.0, 1.0, "Wood"), body())
    e("Ball1", (11.5, 0.5), LOOSE, look("ball"), disc(0.5, "Rubber"), body(), tall=1.0)

    e("Stand", (19, 0.4), look("stand"), box(0.75, 0.85), category="Land", tall=0.875)
    e("Seesaw", (19, 1.0), look("seesaw"), box(6.0, 0.3, "Wood"), body("weight = 2.0"), joint("pin", "limits = [-16.0, 16.0]"), tall=0.3125)
    e("Iron1", (16.8, 1.8), LOOSE, look("iron"), box(0.87, 0.87, "Metal"), body(), tall=0.875)

    sign("Sign2", 31, "Things float, and so do you.")
    e("Pool", (32, -3.2), "[entity.zone]\nsize = [10.0, 3.6]\noffset = [0.0, 0.0]\n[entity.zone.area]\ndoes = \"water\"\nway = [0.0, 0.0]\nstrength = 3.0\nheavy = 1.5\n[entity.zone.area.drawn]\nwaves = 0.05", category="Land")
    last = None
    planks = 10
    for i in range(planks):                     # the hanging bridge
        a, b = i / planks * 2 - 1, (i + 1) / planks * 2 - 1
        ya, yb = (a * a - 1) * 0.5, (b * b - 1) * 0.5
        more = [joined(last)] if last else []
        e("Plank%d" % (i + 1), (32 + (a + b) / 2 * 5, -0.1 + (ya + yb) / 2), *more, look("plank"), box(1.0, 0.25, "Wood"), body("weight = 1.5"),
          joint("pin", at="@[-0.5, 0.0]"), turn=round(math.atan2(yb - ya, 1.0), 4), tall=0.25)
        last = "Plank%d" % (i + 1)
    e("BridgeEnd", (0, 0), "parent = %d" % numbers[last], joint("pin", at="[0.5, 0.125]"))
    e("Raft", (29.5, -1.2), look("raft"), box(3.0, 0.44, "Wood"), body(), tall=0.4375)
    e("Afloat", (34.5, -1.0), LOOSE, look("crate"), box(1.0, 1.0, "Wood"), body(), tall=1.0)

    sign("Sign3", 42, "Step into the wind.", 3.0)
    e("Fan", (45, 0.3), look("fan"), box(3.0, 0.62, "Metal"), category="Land", tall=0.625)
    e("Wind", (45, 5.0), "[entity.zone]\nsize = [3.0, 9.0]\noffset = [0.0, 0.0]\n[entity.zone.area]\ndoes = \"wind\"\nway = [0.0, 13.0]\nstrength = 7.0\nvaries = 0.1", category="Land")
    e("Ball2", (45, 4.0), LOOSE, look("ball"), disc(0.5, "Rubber"), body("weight = 0.4"), tall=1.0)
    e("Pole", (40, 1.5), look("pole"), category="Land", tall=3.0)
    e("Flag", (40.1, 2.9), "[entity.strand]\nlong = 1.8\nthick = [0.8, 0.8]\ncolour = [0.8, 0.24, 0.22, 1.0]\ntip = [0.62, 0.14, 0.18, 1.0]\ncatches = 2.0", category="Land")
    e("Breeze", (41, 2.5), "[entity.zone]\nsize = [6.0, 5.0]\noffset = [0.0, 0.0]\n[entity.zone.area]\ndoes = \"wind\"\nway = [5.0, 0.5]\nstrength = 0.2\nvaries = 0.5", category="Land")

    sign("Sign4", 52, "Take a bomb, and give the cart a push.", 5.0)
    e("Cart", (54, 5.85), look("cart"), box(2.5, 0.62, "Wood"), body("weight = 3.0"), tall=0.625)
    for name, x in (("BackWheel", -0.8), ("FrontWheel", 0.8)):
        e(name, (54 + x, 5.42), joined("Cart"), look("wheel"), disc(0.4, "Wood"), body("weight = 0.5"), joint("wheel", "way = 90.0", "springs = [8.0, 0.7]"), tall=0.8125)

    sign("Sign5", 73, "Bombs go off when they're thrown.")
    for n, x in enumerate((49.2, 50.1, 51.0)):
        e("Bomb%d" % (n + 1), (x, 5.4), LOOSE, look("bomb"), disc(0.38, "Metal"), body("weight = 0.8"), code("Bomb"), tall=0.75)
    for n, y in enumerate((0.5, 1.5, 2.5)):
        e("Glass%d" % (n + 1), (83, y), LOOSE, look("glass"), box(1.0, 1.0, "Glass"), body(), "[entity.breaks]\nbits = 9\nhard = 7.0", tall=1.0)

    sign("Sign6", 90, "Mind the axe. Q flops down.")
    e("Beam", (90, 6.1), look("lift"), box(2.5, 0.3, "Metal"), category="Land", tall=0.3125)
    e("Axe", (90, 0.9), 'tags = ["Axe"]', look("axe"), "[entity.collider]\noutline = [[-1.05, 1.3], [-0.6, 0.3], [0.0, 0.0], [0.6, 0.3], [1.05, 1.3]]\nturns = true",
      body("weight = 12.0", "gravity = 0.0"), joint("pin", "motor = [0.0, 5000.0]", at="[0.0, 5.0]"), code("Axe", "swing = 65.0, seconds = 2.4"))

    e("Lift", (97, 0.15), look("lift"), box(2.5, 0.3, "Metal"), body("weight = 4.0"), joint("slider", "way = 90.0", "limits = [0.0, 5.0]", "motor = [2.0, 2000.0]"),
      code("Lift", "height = 5.0"), tall=0.3125)
    last = None
    for i in range(6):                          # a lamp on a chain
        more = [joined(last)] if last else []
        e("Link%d" % (i + 1), (102, 7.75 - 0.5 * i), *more, look("plank"), box(0.5, 0.14, "Metal"), body("weight = 0.6"), joint("pin", at="@[-0.25, 0.0]"), turn=round(-math.pi / 2, 4), tall=0.25)
        last = "Link%d" % (i + 1)
    e("Weight", (102, 4.5), joined(last), LOOSE, look("iron"), box(0.87, 0.87, "Metal"), body(), joint("pin", at="@[0.0, 0.5]"), tall=0.875)
    e("GoalPole", (106, 1.5), look("pole"), "[entity.zone]\nsize = [1.0, 4.0]\noffset = [0.0, 0.0]", code("Goal"), category="Land", tall=3.0)
    e("GoalFlag", (106.1, 2.9), "[entity.strand]\nlong = 1.6\nthick = [0.8, 0.8]\ncolour = [0.3, 0.6, 0.86, 1.0]\ntip = [0.2, 0.42, 0.74, 1.0]\ncatches = 2.0", category="Land")
    e("GoalBreeze", (107, 2.5), "[entity.zone]\nsize = [4.0, 5.0]\noffset = [0.0, 0.0]\n[entity.zone.area]\ndoes = \"wind\"\nway = [5.0, 0.5]\nstrength = 0.2\nvaries = 0.5", category="Land")
    text_file("", "level.clevel", "\n".join(out))


def main():
    open(os.path.join(ROOT, "Yard.cge"), "w").write(PROJECT + materials())
    boom()
    level(pictures(), person(), tiles())


if __name__ == "__main__":
    main()
