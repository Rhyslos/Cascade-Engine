"""Makes the sample farm's pictures, sprite sheet, tile map, clips, screens,
project file and level.

Run from the sample's folder: `python3 tools/make.py`. Game code (`code/`)
and the play-through (`playthrough.txt`) are written by hand; everything
this makes can be made again at any time.
"""
import hashlib, os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CELL = 16
GRASS, SPECK = (112, 172, 88, 255), (94, 152, 74, 255)
SOIL, FURROW = (140, 98, 64, 255), (116, 78, 50, 255)
WOOD, DARK_WOOD = (164, 116, 72, 255), (126, 84, 52, 255)


def pid(name):
    return hashlib.sha1(("sample-farm/" + name).encode()).hexdigest()[:16]


def write(name, text):
    """Writes a file and its ID beside it; the ID."""
    path = os.path.join(ROOT, name)
    if text is not None:
        open(path, "w").write(text)
    digest = hashlib.sha256(open(path, "rb").read()).hexdigest()
    open(path + ".cmeta", "w").write('id = "%s"\nhash = "%s"\n' % (pid(name), digest))
    return pid(name)


def write_picture(name, img, pieces=()):
    img.save(os.path.join(ROOT, name))
    made = write(name, None)
    with open(os.path.join(ROOT, name + ".cmeta"), "a") as f:
        f.write(piece_text(pieces))
    return made


def piece_text(pieces):
    return "".join('\n[[piece]]\nname = "%s"\nx = %d\ny = %d\nw = %d\nh = %d\n' % p for p in pieces)


def picture(w=CELL, h=CELL, back=(0, 0, 0, 0)):
    img = Image.new("RGBA", (w, h), back)
    return img, ImageDraw.Draw(img)


def grass(flowers=False):
    img, d = picture(back=GRASS)
    d.point([(3, 4), (11, 9), (6, 13), (13, 2)], fill=SPECK)
    if flowers:
        for x, y in [(4, 9), (10, 4), (12, 12)]:
            d.point([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)], fill=(250, 246, 230, 255))
            d.point((x, y), fill=(240, 190, 70, 255))
    return img


def path():
    img, d = picture(back=(204, 178, 130, 255))
    d.point([(4, 6), (10, 11), (13, 3)], fill=(182, 154, 108, 255))
    return img


def soil(wet=False):
    dim = 0.72 if wet else 1.0
    shade = lambda c: tuple(int(v * dim) for v in c[:3]) + (255,)
    img, d = picture(back=shade(SOIL))
    for y in (2, 7, 12):
        d.rectangle([0, y, 15, y + 1], fill=shade(FURROW))
    return img


def fence():
    """A rail from the left to the right: turned for the sides."""
    img, d = picture()
    d.rectangle([0, 6, 15, 9], fill=WOOD)
    d.rectangle([0, 9, 15, 9], fill=DARK_WOOD)
    d.rectangle([6, 4, 9, 11], fill=DARK_WOOD)
    return img


def corner():
    """A rail from the right round to the foot: turned for each corner."""
    img, d = picture()
    d.rectangle([6, 6, 15, 9], fill=WOOD)
    d.rectangle([6, 6, 9, 15], fill=WOOD)
    d.rectangle([4, 4, 11, 11], fill=DARK_WOOD)
    return img


def tree():
    img, d = picture(16, 32)
    d.rectangle([6, 20, 9, 31], fill=DARK_WOOD)
    d.ellipse([0, 0, 15, 23], fill=(58, 118, 66, 255))
    d.ellipse([2, 1, 11, 13], fill=(78, 144, 80, 255))
    return img


def house():
    img, d = picture(48, 48)
    d.rectangle([2, 22, 45, 47], fill=(226, 204, 170, 255))
    d.polygon([(0, 24), (8, 2), (39, 2), (47, 24)], fill=(178, 82, 66, 255))
    d.line([(4, 13), (43, 13)], fill=(152, 66, 54, 255), width=2)
    d.rectangle([19, 30, 28, 47], fill=DARK_WOOD)
    d.point((26, 39), fill=(240, 200, 90, 255))
    for x in (7, 34):
        d.rectangle([x, 30, x + 7, 37], fill=(150, 200, 220, 255))
    return img


