"""Makes the sample farm's pictures, sprite sheet, tile map, clips, tunes,
sounds, screens (but for Options.cscreen, made by the editor), project file, timetable, effects, saved entities and levels.

Run from the sample's folder: `python3 tools/make.py`, with Pillow, and
ffmpeg for the tunes. Game code (`code/`), the conversations (`talk/`) and
the play-through (`playthrough.txt`, from `tools/play.py`) aren't made here;
everything this makes can be made again at any time.
"""
import hashlib, math, os, struct, subprocess, tempfile, wave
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


def house(roof=(178, 82, 66, 255)):
    dark = tuple(int(v * 0.85) for v in roof[:3]) + (255,)
    img, d = picture(48, 48)
    d.rectangle([2, 22, 45, 47], fill=(226, 204, 170, 255))
    d.polygon([(0, 24), (8, 2), (39, 2), (47, 24)], fill=roof)
    d.line([(4, 13), (43, 13)], fill=dark, width=2)
    d.rectangle([19, 30, 28, 47], fill=DARK_WOOD)
    d.point((26, 39), fill=(240, 200, 90, 255))
    for x in (7, 34):
        d.rectangle([x, 30, x + 7, 37], fill=(150, 200, 220, 255))
    return img


def shop():
    img, d = picture(64, 48)
    d.rectangle([1, 12, 62, 47], fill=(214, 196, 176, 255))
    d.rectangle([0, 2, 63, 12], fill=(84, 110, 150, 255))
    for x in range(0, 64, 8):
        d.rectangle([x, 20, x + 7, 27], fill=(240, 236, 224, 255) if x % 16 else (196, 84, 74, 255))
    d.rectangle([24, 30, 39, 47], fill=DARK_WOOD)
    d.point((36, 39), fill=(240, 200, 90, 255))
    for x in (6, 46):
        d.rectangle([x, 30, x + 11, 40], fill=(150, 200, 220, 255))
    return img


def flower_bed():
    img, d = picture(back=(104, 74, 50, 255))
    for x, y, c in [(3, 4, (240, 120, 140, 255)), (10, 3, (250, 230, 120, 255)), (6, 10, (230, 230, 250, 255)), (13, 11, (240, 120, 140, 255))]:
        d.line([x, y, x, y + 4], fill=(62, 132, 60, 255))
        d.rectangle([x - 1, y - 1, x + 1, y + 1], fill=c)
    return img


def cobbles():
    img, d = picture(back=(176, 172, 166, 255))
    for x, y in [(0, 0), (8, 0), (4, 5), (12, 5), (0, 10), (8, 10)]:
        d.rectangle([x, y, x + 6, y + 3], outline=(150, 146, 142, 255))
    return img


def water():
    img, d = picture(back=(92, 150, 200, 255))
    d.line([2, 5, 7, 5], fill=(140, 190, 226, 255))
    d.line([9, 11, 13, 11], fill=(140, 190, 226, 255))
    return img


def boards():
    img, d = picture(back=(178, 134, 90, 255))
    for y in (3, 7, 11, 15):
        d.line([0, y, 15, y], fill=(150, 108, 70, 255))
    return img


def inside_wall():
    img, d = picture(back=(224, 210, 186, 255))
    d.rectangle([0, 12, 15, 15], fill=DARK_WOOD)
    return img


def side_wall():
    return picture(back=(224, 210, 186, 255))[0]


def counter():
    img, d = picture()
    d.rectangle([0, 0, 15, 8], fill=WOOD)
    d.rectangle([0, 9, 15, 15], fill=DARK_WOOD)
    return img


def shelf():
    img, d = picture(16, 32)
    d.rectangle([0, 0, 15, 31], fill=DARK_WOOD)
    for y in (3, 13, 23):
        d.rectangle([1, y, 14, y + 6], fill=(80, 54, 36, 255))
        for n, c in enumerate([(196, 96, 160, 255), (240, 200, 90, 255), (120, 176, 90, 255)]):
            d.rectangle([2 + n * 4, y + 2, 4 + n * 4, y + 6], fill=c)
    return img


def bench():
    img, d = picture()
    d.rectangle([0, 4, 15, 7], fill=WOOD)
    d.rectangle([0, 9, 15, 11], fill=WOOD)
    d.rectangle([1, 12, 2, 15], fill=DARK_WOOD)
    d.rectangle([13, 12, 14, 15], fill=DARK_WOOD)
    return img


def cave_floor():
    img, d = picture(back=(120, 108, 102, 255))
    d.point([(3, 4), (11, 9), (6, 13), (13, 2)], fill=(98, 88, 84, 255))
    return img


def rock(back=(92, 80, 88, 255), lump=(112, 100, 106, 255)):
    img, d = picture(back=back)
    for x0, y0, x1, y1 in [(1, 1, 7, 6), (9, 3, 14, 9), (3, 9, 10, 14)]:
        d.rectangle([x0, y0, x1, y1], fill=lump)
    return img


def ore():
    img = rock()
    ImageDraw.Draw(img).point([(4, 4), (5, 3), (11, 6), (12, 7), (6, 12), (8, 11)], fill=(120, 222, 232, 255))
    return img


def ladder(down):
    """A ladder: out of a hole in the floor, or up a shaft of daylight."""
    img, d = picture(back=(26, 20, 28, 255) if down else (196, 188, 160, 255))
    for x in (4, 10):
        d.rectangle([x, 0, x + 1, 15], fill=WOOD)
    for y in (2, 7, 12):
        d.rectangle([4, y, 11, y + 1], fill=WOOD)
    return img


