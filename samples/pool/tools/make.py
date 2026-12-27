"""Makes main.clevel: python tools/make.py, from the sample's folder."""

out = ["format = 2\n"]


def entity(name, at, parts):
    out.append(f'[[entity]]\nname = "{name}"\n[entity.in3d]\nposition = {at}\n{parts}')


def turned(x, y, z):
    return f"turn = [{x}, {y}, {z}]\n"


def shape(size, colour, kind=None):
    is_ = f'is = "{kind}"\n' if kind else ""
    return f"[entity.in3d.shape]\n{is_}size = {size}\ncolour = {colour}\n"


def falls(heavy):
    return f"[entity.in3d.collider]\nheavy = {heavy}\n[entity.in3d.body]\n"


SOLID = "[entity.in3d.collider]\n"
TILE = [0.42, 0.44, 0.46]
STONE = [0.36, 0.36, 0.38]
WOOD = [0.5, 0.36, 0.22]

entity("Sun", [-4.0, 9.0, -4.0], turned(45.25, 45.0, 0.0) + "[entity.in3d.sun]\n")
entity(
    "Camera",
    [-12.0, 8.0, -14.0],
    turned(24.0, 38.0, 0.0) + "[entity.in3d.camera]\nangle = 50.0\n",
)
entity("Bottom", [0.0, -0.5, 0.0], shape([17.0, 0.5, 17.0], TILE) + SOLID)
for name, at, size in [
    ("Left", [-8.25, 0.0, 0.0], [0.5, 3.5, 17.0]),
    ("Right", [8.25, 0.0, 0.0], [0.5, 3.5, 17.0]),
    ("Front", [0.0, 0.0, -8.25], [16.0, 3.5, 0.5]),
    ("Back", [0.0, 0.0, 8.25], [16.0, 3.5, 0.5]),
]:
    entity(name, at, shape(size, STONE) + SOLID)
entity(
    "Water",
    [0.0, 0.0, 0.0],
    "[entity.in3d.area]\ndoes = \"water\"\nsize = [16.0, 3.0, 16.0]\n",
)
# From the lightest to the heaviest: cork, wood, ice, brick.
for n, (name, heavy, colour) in enumerate(
    [
        ("Cork", 0.2, [0.72, 0.56, 0.4]),
        ("Wood", 0.6, WOOD),
        ("Ice", 0.92, [0.75, 0.86, 0.92]),
        ("Brick", 1.9, [0.6, 0.27, 0.2]),
    ]
):
    entity(name, [-5.0 + 2.2 * n, 5.0, -4.0], shape([1.0, 1.0, 1.0], colour) + falls(heavy))
# Planks dropped on their edges lie down.
for n in range(6):
    entity(
        f"Plank{n + 1}",
        [-4.5 + 1.8 * n, 4.5 + 0.4 * n, 1.0],
        turned(0.0, 12.0 * n, 82.0) + shape([2.4, 0.12, 0.6], WOOD) + falls(0.5),
    )
entity("Buoy", [4.5, 6.0, 4.5], shape([1.2, 1.2, 1.2], [0.8, 0.2, 0.15], "ball") + falls(0.3))
entity(
    "Log",
    [-3.0, 5.5, 5.0],
    turned(0.0, 0.0, 78.0) + shape([0.6, 3.0, 0.6], [0.4, 0.28, 0.18], "cylinder") + falls(0.6),
)
entity("Stone", [1.0, 9.0, 4.5], shape([1.4, 1.4, 1.4], [0.45, 0.45, 0.47], "ball") + falls(2.6))
with open("main.clevel", "w", encoding="utf-8", newline="\n") as file:
    file.write("\n".join(out))
