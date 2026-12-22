# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy>=2"]
# ///
"""Lay out the six villages and the farms between them.

    uv run tools/place_buildings.py

Run it again after `build_map.py`. The output is plain text and can be edited by
hand; the tests in `crates/world` check the rules the cat relies on:

    village NAME X Z RADIUS   the buildings below it belong to this village
    farms                     the buildings below it stand in open country
    TYPE X Z YAW              one building, its long side along YAW (radians)

World x is east and z is south, in metres from the centre of the map.
"""
import math
import struct
import zlib
from pathlib import Path

import numpy as np

MAP = Path("assets/map/snaefellsnes.ychm")
OUT = Path("assets/map/buildings.txt")

# Width and length on the ground. Heights live in `crates/world/src/buildings.rs`.
SIZE = {"turf": (5.0, 9.0), "house": (8.0, 12.0), "hut": (4.5, 6.5), "church": (8.0, 15.0), "cottage": (4.6, 7.0)}
# Two buildings either touch, as the gables of one farm, or leave room for the cat.
GAP = 6.5

# name, centre, streets, lots along a street, street spacing, lot spacing, kinds
VILLAGES = [
    ("Olafsvik", (-4755, -5505), 6, 11, 25, 17, ["house", "house", "turf", "hut"]),
    ("Hellissandur", (-12868, -8227), 8, 10, 17, 12.5, ["hut", "hut", "hut", "turf"]),
    ("Arnarstapi", (-1939, 9030), 4, 6, 34, 27, ["farm", "house", "turf"]),
    ("Hellnar", (-3113, 11038), 3, 6, 24, 18, ["turf", "hut", "farm"]),
    ("Budir", (10023, 3905), 2, 4, 30, 24, ["house", "house", "hut"]),
    ("Grundarfjordur", (16509, -7104), 4, 4, 75, 70, ["farm", "farm", "house"]),
]


class Land:
    def __init__(self, path):
        data = path.read_bytes()
        _, self.w, self.h, self.cell, step = struct.unpack("<IIIff", data[4:24])
        raw = np.frombuffer(zlib.decompress(data[24:]), np.uint8)
        n = self.w * self.h
        delta = raw[:n].astype(np.uint16) | (raw[n:].astype(np.uint16) << 8)
        self.dem = (np.cumsum(delta.reshape(self.h, self.w), axis=1, dtype=np.uint64) & 0xFFFF) * step

    def height(self, x, z):
        u, v = x / self.cell + self.w / 2, z / self.cell + self.h / 2
        c, r = int(math.floor(u)), int(math.floor(v))
        if not (0 <= c < self.w - 1 and 0 <= r < self.h - 1):
            return 0.0
        a, b = u - c, v - r
        d = self.dem
        return ((d[r, c] * (1 - a) + d[r, c + 1] * a) * (1 - b)
                + (d[r + 1, c] * (1 - a) + d[r + 1, c + 1] * a) * b)

    def ring(self, x, z, radius):
        return [self.height(x + radius * math.cos(a), z + radius * math.sin(a))
                for a in np.linspace(0, math.tau, 12, endpoint=False)]

    def fit_to_build(self, x, z, radius, slope):
        around = self.ring(x, z, radius) + self.ring(x, z, radius + 20)
        return min(around) > 1.5 and max(around) - min(around) < slope * 2 * (radius + 20)

    def downhill(self, x, z, reach=60):
        dx = self.height(x - reach, z) - self.height(x + reach, z)
        dz = self.height(x, z - reach) - self.height(x, z + reach)
        return math.atan2(dz, dx)


def along(yaw):
    """The way a building of this yaw points, as the cat's heading is measured."""
    return -math.sin(yaw), -math.cos(yaw)


def unit(kind, x, z, yaw, rng):
    """One plot: a single building, or a farm's row of gables with a shed behind."""
    if kind != "farm":
        return [(kind, x, z, yaw)]
    fx, fz = along(yaw)
    sx, sz = -fz, fx
    gables = int(rng.integers(3, 5))
    out = [("turf", x + sx * 5.0 * (i - (gables - 1) / 2), z + sz * 5.0 * (i - (gables - 1) / 2), yaw)
           for i in range(gables)]
    if rng.random() < 0.6:
        out.append(("hut", x - fx * 16, z - fz * 16, yaw + math.pi / 2))
    return out


def corners(b):
    kind, x, z, yaw = b
    w, l = SIZE[kind]
    fx, fz = along(yaw)
    return [(x + fx * l / 2 * i - fz * w / 2 * j, z + fz * l / 2 * i + fx * w / 2 * j)
            for i, j in ((-1, -1), (-1, 1), (1, 1), (1, -1))]


def gap(a, b):
    """The distance between two footprints (0 if they overlap)."""
    pa, pb = corners(a), corners(b)

    def to_edges(points, poly):
        best = 1e9
        for px, pz in points:
            for (ax, az), (bx, bz) in zip(poly, poly[1:] + poly[:1]):
                ex, ez = bx - ax, bz - az
                t = max(0, min(1, ((px - ax) * ex + (pz - az) * ez) / (ex * ex + ez * ez)))
                best = min(best, math.hypot(px - ax - ex * t, pz - az - ez * t))
        return best

    def split(p, q):
        for (ax, az), (bx, bz) in zip(p, p[1:] + p[:1]):
            nx, nz = az - bz, bx - ax
            u = [x * nx + z * nz for x, z in p]
            v = [x * nx + z * nz for x, z in q]
            if max(u) < min(v) or max(v) < min(u):
                return True
        return False

    if not (split(pa, pb) or split(pb, pa)):
        return 0.0
    return min(to_edges(pa, pb), to_edges(pb, pa))