def mouth():
    """The way into the mine: a dark arch in a heap of rock."""
    img, d = picture(48, 32)
    d.polygon([(0, 31), (4, 12), (14, 2), (33, 1), (44, 12), (47, 31)], fill=(92, 80, 88, 255))
    d.polygon([(6, 20), (12, 8), (30, 5), (38, 13), (30, 10), (14, 12)], fill=(120, 108, 112, 255))
    d.rectangle([17, 13, 30, 31], fill=(18, 14, 22, 255))
    d.rectangle([15, 12, 17, 31], fill=WOOD)
    d.rectangle([30, 12, 32, 31], fill=WOOD)
    d.rectangle([14, 10, 33, 12], fill=WOOD)
    return img


def gem():
    img, d = picture()
    d.polygon([(8, 3), (12, 7), (8, 13), (4, 7)], fill=(70, 170, 200, 255))
    d.polygon([(8, 3), (12, 7), (4, 7)], fill=(150, 236, 244, 255))
    return img


def slime(step):
    """Sitting flat (0), then up on its way (1)."""
    img, d = picture()
    d.ellipse([1, 6, 14, 17] if step == 0 else [3, 1, 12, 13], fill=(116, 190, 92, 255))
    d.rectangle([0, 16, 15, 16], fill=(0, 0, 0, 0))
    y = 10 if step == 0 else 6
    d.point([(5, y), (10, y)], fill=(30, 50, 30, 255))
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


SKIN = (238, 196, 160, 255)
STRAW, RED, BLUE = (232, 200, 110, 255), (196, 84, 74, 255), (70, 88, 140, 255)


def person(way, step=0, straw=STRAW, shirt=RED, legs=BLUE, hat=True):
    """Someone, 16 by 24, facing `way`, a foot up on steps 1 and 3."""
    img, d = picture(16, 24)
    d.rectangle([5, 4, 10, 9], fill=SKIN)
    d.rectangle([4, 2, 11, 4], fill=straw)
    if hat:
        d.rectangle([3, 4, 12, 5], fill=straw)
    if way == "Down":
        d.point([(6, 7), (9, 7)], fill=(40, 30, 30, 255))
    elif way == "Right":
        d.point((9, 7), fill=(40, 30, 30, 255))
    else:
        d.rectangle([5, 5, 10, 8], fill=(120, 72, 40, 255) if hat else straw)
    d.rectangle([4, 10, 11, 16], fill=shirt)
    left, right = {1: (21, 23), 3: (23, 21)}.get(step, (23, 23))
    if way == "Right" and step in (1, 3):
        d.rectangle([4, 17, 6, 22], fill=legs)
        d.rectangle([9, 17, 11, 22], fill=legs)
    else:
        d.rectangle([5, 17, 7, left], fill=legs)
        d.rectangle([8, 17, 10, right], fill=legs)
    return img


def swinging(way, step):
    """The farmer swinging a pick, 48 by 40, standing at the middle of its
    foot: raised, over, and struck."""
    img = Image.new("RGBA", (48, 40), (0, 0, 0, 0))
    img.alpha_composite(person(way), (16, 16))
    d = ImageDraw.Draw(img)
    hand, head = {
        "Right": ((26, 28), [(24, 12), (37, 18), (40, 31)]),
        "Down": ((27, 29), [(32, 14), (34, 26), (27, 38)]),
        "Up": ((27, 26), [(36, 24), (33, 12), (25, 6)]),
    }[way]
    x, y = head[step]
    d.line([hand, (x, y)], fill=WOOD, width=2)
    across = (y - hand[1], hand[0] - x)
    long = max(1, math.hypot(*across))
    ox, oy = across[0] / long * 5, across[1] / long * 5
    d.line([(x - ox, y - oy), (x + ox, y + oy)], fill=(190, 196, 206, 255), width=2)
    return img


def portrait(hair, shirt, back):
    """A face, 48 by 48, for the dialogue box."""
    img, d = picture(48, 48, back)
    d.rectangle([8, 36, 39, 47], fill=shirt)
    d.ellipse([12, 8, 35, 37], fill=SKIN)
    d.chord([10, 4, 37, 26], 180, 360, fill=hair)
    d.rectangle([18, 20, 20, 22], fill=(40, 30, 30, 255))
    d.rectangle([27, 20, 29, 22], fill=(40, 30, 30, 255))
    d.arc([18, 24, 29, 32], 20, 160, fill=(150, 70, 70, 255), width=2)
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


# The farm and the town in another season: these colours for the spring's.
LEAF, LIGHT_LEAF, PETAL = (58, 118, 66, 255), (78, 144, 80, 255), (250, 246, 230, 255)
ROOF, BLUE_ROOF, SHOP_ROOF = (178, 82, 66, 255), (92, 124, 170, 255), (84, 110, 150, 255)
SNOW, SNOW_SHADE, ROOF_SNOW = (216, 226, 238, 255), (194, 206, 224, 255), (252, 252, 255, 255)
SEASONS = {
    "Summer": {GRASS: (134, 176, 78, 255), SPECK: (114, 154, 64, 255), PETAL: (240, 120, 90, 255), LEAF: (44, 104, 52, 255), LIGHT_LEAF: (64, 130, 64, 255)},
    "Autumn": {GRASS: (176, 158, 84, 255), SPECK: (156, 134, 68, 255), PETAL: (176, 158, 84, 255), LEAF: (178, 88, 44, 255), LIGHT_LEAF: (214, 132, 58, 255)},
    "Winter": {GRASS: SNOW, SPECK: SNOW_SHADE, PETAL: SNOW, (240, 190, 70, 255): SNOW, LEAF: (150, 168, 184, 255), LIGHT_LEAF: SNOW,
               ROOF: ROOF_SNOW, BLUE_ROOF: ROOF_SNOW, SHOP_ROOF: ROOF_SNOW, (92, 150, 200, 255): (176, 206, 226, 255), (204, 178, 130, 255): (214, 204, 190, 255)},
}


