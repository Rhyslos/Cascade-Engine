"""Makes main.clevel: python tools/make.py, from the sample's folder."""

out = ["format = 2\n"]
count = 0
# What new things go in, if anything.
within = None


def entity(name, at, parts, parent=None):
    global count
    parent = within if parent is None else parent
    under = "" if parent is None else f"parent = {parent}\n"
    # What it's joined to is the entity's own, so it goes before its parts.
    if "joined_to" in parts:
        to = parts[parts.index("joined_to") :].split("\n", 1)[0] + "\n"
        parts = parts.replace(to, "")
        under += to
    if "tagged " in parts:
        tag = parts[parts.index("tagged ") :].split("\n", 1)[0]
        parts = parts.replace(tag + "\n", "")
        under += f'tags = ["{tag.split()[1]}"]\n'
    out.append(
        f'[[entity]]\nname = "{name}"\n{under}[entity.in3d]\nposition = {[round(v, 3) for v in at]}\n{parts}'
    )
    count += 1
    return count - 1


def group(name):
    """What's made from here on goes in an entity called `name`."""
    global within
    within = None
    within = entity(name, [0.0, 0.0, 0.0], "")


def turned(x, y, z):
    return f"turn = [{x}, {y}, {z}]\n"


def shape(size, colour, kind=None):
    is_ = f'is = "{kind}"\n' if kind else ""
    return f"[entity.in3d.shape]\n{is_}size = {size}\ncolour = {colour}\n"


def block(name, at, size, colour, turn=(0, 0, 0), kind=None, more="", parent=None):
    parts = turned(*turn) + shape(size, colour, kind) + "[entity.in3d.collider]\n"
    return entity(name, at, parts + more, parent)


def loose(name, at, size, colour, heavy, turn=(0, 0, 0), kind=None, more="", grip=0.6, tag=None):
    if tag:
        more = f"tagged {tag}\n" + more
    parts = turned(*turn) + shape(size, colour, kind)
    solid = f"[entity.in3d.collider]\nheavy = {heavy}\ngrip = {grip}\n[entity.in3d.body]\n"
    return entity(name, at, parts + solid + more)


def joint(kind, at, to=None, own="", **settings):
    """A joint `at` a place on its entity, `own` being what it has of its own in 3D."""
    said = "" if to is None else f"joined_to = {to}\n"
    said += f'[entity.joint]\nis = "{kind}"\n'
    for name, value in settings.items():
        said += f"{name} = {value}\n"
    return said + f"[entity.joint.solid]\nat = {at}\n{own}"


def module(name, values):
    return f'[[entity.code]]\nmodule = "{name}"\n' + (f"values = {{ {values} }}\n" if values else "")


GROUND = [0.34, 0.37, 0.35]
STONE = [0.46, 0.47, 0.5]
PALE = [0.62, 0.62, 0.6]
WARM = [0.62, 0.46, 0.3]
WOOD = [0.5, 0.36, 0.22]
RED = [0.62, 0.26, 0.2]
BLUE = [0.3, 0.42, 0.55]
DARK = [0.12, 0.13, 0.15]
SKIN = [0.72, 0.56, 0.44]

entity("Sun", [-4.0, 9.0, -4.0], turned(45.25, 45.0, 0.0) + "[entity.in3d.sun]\nfog = 70.0\n")
hero = entity(
    "Hero",
    [0.0, 0.0, 0.0],
    shape([0.5, 1.35, 0.5], BLUE, "cylinder")
    + "[entity.in3d.trace]\nfrom = [0.0, 0.5, 0.2]\nto = [0.0, 0.3, 1.3]\nreach = 0.25\n[entity.in3d.character]\n"
    + module("Hands", ""),
)
head = entity("Head", [0.0, 1.38, 0.0], shape([0.42, 0.42, 0.42], BLUE, "ball"), hero)
entity("Visor", [0.0, 0.2, 0.17], shape([0.3, 0.1, 0.12], DARK), head)
entity(
    "Camera",
    [0.0, 2.665, -4.347],
    turned(15.0, 0.0, 0.0) + "[entity.in3d.camera]\nangle = 55.0\n[entity.in3d.camera.round]\n",
    hero,
)
block("Ground", [0.0, -1.0, 0.0], [60.0, 1.0, 60.0], GROUND)