def crop(stage):
    img, d = picture()
    leaf, light = (62, 132, 60, 255), (104, 176, 84, 255)
    if stage == 0:
        for x in (4, 8, 12):
            d.point([(x, 9), (x, 10)], fill=(236, 214, 150, 255))
    elif stage == 1:
        d.line([8, 13, 8, 9], fill=leaf)
        d.line([8, 9, 6, 7], fill=light)
        d.line([8, 9, 10, 7], fill=light)
    else:
        for x0, x1 in ((3, 5), (6, 7), (9, 9), (12, 11)):
            d.line([8, 11, x0, 3 if stage == 3 else 5], fill=leaf, width=2)
            d.line([8, 10, x1, 4 if stage == 3 else 6], fill=light)
        if stage == 3:
            d.ellipse([4, 8, 11, 14], fill=(244, 236, 240, 255))
            d.ellipse([4, 8, 11, 11], fill=(196, 96, 160, 255))
    return img


def farmer(way, step=0):
    """The farmer, 16 by 24, facing `way`, a foot up on steps 1 and 3."""
    img, d = picture(16, 24)
    skin, straw, shirt, legs = (238, 196, 160, 255), (232, 200, 110, 255), (196, 84, 74, 255), (70, 88, 140, 255)
    d.rectangle([5, 4, 10, 9], fill=skin)
    d.rectangle([4, 2, 11, 4], fill=straw)
    d.rectangle([3, 4, 12, 5], fill=straw)
    if way == "Down":
        d.point([(6, 7), (9, 7)], fill=(40, 30, 30, 255))
    elif way == "Right":
        d.point((9, 7), fill=(40, 30, 30, 255))
    else:
        d.rectangle([5, 5, 10, 8], fill=(120, 72, 40, 255))
    d.rectangle([4, 10, 11, 16], fill=shirt)
    left, right = {1: (21, 23), 3: (23, 21)}.get(step, (23, 23))
    if way == "Right" and step in (1, 3):
        d.rectangle([4, 17, 6, 22], fill=legs)
        d.rectangle([9, 17, 11, 22], fill=legs)
    else:
        d.rectangle([5, 17, 7, left], fill=legs)
        d.rectangle([8, 17, 10, right], fill=legs)
    return img


def marker():
    img, d = picture()
    for x, y, dx, dy in [(0, 0, 1, 1), (15, 0, -1, 1), (0, 15, 1, -1), (15, 15, -1, -1)]:
        d.line([x, y, x + 4 * dx, y], fill=(255, 255, 255, 220))
        d.line([x, y, x, y + 4 * dy], fill=(255, 255, 255, 220))
    return img


def packed(pictures):
    """The pictures side by side, and where each is."""
    img = Image.new("RGBA", (sum(p.width + 1 for _, p in pictures), max(p.height for _, p in pictures)), (0, 0, 0, 0))
    pieces, x = [], 0
    for name, p in pictures:
        img.alpha_composite(p, (x, 0))
        pieces.append((name, x, 0, p.width, p.height))
        x += p.width + 1
    return img, pieces


# How each tile behaves, where it isn't plainly solid.
def setting(name, **says):
    lines = ["", "[[setting]]", 'name = "%s"' % name, 'picture = ""', "at = [0, 0]"]
    for key, value in says.items():
        shown = {True: "true", False: "false"}.get(value, value) if isinstance(value, bool) else value
        lines.append("%s = %s" % (key, shown))
    return "\n".join(lines) + "\n"


CROPS = ["TurnipSeeds", "TurnipSprout", "TurnipLeaves", "TurnipRipe"]


def tiles():
    img, pieces = packed(
        [("Grass", grass()), ("Flowers", grass(True)), ("Path", path()), ("Soil", soil()), ("WetSoil", soil(True)),
         ("Fence", fence()), ("FenceCorner", corner()), ("Tree", tree()), ("House", house())]
        + [(name, crop(n)) for n, name in enumerate(CROPS)])
    of = write_picture("art/farm.png", img)
    text = 'format = 8\npicture = "%s"\nby_hand = true\n' % of
    text += setting("Grass", solid=False, tag='"Farmable"', random='[{ tile = "Flowers", weight = 1 }]', weight=12)
    text += setting("Flowers", solid=False, tag='"Farmable"')
    for name in ("Path", "Soil", "WetSoil"):
        text += setting(name, solid=False)
    text += setting("Tree", stands=1) + setting("House", stands=1)
    for n, name in enumerate(CROPS):
        text += setting(name, solid=False, stands=1 if n > 1 else 0)
    for name, kind in (("Tilled", "yes-no"), ("Watered", "yes-no"), ("Days", "number"), ("Crop", "words")):
        text += '\n[[value]]\nname = "%s"\nkind = "%s"\n' % (name, kind)
    sheet = write("art/Farm.csheet", text + piece_text(pieces))
    return write("art/Farm.cmap", 'format = 2\ncell = [16, 16]\nsheet = ["%s"]\n' % sheet)