def in_season(img, colours):
    """`img` with these `colours` in place of its own."""
    other = img.copy()
    at = other.load()
    for x in range(img.width):
        for y in range(img.height):
            at[x, y] = colours.get(at[x, y], at[x, y])
    return other


CROPS = ["TurnipSeeds", "TurnipSprout", "TurnipLeaves", "TurnipRipe"]


def tiles():
    img, pieces = packed(
        [("Grass", grass()), ("Flowers", grass(True)), ("Path", path()), ("Soil", soil()), ("WetSoil", soil(True)),
         ("Fence", fence()), ("FenceCorner", corner()), ("Tree", tree()), ("House", house())]
        + [(name, crop(n)) for n, name in enumerate(CROPS)]
        + [("BlueHouse", house((92, 124, 170, 255))), ("Shop", shop()), ("FlowerBed", flower_bed()), ("Cobbles", cobbles()),
           ("Water", water()), ("Boards", boards()), ("InsideWall", inside_wall()), ("SideWall", side_wall()), ("Counter", counter()), ("Shelf", shelf()), ("Bench", bench()),
           ("CaveFloor", cave_floor()), ("Rock", rock()), ("Ore", ore()), ("OldRock", rock((52, 44, 54, 255), (64, 56, 66, 255))),
           ("LadderDown", ladder(True)), ("LadderUp", ladder(False)), ("MineMouth", mouth())])
    of = write_picture("art/farm.png", img)
    text = 'format = 9\npicture = "%s"\nby_hand = true\n' % of
    for season, colours in SEASONS.items():
        text += '\n[[look]]\nname = "%s"\npicture = "%s"\n' % (season, write_picture("art/farm-%s.png" % season.lower(), in_season(img, colours)))
    text += setting("Grass", solid=False, tag='"Farmable"', random='[{ tile = "Flowers", weight = 1 }]', weight=12)
    text += setting("Flowers", solid=False, tag='"Farmable"')
    # Villagers go round a flower bed; the farmer may trample it.
    text += setting("FlowerBed", solid=False, kept_off=True)
    for name in ("Path", "Soil", "WetSoil", "Cobbles", "Boards", "CaveFloor", "LadderDown", "LadderUp"):
        text += setting(name, solid=False)
    for name in ("Rock", "Ore", "OldRock"):
        text += setting(name, stops_light=True)
    for name in ("Tree", "House", "BlueHouse", "Shop", "Bench", "MineMouth"):
        text += setting(name, stands=1)
    for n, name in enumerate(CROPS):
        text += setting(name, solid=False, stands=1 if n > 1 else 0)
    for name, kind in (("Tilled", "yes-no"), ("Watered", "yes-no"), ("Days", "number"), ("Crop", "words")):
        text += '\n[[value]]\nname = "%s"\nkind = "%s"\n' % (name, kind)
    sheet = write("art/Farm.csheet", text + piece_text(pieces))
    return write("art/Farm.cmap", 'format = 2\ncell = [16, 16]\nsheet = ["%s"]\n' % sheet)


# Where the pick strikes, swung each way: the cell in front.
PICK = {"Right": (0.7, 0.4), "Down": (0.0, -0.3), "Up": (0.0, 0.9)}


def clips(name, picks=False, **looks):
    """Someone's pictures, and their clips standing and walking, and
    swinging a pick for one who `picks`."""
    ways = ["Down", "Right", "Up"]
    pictures = [("%s%s%d" % (name.capitalize(), way, n), person(way, n, **looks)) for way in ways for n in range(4)]
    if picks:
        pictures += [("Swing%s%d" % (way, n), swinging(way, n)) for way in ways for n in range(3)]
    img, pieces = packed(pictures)
    of = write_picture("art/%s.png" % name, img, pieces)
    text = 'format = 1\npicture = "%s"\n' % of
    for clip, fps, frames in (("Stand", 1, [0]), ("Walk", 8, [0, 1, 2, 3])):
        # Left is Right, mirrored.
        text += '\n[[clip]]\nname = "%s"\nfps = %.1f\nloop = true\nways = "Four"\nmirror = true\n' % (clip, fps)
        for way in ways:
            text += '\n[[clip.direction]]\nfacing = "%s"\nframes = [%s]\n' % (way, ", ".join('"%s%s%d"' % (name.capitalize(), way, n) for n in frames))
        for frame in (2, 4) if picks and clip == "Walk" else ():
            text += '\n[[clip.sound]]\nframe = %d\nsound = "%s"\nvolume = 1.0\n' % (frame, pid("sounds/Step.csound"))
    for way in ways if picks else []:
        text += '\n[[clip]]\nname = "Swing%s"\nfps = 12.0\nloop = false\n' % way
        text += '\n[[clip.direction]]\nfacing = "Right"\nframes = [%s]\n' % ", ".join('"Swing%s%d"' % (way, n) for n in range(3))
        text += '\n[[clip.event]]\nframe = 3\nname = "Strike"\n'
        text += '\n[[clip.sound]]\nframe = 2\nsound = "%s"\nvolume = 1.0\n' % pid("sounds/Swing.csound")
        text += '\n[[clip.hitbox]]\nname = "Pick"\nsize = [1.5, 1.5]\noffset = [%.2f, %.2f]\nframes = [2, 3]\nlayers = 4\n' % PICK[way]
    return of, write("art/%s.canim" % name, text)


