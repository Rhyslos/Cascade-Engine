"""Makes the sample town's pictures, project file and level.

Run from the sample's folder: `python3 tools/make.py`. Game code (`code/`),
the conversations (`talk/`), the lines in Norsk (`text/`) and the
play-through (`playthrough.txt`) are written by hand; everything this makes
can be made again at any time.
"""
import hashlib, os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ART = os.path.join(ROOT, "art")


def pid(name):
    return hashlib.sha1(("sample-town/" + name).encode()).hexdigest()[:16]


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


def person(skin, hair, shirt, trousers):
    """Someone seen from the front, 16 by 24, standing on the middle of
    their bottom edge."""
    img = Image.new("RGBA", (16, 24), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rectangle([5, 2, 10, 8], fill=skin)            # head
    d.rectangle([4, 1, 11, 3], fill=hair)
    d.point([(6, 5), (9, 5)], fill=(40, 30, 30, 255))
    d.rectangle([4, 9, 11, 16], fill=shirt)          # body
    d.rectangle([5, 17, 7, 23], fill=trousers)       # legs
    d.rectangle([8, 17, 10, 23], fill=trousers)
    return img


def portrait(skin, hair, shirt, back):
    """A face, 48 by 48, for the dialogue box."""
    img = Image.new("RGBA", (48, 48), back)
    d = ImageDraw.Draw(img)
    d.rectangle([8, 36, 39, 47], fill=shirt)
    d.ellipse([12, 8, 35, 37], fill=skin)
    d.chord([10, 4, 37, 26], 180, 360, fill=hair)
    d.rectangle([18, 20, 20, 22], fill=(40, 30, 30, 255))
    d.rectangle([27, 20, 29, 22], fill=(40, 30, 30, 255))
    d.arc([18, 24, 29, 32], 20, 160, fill=(150, 70, 70, 255), width=2)
    return img


def tile(kind):
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    if kind == "Grass":
        d.rectangle([0, 0, 15, 15], fill=(108, 170, 84, 255))
        d.point([(3, 4), (11, 9), (6, 13), (13, 2)], fill=(90, 150, 70, 255))
    elif kind == "Path":
        d.rectangle([0, 0, 15, 15], fill=(196, 168, 120, 255))
        d.point([(4, 6), (10, 11)], fill=(176, 148, 104, 255))
    elif kind == "Fence":
        d.rectangle([0, 0, 15, 15], fill=(108, 170, 84, 255))
        d.rectangle([0, 5, 15, 7], fill=(150, 104, 64, 255))
        d.rectangle([0, 10, 15, 12], fill=(150, 104, 64, 255))
        d.rectangle([2, 2, 4, 15], fill=(120, 80, 48, 255))
        d.rectangle([11, 2, 13, 15], fill=(120, 80, 48, 255))
    elif kind == "Roses":
        d.rectangle([0, 0, 15, 15], fill=(84, 140, 64, 255))
        for x, y in [(3, 3), (10, 4), (6, 9), (12, 12), (2, 12)]:
            d.ellipse([x - 2, y - 2, x + 2, y + 2], fill=(214, 64, 84, 255))
    return img


def main():
    os.makedirs(ART, exist_ok=True)
    names = ["Grass", "Path", "Fence", "Roses"]
    sheet = Image.new("RGBA", (17 * len(names), 16), (0, 0, 0, 0))
    pieces = []
    for n, name in enumerate(names):
        sheet.alpha_composite(tile(name), (17 * n, 0))
        pieces.append((name, 17 * n, 0, 16, 16))
    tiles_id = save_picture(sheet, "tiles", pieces)

    hero_id = save_picture(person((238, 196, 160, 255), (120, 72, 40, 255), (64, 132, 92, 255), (70, 60, 90, 255)), "hero")
    mira_id = save_picture(person((240, 200, 170, 255), (200, 90, 60, 255), (214, 120, 150, 255), (90, 70, 60, 255)), "mira")
    tom_id = save_picture(person((200, 150, 110, 255), (60, 50, 40, 255), (90, 120, 190, 255), (70, 60, 50, 255)), "tom")
    mira_face = save_picture(portrait((240, 200, 170, 255), (200, 90, 60, 255), (214, 120, 150, 255), (250, 226, 200, 255)), "mira-portrait")
    tom_face = save_picture(portrait((200, 150, 110, 255), (60, 50, 40, 255), (90, 120, 190, 255), (210, 226, 240, 255)), "tom-portrait")

    open(os.path.join(ROOT, "Town.cge"), "w").write('''format = 1
name = "Town"
main = "level.clevel"
tags = ["Player"]
languages = ["en", "nb"]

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
name = "Accept"
kind = "button"
inputs = ["Space", "E", "Enter"]

[[speaker]]
name = "Mira"
portrait = "%s"

[[speaker]]
name = "Tom"
portrait = "%s"
''' % (mira_face, tom_face))

    level(tiles_id, hero_id, mira_id, tom_id)


def level(tiles_id, hero_id, mira_id, tom_id):
    """A strip of village green walled by fences: the hero at the west end,
    Mira by her roses, and Tom further east, each with a zone round them
    to talk in."""
    ground, walls = [], []
    for x in range(-3, 18):
        for y in range(-6, 7):
            if y in (-6, 6) or x in (-3, 17):
                walls.append([x, y, 2])
            elif y == 0:
                ground.append([x, y, 1])
            elif x in (3, 4) and y in (2, 3):
                ground.append([x, y, 3])
            else:
                ground.append([x, y, 0])

    out = ['format = 1', 'categories = ["Town", "People"]', '']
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

    def tiles(cells, solid):
        body = ["[entity.tiles]", 'picture = "%s"' % tiles_id, "cell = [16, 16]",
                'names = ["Grass", "Path", "Fence", "Roses"]', "cells = %s" % cells]
        if solid:
            body += ["[entity.collider]", "tiles = true"]
        return body

    entity("Green", (0, 0), tiles(ground, False), "Town")
    entity("Fences", (0, 0), tiles(walls, True), "Town")
    entity("Hero", (0.0, 0.0), [
        'tags = ["Player"]',
        'look = { picture = "%s" }' % hero_id,
        "[entity.collider]", "size = [0.6, 0.5]", "offset = [0.0, 0.25]", "layers = [1]",
        "[[entity.code]]", 'module = "Walker"',
    ], "People")
    entity("Camera", (7.0, 0.0), ["[entity.camera]", "active = true", "follows = %d" % n["Hero"], "dead_zone = [1.0, 1.0]", "smoothing = 0.1", "stay_inside = %d" % n["Fences"]], "Town")

    def villager(name, at, picture, talk):
        entity(name, at, [
            'look = { picture = "%s" }' % picture,
            "[entity.zone]", "size = [3.0, 3.0]", "offset = [0.0, 0.5]", "layers = [1]",
            "[[entity.code]]", 'module = "Villager"', 'values = { talk = "%s" }' % talk,
        ], "People")

    villager("Mira", (3.0, 1.0), mira_id, talk="Mira")
    villager("Tom", (12.0, 1.0), tom_id, talk="Tom")

    path = os.path.join(ROOT, "level.clevel")
    open(path, "w").write("\n".join(out))
    sidecar(path, "level.clevel")


if __name__ == "__main__":
    main()