def clips():
    ways = ["Down", "Right", "Up"]
    img, pieces = packed([("%s%d" % (way, n), farmer(way, n)) for way in ways for n in range(4)])
    of = write_picture("art/farmer.png", img, pieces)
    text = 'format = 1\npicture = "%s"\n' % of
    for name, fps, frames in (("Stand", 1, [0]), ("Walk", 8, [0, 1, 2, 3])):
        text += '\n[[clip]]\nname = "%s"\nfps = %.1f\nloop = true\n' % (name, fps)
        for way in ways:
            text += '\n[[clip.direction]]\nfacing = "%s"\nframes = [%s]\n' % (way, ", ".join('"%s%d"' % (way, n) for n in frames))
    return of, write("art/farmer.cclips", text)


WHITE = "[1.0, 1.0, 1.0, 1.0]"
INK = "[0.12, 0.09, 0.08, 0.85]"


def part(name, kind, pin, offset, size, parent=None, **says):
    lines = ["", "[[element]]", 'name = "%s"' % name]
    if parent:
        lines.append('parent = "%s"' % parent)
    lines += ['pin = "%s"' % pin, "offset = [%.1f, %.1f]" % offset, "size = [%.1f, %.1f]" % size, 'kind = "%s"' % kind]
    lines += ["%s = %s" % item for item in says.items()]
    return "\n".join(lines) + "\n"


def panel(name, pin, offset, size, parent=None, **says):
    return part(name, "panel", pin, offset, size, parent, fill=INK, edge="[0.0, 0.0, 0.0, 0.0]", edge_width=0.0, corners=3.0, **says)


def words(name, pin, offset, size, text, parent=None, tall=9.0, **says):
    return part(name, "text", pin, offset, size, parent, words='"%s"' % text, text_size=tall, colour=WHITE, **says)


def screens():
    write("screens/Hud.cscreen", "format = 1\n"
          + panel("Clock", "top-left", (4, 4), (78, 16))
          + words("Time", "top-left", (6, 2), (68, 10), "Day 1", "Clock")
          + panel("Bag", "bottom-left", (4, 4), (180, 16))
          + words("Holding", "top-left", (6, 2), (168, 10), "Hoe", "Bag")
          + words("Keys", "top-right", (6, 6), (150, 8), "E use   Q swap   M saves", tall=7.0))
    write("screens/Saves.cscreen", "format = 1\n"
          + panel("Box", "middle", (0, 0), (220, 160))
          + words("Title", "top-left", (10, 6), (120, 10), "Load a morning", "Box", tall=11.0)
          + words("None", "middle", (0, 0), (120, 10), "Sleep first: each morning is saved.", "Box", hidden="true")
          + part("Mornings", "list", "top-left", (10, 24), (200, 126), "Box", gap=4.0, across="false")
          + part("Picture", "picture", "top-left", (0, 0), (64, 36), "Mornings", picture='""')
          + part("Load", "button", "top-left", (68, 8), (128, 20), "Mornings", words='"{item}"', text_size=8.0, colour=WHITE,
                 fill="[0.35, 0.5, 0.3, 1.0]", pointed="[0.45, 0.62, 0.38, 1.0]", corners=3.0, heard='"MorningPicked"'))
    write("screens/Night.cscreen", "format = 1\n"
          + part("Dark", "panel", "middle", (0, 0), (340, 200), fill="[0.02, 0.02, 0.06, 1.0]", edge="[0.0, 0.0, 0.0, 0.0]",
                 edge_width=0.0, corners=0.0))


def project():
    open(os.path.join(ROOT, "Farm.cge"), "w").write('''format = 1
name = "Farm"
main = "level.clevel"
tags = ["Player", "Farmable", "Crops", "Marker"]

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
name = "Use"
kind = "button"
inputs = ["E", "Space"]

[[actions]]
name = "Swap"
kind = "button"
inputs = ["Q"]

[[actions]]
name = "Saves"
kind = "button"
inputs = ["M"]

[[actions]]
name = "LoadLast"
kind = "button"
inputs = ["L"]
''')


# The farm's cells, each way.
WEST, EAST, SOUTH, NORTH = -6, 15, -8, 7
HOUSE = (-4, 2)
TREES = [(-5, -5), (1, 4), (4, 5), (9, 4), (12, -6), (13, 1), (-3, -7)]