def slime_clips():
    """A slime: sitting, hopping along, and leaping, which hurts."""
    img, pieces = packed([("SlimeSit", slime(0)), ("SlimeHop", slime(1))])
    of = write_picture("art/slime.png", img, pieces)
    text = 'format = 1\npicture = "%s"\n' % of
    for clip, fps, frames in (("Sit", 1, '"SlimeSit"'), ("Hop", 6, '"SlimeSit", "SlimeHop"'), ("Leap", 5, '"SlimeSit", "SlimeSit", "SlimeHop"')):
        text += '\n[[clip]]\nname = "%s"\nfps = %.1f\nloop = %s\n' % (clip, fps, "false" if clip == "Leap" else "true")
        text += '\n[[clip.direction]]\nfacing = "Right"\nframes = [%s]\n' % frames
    text += '\n[[clip.hitbox]]\nname = "Slime"\nsize = [1.8, 1.4]\noffset = [0.0, 0.3]\nframes = [3]\nlayers = 1\n'
    return of, write("art/slime.canim", text)


# A tune is a melody over a bass, a letter and an octave a beat; . holds.
TUNES = {
    "FarmTune": (100, "C5 E5 G5 E5 D5 F5 A5 . G5 E5 C5 E5 D5 . . . E5 G5 C6 G5 A5 F5 D5 . E5 D5 B4 D5 C5 . . .", "C3 . G3 . F3 . D3 . C3 . E3 . G3 . . . C3 . E3 . F3 . D3 . G3 . G2 . C3 . . ."),
    "TownTune": (132, "G5 . B5 D6 B5 G5 A5 . C6 A5 F5 A5 G5 . . . E5 G5 B5 G5 A5 C6 E6 C6 D6 B5 A5 F5 G5 . . .", "G3 D3 G3 D3 F3 C3 F3 C3 F3 C3 D3 A3 G3 D3 G3 D3 E3 B3 E3 B3 A3 E3 A3 E3 D3 A3 D3 F3 G3 D3 G3 ."),
    "MineTune": (72, "D4 . . F4 . . A4 . G4 . . . E4 . . . D4 . . F4 . . C5 . A4 . . . . . . .", "D2 . . . D2 . . . C2 . . . C2 . . . B2 . . . F2 . . . A2 . . . A2 . . ."),
    "ShopTune": (84, "A4 . C5 . E5 . D5 C5 B4 . D5 . G5 . . . A4 . C5 . F5 . E5 D5 C5 . B4 . A4 . . .", "A2 . E3 . A2 . E3 . G2 . D3 . G2 . D3 . F2 . C3 . F2 . C3 . E2 . E3 . A2 . . ."),
}
RATE = 22050


def hertz(note):
    step = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}[note[0]] + 12 * int(note[1])
    return 440.0 * 2 ** ((step - 57) / 12)


def tunes():
    for name, (beats, melody, bass) in TUNES.items():
        long = int(RATE * 60 / beats / 2)
        out = [0.0] * (long * len(melody.split()))
        for notes, loud, parts in ((melody, 0.22, (1, 0.3, 0.12)), (bass, 0.2, (1, 0.5))):
            beat = notes.split()
            for n, note in enumerate(beat):
                if note == ".":
                    continue
                held = 1
                while n + held < len(beat) and beat[n + held] == ".":
                    held += 1
                for i in range(long * held):
                    t = i / RATE
                    shape = min(1, i / 200) * math.exp(-2.2 * t) * min(1, (long * held - i) / 400)
                    out[long * n + i] += loud * shape * sum(p * math.sin(2 * math.pi * hertz(note) * (k + 1) * t) for k, p in enumerate(parts))
        with tempfile.TemporaryDirectory() as folder:
            raw = os.path.join(folder, "tune.wav")
            with wave.open(raw, "wb") as f:
                f.setnchannels(1)
                f.setsampwidth(2)
                f.setframerate(RATE)
                f.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, v)) * 32000)) for v in out))
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", raw, "-c:a", "libvorbis", "-q:a", "2", "-fflags", "+bitexact", "-flags:a", "+bitexact",
                            os.path.join(ROOT, "sounds", name + ".ogg")], check=True)
        write("sounds/%s.ogg" % name, None)