group("Crates")
# To pick up and throw: the last is heavy enough to slow him.
for n, (size, heavy) in enumerate([(0.5, 0.3), (0.5, 0.8), (0.7, 0.9), (1.0, 0.9)]):
    loose(f"Crate{n + 1}", [2.2 + 1.1 * n, 0.0, 2.5], [size] * 3, WARM, heavy, tag="Crate")

group("Doorway")
for side, x in [("Left", -2.35), ("Right", 2.35)]:
    block(f"{side}Wall", [x, 0.0, 6.0], [3.3, 2.6, 0.3], STONE)
block("Lintel", [0.0, 2.2, 6.0], [1.4, 0.4, 0.3], STONE)
# It springs shut, and swings either way.
shut = joint("pin", [-0.65, 1.0, 0.0], springs=[0.4, 0.7], limits=[-110.0, 110.0])
loose("Door", [0.0, 0.03, 6.0], [1.3, 2.1, 0.08], WOOD, 0.4, more=shut)

group("Bridge")
HIGH, DEEP, PLANKS = 1.6, 0.6, 12
for name, z in [("NearBank", 4.0), ("FarBank", 4.0 + 4.0 + PLANKS * DEEP)]:
    block(name, [-9.0, 0.0, z], [3.0, HIGH, 4.0], STONE)
block("Slope", [-9.0, 0.0, -0.5], [3.0, HIGH, 5.0], WARM, kind="ramp")
last = None
for n in range(PLANKS):
    hinge = joint("pin", [0.0, 0.05, -DEEP / 2], last, 'about = "x"\n')
    at = [-9.0, HIGH - 0.1, 6.0 + DEEP * (n + 0.5)]
    last = loose(f"Plank{n + 1}", at, [2.0, 0.1, DEEP - 0.04], WOOD, 0.6, more=hinge)
entity("BridgeEnd", [0.0, 0.05, DEEP / 2], joint("pin", [0.0, 0.0, 0.0], None, 'about = "x"\n'), last)

group("Wrecker")
block("Mast", [12.0, 0.0, 6.0], [0.4, 5.0, 0.4], DARK)
block("Boom", [10.5, 5.0, 6.0], [3.8, 0.3, 0.4], DARK)
last = None
for n in range(6):
    ball = joint("ball", [0.0, 0.5, 0.0], last)
    at = [9.0, 4.5 - 0.5 * n, 6.0]
    last = loose(f"Link{n + 1}", at, [0.12, 0.46, 0.12], PALE, 7.0, more=ball)
loose("Ball", [9.0, 1.0, 6.0], [1.0, 1.0, 1.0], DARK, 1.0, kind="ball", more=joint("ball", [0.0, 1.0, 0.0], last))
for row in range(4):
    for n in range(4):
        loose(f"Tin{4 * row + n + 1}", [8.1 + 0.6 * n, 0.5 * row, 8.0], [0.5, 0.5, 0.5], RED, 0.15)

group("Windmill")
block("Tower", [16.0, 0.0, 14.0], [1.6, 5.0, 1.6], PALE)
turns = joint("pin", [0.0, 0.0, 0.0], None, 'about = "z"\n', motor=[50.0, 40.0])
sails = loose("Sails", [16.0, 4.0, 12.9], [0.3, 0.3, 0.3], WOOD, 0.4, more=turns)
for n in range(4):
    entity(
        f"Sail{n + 1}",
        [0.0, 0.0, 0.0],
        turned(0.0, 0.0, 90.0 * n)
        + shape([0.5, 2.6, 0.08], WARM)
        + "[entity.in3d.collider]\nheavy = 0.2\n",
        sails,
    )