def painted(map_id, cells, code=()):
    """A tile map's lines: `cells` by place, each its tile and its turn."""
    looks = sorted(set(cells.values()))
    lines = ["[entity.tiles]", 'file = "%s"' % map_id, "names = [%s]" % ", ".join('"%s"' % n for n, _ in looks)]
    if any(turn for _, turn in looks):
        lines.append("turns = %s" % [turn for _, turn in looks])
    lines.append("cells = %s" % [[x, y, looks.index(look)] for (x, y), look in sorted(cells.items())])
    return lines


def asset(cells, name, at, span):
    """An asset painted at `at`: its first cell is the picture, the rest hold their place."""
    for i in range(span[0]):
        for j in range(span[1]):
            cells[(at[0] + i, at[1] + j)] = (name if (i, j) == (0, 0) else "%s#%d_%d" % (name, i, j), 0)


def level(map_id, farmer_id, clips_id, marker_id):
    ground = {(x, y): ("Grass", 0) for x in range(WEST, EAST + 1) for y in range(SOUTH, NORTH + 1)}
    for x in range(-4, 2):
        for y in (0, 1):
            ground[(x, y)] = ("Path", 0)

    # One rail and one corner, turned to go all the way round.
    built = {}
    for x in range(WEST + 1, EAST):
        built[(x, NORTH)], built[(x, SOUTH)] = ("Fence", 0), ("Fence", 2)
    for y in range(SOUTH + 1, NORTH):
        built[(WEST, y)], built[(EAST, y)] = ("Fence", 3), ("Fence", 1)
    for turn, at in enumerate([(WEST, NORTH), (EAST, NORTH), (EAST, SOUTH), (WEST, SOUTH)]):
        built[at] = ("FenceCorner", turn)
    asset(built, "House", HOUSE, (3, 3))
    for at in TREES:
        asset(built, "Tree", at, (1, 2))

    out = ["format = 2", 'screens = ["Hud"]', 'categories = ["Land", "People"]', ""]
    names = []

    def entity(name, at, category, body):
        names.append(name)
        out.extend(["[[entity]]", 'name = "%s"' % name, 'category = "%s"' % category,
                    "position = [%.1f, %.1f]" % at] + body + [""])

    code = lambda module: ["[[entity.code]]", 'module = "%s"' % module]
    entity("Ground", (0, 0), "Land", painted(map_id, ground) + code("Field"))
    entity("Built", (0, 0), "Land", painted(map_id, built) + ["[entity.collider]", "tiles = true"])
    entity("Crops", (0, 0), "Land", ['tags = ["Crops"]', "[entity.tiles]", 'file = "%s"' % map_id])
    entity("Marker", (0, 0), "People", ['tags = ["Marker"]', 'look = { picture = "%s" }' % marker_id, "draw = { order = -1 }"])
    entity("Farmer", (-1.5, 1.0), "People", [
        'tags = ["Player"]',
        'look = { picture = "%s", clips = { file = "%s", clip = "Stand" } }' % (farmer_id, clips_id),
        "[entity.collider]", "size = [0.6, 0.4]", "offset = [0.0, 0.2]", "layers = [1]",
        "[entity.character]", "run_speed = 4.0", "speed_up = 0.05", "slow_down = 0.05", "jump_height = 3.0", "time_up = 0.35",
        "lower_jump = true", "grace = 0.1", "early_press = 0.1", "fastest_fall = 20.0", 'moves = "Move"', 'jump = ""',
        "top_down = true", "turns = true", 'walk_clip = "Walk"', 'stand_clip = "Stand"',
    ] + code("Farmer"))
    entity("Bed", (-2.5, 1.5), "People", ["[entity.zone]", "size = [1.0, 1.0]", "offset = [0.0, 0.0]", "layers = [1]"] + code("Bed"))
    entity("Day", (0, 0), "Land", code("Day"))
    entity("Camera", (-1.5, 1.0), "Land", ["[entity.camera]", "active = true", "follows = %d" % names.index("Farmer"),
                                         "dead_zone = [1.0, 1.0]", "smoothing = 0.1", "stay_inside = %d" % names.index("Ground")])
    write("level.clevel", "\n".join(out))


def main():
    for folder in ("art", "screens"):
        os.makedirs(os.path.join(ROOT, folder), exist_ok=True)
    map_id = tiles()
    farmer_id, clips_id = clips()
    marker_id = write_picture("art/marker.png", marker())
    screens()
    project()
    level(map_id, farmer_id, clips_id, marker_id)


if __name__ == "__main__":
    main()