# Each footstep recording: how long, how dull, and which noise it has.
STEPS = [(0.11, 0.55, 3), (0.12, 0.62, 5), (0.10, 0.5, 8), (0.12, 0.58, 13)]
# Sounds made from numbers: what each starts from, its sliders (pitch,
# slides, length, fades, noise, wobble), and what else it says.
MADE = {
    "Dig": ("hit", (16, 30, 14, 60, 85, 0), "pitch_off = 0.1\nvolume_off = 0.15"),
    "Water": ("splash", (62, 38, 34, 60, 95, 20), "pitch_off = 0.08\nvolume_off = 0.1\nvolume = 0.6"),
    "Swing": ("splash", (45, 68, 10, 30, 100, 0), "pitch_off = 0.08\nvolume_off = 0.1\nvolume = 0.5"),
    "Pick": ("coin", (66, 50, 18, 60, 0, 0), "climbs = true\npitch_off = 0.0\nvolume_off = 0.0\nvolume = 0.7"),
    "Birds": ("jump", (84, 60, 9, 35, 0, 45), "pitch_off = 0.2\nvolume_off = 0.5\nvolume = 0.35"),
    "Drip": ("click", (72, 66, 12, 70, 0, 0), "pitch_off = 0.25\nvolume_off = 0.5\nvolume = 0.6"),
}


def steps():
    """The farmer's footsteps: short dull thuds, each a little different."""
    names = []
    for n, (seconds, dull, seed) in enumerate(STEPS, 1):
        state, low, out = seed * 7919, 0.0, []
        count = int(RATE * seconds)
        for i in range(count):
            state = (state * 1103515245 + 12345) & 0x7fffffff
            low += ((state / 0x3fffffff - 1) - low) * (1 - dull)
            out.append(low * 0.7 * min(1, i / 60) * (1 - i / count) ** 2.5)
        with wave.open(os.path.join(ROOT, "sounds", "step_%d.wav" % n), "wb") as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(RATE)
            f.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, v)) * 32000)) for v in out))
        names.append(write("sounds/step_%d.wav" % n, None))
    write("sounds/Step.csound", "format = 1\nvolume = 0.5\npitch_off = 0.08\nvolume_off = 0.2\n"
          + "".join('\n[[recording]]\nfile = "%s"\n' % name for name in names))


def made_sounds():
    for name, (kind, sliders, says) in MADE.items():
        write("sounds/%s.csound" % name, "format = 1\n%s\n\n[made]\nkind = \"%s\"\n" % (says, kind)
              + "".join("%s = %.1f\n" % one for one in zip(("pitch", "slides", "length", "fades", "noise", "wobble"), sliders)))


def heard_all_over(level, name, sound, middle, size, every):
    """A sound now and then, from anywhere in a place."""
    level.add(name, middle, "Land", ["[entity.zone]", "size = [%.1f, %.1f]" % size, "offset = [0.0, 0.0]", "layers = [16]",
                                     "[entity.sound]", 'file = "%s"' % pid("sounds/%s.csound" % sound), "full = 2.0", "reach = 8.0", "between = [%.1f, %.1f]" % every])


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
          + panel("Clock", "top-left", (4, 4), (154, 16))
          + words("Time", "top-left", (6, 2), (144, 10), "Monday", "Clock")
          + panel("Bag", "bottom-left", (4, 4), (236, 16))
          + words("Holding", "top-left", (6, 2), (226, 10), "Hoe", "Bag")
          + panel("Mine", "top-left", (4, 24), (104, 16), hidden="true")
          + words("Health", "top-left", (6, 2), (94, 10), "Floor 1", "Mine")
          + words("Note", "middle", (0, 60), (160, 10), "", hidden="true")
          + words("Keys", "top-right", (6, 6), (170, 8), "E use   Q swap   M saves   O options", tall=7.0))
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


def project(mira_face, tom_face):
    open(os.path.join(ROOT, "Farm.cge"), "w").write('''format = 1
name = "Farm"
main = "Farm.clevel"
tags = ["Player", "Farmable", "Crops", "Marker", "Home", "Foot", "Rocks"]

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
name = "Accept"
kind = "button"
inputs = ["E", "Space", "Enter"]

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

[[actions]]
name = "Options"
kind = "button"
inputs = ["O"]

[[speaker]]
name = "Mira"
portrait = "%s"

[[speaker]]
name = "Tom"
portrait = "%s"
''' % (mira_face, tom_face))


# Where each villager is from which hour, on every day but those with a day
# of their own. Indoors, they're out of sight.
TIMETABLE = [
    ("Mira", "", 0, "MiraHome"), ("Mira", "", 7, "Flowers"), ("Mira", "", 12, "Pond"), ("Mira", "", 16, "ShopFront"), ("Mira", "", 19, "MiraHome"),
    ("Mira", "Sunday", 0, "MiraHome"), ("Mira", "Sunday", 8, "Pond"), ("Mira", "Sunday", 18, "MiraHome"),
    ("Tom", "", 0, "Shop"), ("Tom", "", 17, "Seat"), ("Tom", "", 20, "Shop"),
    ("Tom", "Sunday", 0, "Shop"), ("Tom", "Sunday", 7, "Seat"), ("Tom", "Sunday", 20, "Shop"),
]


def timetable():
    rows = ['    ["%s%s%d", "%s", "%s", %d, "%s"],' % (who, day, hour, who, day, hour, place) for who, day, hour, place in TIMETABLE]
    write("Timetable.ctable", 'format = 1\nrow = "Stop"\ncolumns = [\n    { name = "who", kind = "words" },\n    { name = "day", kind = "words" },\n'
          '    { name = "hour", kind = "whole" },\n    { name = "place", kind = "words" },\n]\nrows = [\n' + "\n".join(rows) + "\n]\n")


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