group("Moving")
slides = joint("slider", [0.0, 0.0, 0.0], None, limits=[0.0, 3.0], motor=[1.2, 100.0])
loose("Lift", [5.0, 0.02, -7.0], [2.2, 0.2, 2.2], RED, 0.5, more=slides + module("ThereAndBack", "speed = 1.2, seconds = 4.0"))
block("Lookout", [7.7, 0.0, -7.0], [3.0, 3.1, 3.0], STONE)
cart = loose("Cart", [-14.0, 0.5, -10.0], [2.4, 0.3, 1.3], WOOD, 0.8)
for n, (x, z) in enumerate([(0.85, 0.78), (0.85, -0.78), (-0.85, 0.78), (-0.85, -0.78)]):
    # A cylinder on its side: its axle is its own up.
    lying = -90.0 if z > 0 else 90.0
    speed = 400.0 if z > 0 else -400.0
    wheel = joint("wheel", [0.0, 0.1, 0.0], cart, springs=[6.0, 0.7], motor=[speed, 3.0])
    at = [-14.0 + x, 0.4, -10.0 + (0.7 if z > 0 else -0.7)]
    loose(
        f"Wheel{n + 1}", at, [0.8, 0.2, 0.8], DARK, 1.0, (lying, 0, 0), "cylinder",
        wheel + module("ThereAndBack", f"speed = {speed}, seconds = 3.5"), grip=1.0,
    )

group("Gateway")
for side, x in [("Left", -1.7), ("Right", 1.7)]:
    block(f"{side}Post", [x, 0.0, 12.0], [0.6, 4.6, 0.6], STONE)
# Moved by code, and held up by what it can't lift or crush.
entity(
    "Gate",
    [0.0, 0.0, 12.0],
    shape([2.7, 2.2, 0.25], DARK)
    + '[entity.in3d.collider]\n[entity.in3d.body]\nmoves = "by hand"\nstrength = 0.4\n'
    + module("Gate", ""),
)

group("Limp")
for step in range(5):
    block(f"Step{step + 1}", [-4.0, 0.0, -16.0 + 0.9 * step], [5.0, 2.0 - 0.4 * step, 0.9], PALE)


def limp(who, x, y, z):
    """Someone with no strength, their middle at a place."""
    def limb(name, at, size, colour, to, kind="ball", own="", **settings):
        top = [0.0, size[1], 0.0] if name not in ("Chest", "Head") else [0.0, 0.0, 0.0]
        more = "" if to is None else joint(kind, top, to, own, **settings)
        spot = [x + at[0], y + at[1], z + at[2]]
        return loose(f"{who}{name}", spot, size, colour, 0.9, more=more)

    hips = limb("Hips", [0.0, 0.0, 0.0], [0.32, 0.2, 0.2], DARK, None)
    chest = limb("Chest", [0.0, 0.22, 0.0], [0.38, 0.42, 0.22], BLUE, hips, own="swings = 30.0\nstiff = 0.05\n", limits=[-25.0, 25.0])
    limb("Head", [0.0, 0.68, 0.0], [0.2, 0.26, 0.22], SKIN, chest, own="swings = 35.0\nstiff = 0.01\n", limits=[-50.0, 50.0])
    for side, name in [(-1, "Left"), (1, "Right")]:
        upper = limb(f"{name}Arm", [side * 0.27, 0.32, 0.0], [0.1, 0.3, 0.1], BLUE, chest, own="swings = 100.0\nstiff = 0.005\n", limits=[-60.0, 60.0])
        limb(f"{name}Forearm", [side * 0.27, 0.02, 0.0], [0.09, 0.29, 0.09], SKIN, upper, "pin", 'about = "x"\n', limits=[-140.0, 2.0])
        thigh = limb(f"{name}Thigh", [side * 0.1, -0.42, 0.0], [0.14, 0.42, 0.14], DARK, hips, own="swings = 70.0\nstiff = 0.01\n", limits=[-20.0, 20.0])
        limb(f"{name}Shin", [side * 0.1, -0.86, 0.0], [0.11, 0.43, 0.12], DARK, thigh, "pin", 'about = "x"\n', limits=[-2.0, 140.0])


for n, who in enumerate(["Ada", "Bo", "Cy"]):
    limp(who, -5.5 + 1.5 * n, 3.6 + 0.8 * n, -15.8)

with open("main.clevel", "w", encoding="utf-8", newline="\n") as file:
    file.write("\n".join(out))
