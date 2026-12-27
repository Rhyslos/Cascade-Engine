"""Makes main.clevel: python tools/make.py, from the sample's folder."""

out = ["format = 2\n"]


def entity(name, at, parts):
    out.append(
        f'[[entity]]\nname = "{name}"\n[entity.in3d]\nposition = {at}\n{parts}'
    )


def shape(size, colour, kind=None):
    is_ = f'is = "{kind}"\n' if kind else ""
    return f"[entity.in3d.shape]\n{is_}size = {size}\ncolour = {colour}\n"


SOLID = "[entity.in3d.collider]\n"
FALLS = SOLID + "[entity.in3d.body]\n"

entity("Sun", [-4.0, 6.0, -4.0], "turn = [45.25, 45.0, 0.0]\n[entity.in3d.sun]\n")
entity("Floor", [0.0, -0.5, 0.0], shape([40.0, 0.5, 40.0], [0.25, 0.25, 0.25]) + SOLID)
entity("Backstop", [0.0, 0.0, 15.0], shape([40.0, 2.0, 0.5], [0.3, 0.3, 0.32]) + SOLID)
entity(
    "Camera",
    [-7.0, 4.5, -11.0],
    "turn = [14.0, 32.0, 0.0]\n[entity.in3d.camera]\nangle = 50.0\n",
)
number = 0
for row in range(8):
    # Every other row ends in half a brick each side.
    if row % 2 == 0:
        bricks = [(n - 4.5, 1.0) for n in range(10)]
    else:
        bricks = [(-4.75, 0.5)] + [(n - 4.0, 1.0) for n in range(9)] + [(4.75, 0.5)]
    for x, wide in bricks:
        number += 1
        red = [0.62, round(0.3 + 0.03 * (number % 3), 2), 0.22]
        entity(f"Brick{number}", [x, row * 0.5, 2.0], shape([wide, 0.5, 0.5], red) + FALLS)
entity(
    "Ball",
    [-1.0, 1.2, -9.0],
    shape([1.0, 1.0, 1.0], [0.2, 0.35, 0.7], "ball")
    + "[entity.in3d.collider]\nheavy = 4.0\n[entity.in3d.body]\nsets_off = [2.0, 4.0, 20.0]\n",
)
wood = [0.5, 0.42, 0.3]
entity("Barrel", [-6.0, 0.0, -1.0], shape([0.8, 1.2, 0.8], wood, "cylinder") + FALLS)
entity("Barrel2", [-6.0, 1.2, -1.0], shape([0.8, 1.2, 0.8], wood, "cylinder") + FALLS)
entity(
    "Ramp",
    [7.0, 0.0, -4.0],
    "turn = [0.0, 180.0, 0.0]\n" + shape([3.0, 2.0, 5.0], [0.45, 0.45, 0.48], "ramp") + SOLID,
)
entity(
    "Log",
    [8.0, 2.4, -5.5],
    "turn = [0.0, 0.0, 90.0]\n" + shape([0.6, 2.0, 0.6], [0.45, 0.3, 0.2], "cylinder") + FALLS,
)
entity(
    "Egg",
    [3.0, 0.6, -3.0],
    "turn = [0.0, 0.0, 70.0]\n" + shape([0.6, 1.0, 0.6], [0.75, 0.72, 0.65], "ball") + FALLS,
)

with open("main.clevel", "w", newline="\n") as file:
    file.write("\n".join(out))