class Level:
    """A level being written, entity by entity."""

    def __init__(self, name, tune):
        self.name, self.names = name, []
        self.out = ["format = 2", 'screens = ["Hud"]', 'music = { sound = "%s", volume = 0.6 }' % tune, 'categories = ["Land", "People"]', ""]

    def add(self, name, at, category, body):
        self.names.append(name)
        self.out += ["[[entity]]", 'name = "%s"' % name, 'category = "%s"' % category, "position = [%.2f, %.2f]" % at] + body + [""]

    def spot(self, name, at, module, **values):
        """Somewhere code hears whoever plays walk into."""
        self.add(name, at, "Land", ["[entity.zone]", "size = [0.6, 0.5]", "offset = [0.0, 0.0]", "layers = [1]"] + code(module)
                 + (["values = { %s }" % ", ".join("%s = %s" % v for v in values.items())] if values else []))

    def door(self, name, at, size, leads, **values):
        """A way to another level."""
        values = ", ".join(['leads = "%s"' % leads] + ["%s = %s" % v for v in values.items()])
        self.add(name, at, "Land", ["[entity.zone]", "size = [%.1f, %.1f]" % size, "offset = [0.0, 0.0]", "layers = [1]"]
                 + code("Door") + ["values = { %s }" % values])

    def farmer(self, at, looks):
        """The farmer, who carries the day along, and the camera."""
        self.add("Farmer", at, "People", ['tags = ["Player"]'] + person_parts(*looks, layer=1, speed=4.0) + LANTERN + code("Farmer") + code("Miner") + code("Day"))
        self.add("Camera", at, "Land", ["[entity.camera]", "active = true", "follows = %d" % self.names.index("Farmer"),
                                        "dead_zone = [1.0, 1.0]", "smoothing = 0.1", "stay_inside = %d" % self.names.index("Ground")])

    def under(self, sky):
        """The weather: each effect waits until its sky's is the day's."""
        for falls, effect_id in sky:
            self.add("Weather", (0, 0), "Land", ["draw = { order = 100 }", '[entity.effect]', 'file = "%s"' % effect_id, "off = true"]
                     + code("Weather") + ['values = { falls = "%s" }' % falls])

    def write(self):
        write(self.name + ".clevel", "\n".join(self.out))


def code(module):
    return ["[[entity.code]]", 'module = "%s"' % module]


def person_parts(picture_id, clips_id, layer, speed):
    return ['look = { picture = "%s", clips = { file = "%s", clip = "Stand", facing = "Down" } }' % (picture_id, clips_id),
            "[entity.collider]", "size = [0.6, 0.4]", "offset = [0.0, 0.2]", "layers = [%d]" % layer,
            "[entity.character]", "run_speed = %.1f" % speed, "speed_up = 0.05", "slow_down = 0.05", "jump_height = 3.0", "time_up = 0.35",
            "lower_jump = true", "grace = 0.1", "early_press = 0.1", "fastest_fall = 20.0",
            'moves = "%s"' % ("Move" if layer == 1 else ""), 'jump = ""',
            "top_down = true", "turns = true", 'walk_clip = "Walk"', 'stand_clip = "Stand"']


# What's built stops the farmer (layer 1) and the villagers (layer 2), who
# pass each other.
SOLID = ["[entity.collider]", "tiles = true", "layers = [1, 2]"]
# The mine's rock stops the farmer and the slimes (layer 3), whom only the
# pick and their own hops strike.
ROCK = ["[entity.collider]", "tiles = true", "layers = [1, 3]"]
# What the farmer carries, lit where it's dark (code/miner.cas).
LANTERN = ["[entity.light]", "reach = 5.0", "colour = [1.0, 0.8, 0.5]", "flickers = true", "on = false"]


def saved_entity(name, body):
    """An entity kept as a file, for game code to make."""
    write(name + ".centity", "\n".join(["format = 2", "", "[[entity]]", 'name = "%s"' % name, "position = [0.0, 0.0]"] + body) + "\n")


def things(gem_id, slime_looks):
    """What the mine's floors are made with."""
    saved_entity("Gem", ['look = { picture = "%s" }' % gem_id, "draw = { order = 1 }", "[entity.light]", "reach = 1.8", "colour = [0.3, 0.7, 0.8]",
                         "[entity.zone]", "size = [0.5, 0.5]", "offset = [0.0, 0.5]", "layers = [1]"] + code("Gem"))
    body = person_parts(*slime_looks, layer=3, speed=2.0)
    body = [line.replace('"Stand"', '"Sit"').replace('"Walk"', '"Hop"').replace('facing = "Down"', 'facing = "Right"') for line in body]
    saved_entity("Slime", body + code("Slime"))


def fenced(west, east, south, north):
    """One rail and one corner, turned to go all the way round."""
    built = {}
    for x in range(west + 1, east):
        built[(x, north)], built[(x, south)] = ("Fence", 0), ("Fence", 2)
    for y in range(south + 1, north):
        built[(west, y)], built[(east, y)] = ("Fence", 3), ("Fence", 1)
    for turn, at in enumerate([(west, north), (east, north), (east, south), (west, south)]):
        built[at] = ("FenceCorner", turn)
    return built