def try_add(placed, plot, land, slope):
    for b in plot:
        if not land.fit_to_build(b[1], b[2], 10, slope):
            return False
        if any(math.hypot(b[1] - o[1], b[2] - o[2]) < 40 and gap(b, o) < GAP for o in placed):
            return False
    placed.extend(plot)
    return True


def village(land, rng, name, centre, streets, lots, street, lot, kinds):
    cx, cz = centre
    down = land.downhill(cx, cz)
    ax, az = -math.sin(down), math.cos(down)  # streets run along the slope
    dx, dz = math.cos(down), math.sin(down)
    placed = []
    if name == "Olafsvik":
        try_add(placed, [("church", cx, cz, math.atan2(-dx, -dz))], land, 0.2)
    for s in range(streets):
        for l in range(lots):
            if rng.random() < 0.12:
                continue
            u = (l - (lots - 1) / 2 + 0.35 * (s % 2)) * lot + rng.uniform(-1.5, 1.5)
            v = (s - (streets - 1) / 2) * street + rng.uniform(-2, 2) + 6 * math.sin(u / 45)
            x, z = cx + ax * u + dx * v, cz + az * u + dz * v
            facing = math.atan2(-dx, -dz) + rng.uniform(-0.14, 0.14)
            if rng.random() < 0.25:
                facing += math.pi / 2
            try_add(placed, unit(kinds[rng.integers(len(kinds))], x, z, facing, rng), land, 0.2)
    radius = max(math.hypot(b[1] - cx, b[2] - cz) for b in placed) + 25
    return placed, radius


# The lit houses with names on the list (`HOUSES` in `crates/world/src/night.rs`).
# The game draws them as timber fronts, so they stay houses and stay put.
LIT = [
    (-4746.61, -5419.39), (-4758.45, -5469.28), (-4804.78, -5540.08), (-4699.2, -5527.61),
    (-12807.73, -8225.44), (-12808.53, -8191.18), (-1894.43, 9066.21), (-2000.55, 9083.24),
    (-3111.22, 11014.78), (10032.46, 3913.84), (16466.48, -7128.05), (16574.4, -7088.2),
]


def lit(b):
    return any(math.hypot(b[1] - x, b[2] - z) < 0.01 for x, z in LIT)


def loosen(placed, land, rng):
    """Knock the plots out of line: a fishing village was never surveyed. Gables and
    long sides both face the sea. Farm gables, the church and the lit houses stay."""
    for i, b in enumerate(placed):
        if b[0] in ("turf", "church") or any(math.hypot(b[1] - x, b[2] - z) < 25 for x, z in LIT):
            continue
        for _ in range(8):
            turn = rng.uniform(-0.5, 0.5) + (math.pi / 2 if rng.random() < 0.3 else 0)
            new = (b[0], b[1] + rng.uniform(-4, 4), b[2] + rng.uniform(-4, 4), b[3] + turn)
            others = placed[:i] + placed[i + 1:]
            if land.fit_to_build(new[1], new[2], 10, 0.2) and all(
                    math.hypot(new[1] - o[1], new[2] - o[2]) >= 40 or gap(new, o) >= GAP for o in others):
                placed[i] = new
                break


def main():
    land = Land(MAP)
    rng = np.random.default_rng(24)
    lines = ["# Made by tools/place_buildings.py. See there for the format."]
    circles = []
    jitter = np.random.default_rng(1900)
    houses = 0
    write = lambda b: lines.append(f"{b[0]} {b[1]:.2f} {b[2]:.2f} {b[3] % math.tau:.3f}")
    for v in VILLAGES:
        placed, radius = village(land, rng, *v)
        circles.append((*v[1], radius))
        lines.append(f"\nvillage {v[0]} {v[1][0]} {v[1][1]} {radius:.0f}")
        loosen(placed, land, jitter)
        for b in placed:
            if lit(b):
                b = ("house", *b[1:])
            elif b[0] == "house":
                # Few could afford a merchant's two floors.
                houses += 1
                if houses % 5:
                    b = ("cottage", *b[1:])
            write(b)
        print(f"{v[0]:15} {len(placed):3} buildings, radius {radius:.0f} m")

    # Farms: on flat low ground, near enough together that a sprint always has
    # another one coming, and never inside a village's braking distance.
    lines.append("\nfarms")
    farms = []
    half = (land.w * land.cell / 2 - 500, land.h * land.cell / 2 - 500)
    for _ in range(60000):
        x, z = rng.uniform(-half[0], half[0]), rng.uniform(-half[1], half[1])
        if not 4 < land.height(x, z) < 140 or not land.fit_to_build(x, z, 25, 0.13):
            continue
        if any(math.hypot(x - cx, z - cz) < r + 700 for cx, cz, r in circles):
            continue
        if any(math.hypot(x - fx, z - fz) < 650 for fx, fz in farms):
            continue
        yaw = land.downhill(x, z)
        yaw = math.atan2(-math.cos(yaw), -math.sin(yaw)) + rng.uniform(-0.4, 0.4)
        placed = []
        if try_add(placed, unit("farm", x, z, yaw, rng), land, 0.2):
            farms.append((x, z))
            for b in placed:
                write(b)
    print(f"{len(farms)} farms")
    OUT.write_text("\n".join(lines) + "\n")


main()