def farm(map_id, farmer, marker_id, sky):
    ground = {(x, y): ("Grass", 0) for x in range(WEST, EAST + 1) for y in range(SOUTH, NORTH + 1)}
    for x in range(-4, 2):
        for y in (0, 1):
            ground[(x, y)] = ("Path", 0)
    for x in range(2, EAST + 1):
        ground[(x, 0)] = ("Path", 0)
    built = fenced(WEST, EAST, SOUTH, NORTH)
    del built[(EAST, 0)]                             # the gate to the town
    asset(built, "House", HOUSE, (3, 3))
    for at in TREES:
        asset(built, "Tree", at, (1, 2))
    to = Level("Farm", "FarmTune")
    to.add("Ground", (0, 0), "Land", painted(map_id, ground) + code("Field"))
    to.add("Built", (0, 0), "Land", painted(map_id, built) + SOLID)
    to.add("Crops", (0, 0), "Land", ['tags = ["Crops"]', "[entity.tiles]", 'file = "%s"' % map_id])
    to.add("Marker", (0, 0), "People", ['tags = ["Marker"]', 'look = { picture = "%s" }' % marker_id, "draw = { order = -1 }"])
    to.farmer((-1.5, 1.0), farmer)
    to.add("Bed", (-2.5, 1.5), "People", ['tags = ["Home"]', "[entity.zone]", "size = [1.0, 1.0]", "offset = [0.0, 0.0]", "layers = [1]"] + code("Bed"))
    to.door("Gate", (15.7, 0.5), (0.6, 1.0), "Town")
    heard_all_over(to, "Birds", "Birds", (5.0, 0.0), (22.0, 16.0), (2.0, 7.0))
    to.under(sky)
    to.write()


def town(map_id, farmer, mira, tom, sky):
    west, east, south, north = 0, 27, 0, 15
    ground = {(x, y): ("Grass", 0) for x in range(west, east + 1) for y in range(south, north + 1)}
    for x in range(west, 25):
        ground[(x, 7)] = ("Path", 0)
    for x in range(10, 17):
        for y in range(5, 10):
            ground[(x, y)] = ("Cobbles", 0)
    for x in range(12, 15):
        for y in range(6, 9):
            ground[(x, y)] = ("FlowerBed", 0)
    for y in (8, 9):
        ground[(5, y)] = ground[(20, y)] = ("Path", 0)
    built = fenced(west, east, south, north)
    del built[(west, 7)]                             # the way back to the farm
    asset(built, "BlueHouse", (4, 10), (3, 3))
    asset(built, "Shop", (19, 10), (4, 3))
    for x in range(19, 24):
        for y in range(2, 5):
            built[(x, y)] = ("Water", 0)
    built[(16, 10)] = ("Bench", 0)
    for at in [(2, 3), (7, 2), (9, 12), (13, 12), (15, 2), (2, 12)]:
        asset(built, "Tree", at, (1, 2))
    asset(built, "MineMouth", (23, 8), (3, 2))
    to = Level("Town", "TownTune")
    to.add("Ground", (0, 0), "Land", painted(map_id, ground))
    to.add("Built", (0, 0), "Land", painted(map_id, built) + SOLID)
    to.farmer((1.5, 7.3), farmer)
    to.door("RoadHome", (0.3, 7.5), (0.6, 1.0), "Farm")
    to.spot("MineDoor", (24.5, 7.85), "MineDoor")
    to.door("ShopDoor", (21.0, 9.8), (0.8, 0.3), "Shop", shop="true")
    for name, at, indoors in [("MiraHome", (5.5, 9.6), True), ("Flowers", (11.5, 7.5), False), ("Pond", (21.5, 5.5), False),
                              ("ShopFront", (18.5, 9.2), False), ("Shop", (21.0, 9.4), True), ("Seat", (15.5, 9.4), False)]:
        to.add("Place" + name, at, "Land", code("Place") + ['values = { called = "%s", indoors = %s }' % (name, str(indoors).lower())])
    for name, looks, at, talk in [("Mira", mira, (5.5, 9.6), "Mira"), ("Tom", tom, (21.0, 9.4), "TomOutside")]:
        to.add(name, at, "People", person_parts(*looks, layer=2, speed=2.5)
               + ["[entity.zone]", "size = [2.4, 2.4]", "offset = [0.0, 0.5]", "layers = [1]"]
               + code("Villager") + ['values = { called = "%s" }' % name] + code("Talker") + ['values = { talk = "%s" }' % talk])
    heard_all_over(to, "Birds", "Birds", (14.0, 8.0), (28.0, 16.0), (2.0, 7.0))
    to.under(sky)
    to.write()


def shop_level(map_id, farmer, tom):
    ground = {(x, y): ("Boards", 0) for x in range(0, 10) for y in range(0, 6)}
    built = {}
    for x in range(-1, 11):
        built[(x, 6)], built[(x, 7)] = ("InsideWall", 0), ("SideWall", 0)
        if x not in (4, 5):
            built[(x, -1)] = ("SideWall", 0)
        ground[(x, 6)] = ground[(x, 7)] = ground[(x, -1)] = ("Boards", 0)
    for y in range(-1, 8):
        built[(-1, y)] = built[(10, y)] = ("SideWall", 0)
        ground[(-1, y)] = ground[(10, y)] = ("Boards", 0)
    for x in range(3, 7):
        built[(x, 3)] = ("Counter", 0)
    for x in (0, 1, 8, 9):
        asset(built, "Shelf", (x, 4), (1, 2))
    to = Level("Shop", "ShopTune")
    to.add("Ground", (0, 0), "Land", painted(map_id, ground))
    to.add("Built", (0, 0), "Land", painted(map_id, built) + SOLID)
    to.farmer((5.0, 0.4), farmer)
    to.door("WayOut", (5.0, -0.7), (2.0, 0.4), "Town")
    to.add("Tom", (5.0, 4.3), "People", person_parts(*tom, layer=2, speed=2.5)
           + ["[entity.zone]", "size = [3.0, 3.0]", "offset = [0.0, -1.5]", "layers = [1]"]
           + code("ShopKeeper") + code("Talker") + ['values = { talk = "Tom" }'])
    to.write()


def effect(name, where, count, every, life, speed, way, spread, size, colours, sway=(0, 2), long=1):
    """An effect of square pixels, `colours` through each one's life."""
    text = 'format = 1\n\n[[emitter]]\nname = "%s"\non = true\n' % name
    text += "\n[emitter.burst]\ncount = %d\nevery = %.2f\n" % (count, every)
    text += '\n[emitter.where]\nfrom = "%s"\n' % where
    text += "\n[emitter.particle]\nlifetime = [%.2f, %.2f]\nspeed = [%.1f, %.1f]\ndirection = %.1f\nspread = %.1f\nsize = [%.1f, %.1f]\n" % (*life, *speed, way, spread, *size)
    text += "\n[emitter.gravity]\npull = 0.0\n\n[emitter.sway]\nfar = %.1f\nevery = %.1f\n\n[emitter.colour]\n" % sway
    for at, colour in colours:
        text += "\n[[emitter.colour.stop]]\nat = %.2f\ncolour = %s\n" % (at, colour)
    text += '\n[emitter.look]\nshape = "square"\nlong = %.1f\nblend = "normal"\n' % long
    return write("effects/%s.ceffect" % name, text)


def weather():
    """What falls over the farm and the town: each effect, and for which sky."""
    drop, flake = "[0.72, 0.84, 1.0, %.1f]", "[1.0, 1.0, 1.0, %.1f]"
    return [
        ("Rain", effect("Rain", "view", 8, 0.02, (0.25, 0.45), (260, 320), 255, 4, (1, 1), [(0, drop % 0.7), (1, drop % 0.5)], long=9)),
        ("Rain", effect("Splash", "view", 3, 0.03, (0.12, 0.25), (0, 0), 90, 0, (1, 2), [(0, drop % 0.8), (1, drop % 0)])),
        ("Snow", effect("Snow", "view", 2, 0.1, (5, 8), (10, 20), 265, 20, (1, 2), [(0, flake % 0), (0.1, flake % 0.9), (0.85, flake % 0.9), (1, flake % 0)], sway=(6, 3.5))),
    ]


# The mine's size, and where the ladder up is, on every floor.
DEEP_ACROSS, DEEP_UP, UP = 24, 16, (3, 12)


def mine(map_id, farmer):
    """One level for every floor: game code digs it out (code/mine.cas)."""
    cells = [(x, y) for x in range(-2, DEEP_ACROSS + 2) for y in range(-2, DEEP_UP + 2)]
    ground = {cell: ("CaveFloor", 0) for cell in cells}
    ground[UP] = ("LadderUp", 0)
    edge = {(x, y): ("OldRock", 0) for x, y in cells if not (0 <= x < DEEP_ACROSS and 0 <= y < DEEP_UP)}
    to = Level("Mine", "MineTune")
    to.add("Ground", (0, 0), "Land", painted(map_id, ground))
    to.add("Rocks", (0, 0), "Land", ['tags = ["Rocks"]'] + painted(map_id, edge) + ROCK + code("Floor")
           + ["values = { across = %d, up = %d, startX = %d, startY = %d }" % (DEEP_ACROSS, DEEP_UP, UP[0], UP[1] - 1)])
    to.farmer((UP[0] + 0.5, UP[1] - 0.8), farmer)
    to.add("Foot", (UP[0] + 0.5, UP[1] - 0.8), "Land", ['tags = ["Foot"]'])
    to.spot("LadderUp", (UP[0] + 0.5, UP[1] + 0.6), "Ladder")
    to.spot("LadderDown", (-1.0, -1.0), "Ladder", down="true")
    heard_all_over(to, "Drips", "Drip", (DEEP_ACROSS / 2, DEEP_UP / 2), (DEEP_ACROSS, DEEP_UP), (1.0, 5.0))
    to.write()


def main():
    for folder in ("art", "effects", "screens", "sounds"):
        os.makedirs(os.path.join(ROOT, folder), exist_ok=True)
    map_id = tiles()
    farmer = clips("farmer", picks=True)
    mira = clips("mira", straw=(200, 90, 60, 255), shirt=(214, 120, 150, 255), legs=(120, 80, 110, 255), hat=False)
    tom = clips("tom", straw=(60, 50, 40, 255), shirt=(90, 120, 190, 255), legs=(70, 60, 50, 255), hat=False)
    marker_id = write_picture("art/marker.png", marker())
    mira_face = write_picture("art/mira-portrait.png", portrait((200, 90, 60, 255), (214, 120, 150, 255), (250, 226, 200, 255)))
    tom_face = write_picture("art/tom-portrait.png", portrait((60, 50, 40, 255), (90, 120, 190, 255), (210, 226, 240, 255)))
    things(write_picture("art/gem.png", gem()), slime_clips())
    tunes()
    steps()
    made_sounds()
    screens()
    project(mira_face, tom_face)
    timetable()
    sky = weather()
    farm(map_id, farmer, marker_id, sky)
    town(map_id, farmer, mira, tom, sky)
    shop_level(map_id, farmer, tom)
    mine(map_id, farmer)


if __name__ == "__main__":
    main()
