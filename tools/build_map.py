# /// script
# requires-python = ">=3.11"
# dependencies = ["rasterio>=1.4", "numpy>=2"]
# ///
"""Cut western Snaefellsnes out of IslandsDEM and pack it for the game.

    uv run tools/build_map.py

Only the window we need is read over HTTP (not the whole 686 MB file). The grid
is kept in the source projection (ISN2016 / Lambert 2016, EPSG:8088) so nothing
is resampled. Grid north is a few degrees off true north here; the angle is
printed and should be used when the sun is placed.

Output, little endian:
    magic "YCHM", u32 version, u32 width, u32 height, f32 cell metres,
    f32 height step metres, then a zlib stream holding width*height u16 heights.
    Row 0 is the north edge. Each row is delta coded (wrapping), then all low
    bytes are stored before all high bytes, which compresses far better.

Data: IslandsDEM v1.0, National Land Survey of Iceland, CC BY 4.0.
"""
import math
import struct
import zlib
from pathlib import Path

import numpy as np
import rasterio
from rasterio.warp import transform
from rasterio.windows import Window

URL = "https://ftp.lmi.is/gisdata/raster/IslandsDEMv1.0_20x20m_isn2016_zmasl.tif"
CRS = "EPSG:8088"
WIDTH, HEIGHT = 3072, 2048  # 61.4 x 41.0 km at 20 m
CENTRE = (-23.60, 64.85)
STEP = 0.025  # metres per u16 step: reaches 1638 m, the summit is 1446 m
OUT = Path(__file__).parent.parent / "assets/map/snaefellsnes.ychm"
VILLAGES = {
    "Olafsvik": (-23.709, 64.894), "Hellissandur": (-23.884, 64.915),
    "Arnarstapi": (-23.627, 64.768), "Hellnar": (-23.645, 64.751),
    "Budir": (-23.385, 64.822), "Grundarfjordur": (-23.263, 64.924),
    "Snaefellsjokull": (-23.776, 64.808),
}


def project(lon, lat):
    xs, ys = transform("EPSG:4326", CRS, [lon], [lat])
    return xs[0], ys[0]


def main():
    env = dict(GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", GDAL_HTTP_MERGE_CONSECUTIVE_RANGES="YES")
    with rasterio.Env(**env), rasterio.open(f"/vsicurl/{URL}") as src:
        print("source", src.width, src.height, src.res, src.dtypes, "nodata", src.nodata, src.crs)
        cell = src.res[0]
        row, col = src.index(*project(*CENTRE))
        win = Window(col - WIDTH // 2, row - HEIGHT // 2, WIDTH, HEIGHT)
        dem = src.read(1, window=win, boundless=True, masked=True).filled(0).astype(np.float64)
        west, north = src.window_transform(win) * (0, 0)

    dem = np.where(np.isfinite(dem) & (dem > 0) & (dem < 2200), dem, 0.0)
    print(f"max {dem.max():.1f} m, sea {np.mean(dem == 0):.0%}")
    x0, y0 = project(*CENTRE)
    x1, y1 = project(CENTRE[0], CENTRE[1] + 0.1)
    print(f"true north is {math.degrees(math.atan2(x1 - x0, y1 - y0)):+.2f} deg clockwise of grid north")
    for name, pos in VILLAGES.items():
        x, y = project(*pos)
        c, r = (x - west) / cell, (north - y) / cell
        wx, wz = (c - WIDTH / 2) * cell, (r - HEIGHT / 2) * cell
        print(f"{name:16} world x {wx:8.0f} z {wz:8.0f}  ground {dem[int(r), int(c)]:7.1f} m")

    q = np.round(dem / STEP).astype(np.uint16)
    delta = q.copy()
    delta[:, 1:] = q[:, 1:] - q[:, :-1]
    planes = (delta & 0xFF).astype(np.uint8).tobytes() + (delta >> 8).astype(np.uint8).tobytes()
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(b"YCHM" + struct.pack("<IIIff", 1, WIDTH, HEIGHT, cell, STEP) + zlib.compress(planes, 9))
    print(f"wrote {OUT} ({OUT.stat().st_size / 1e6:.2f} MB)")


if __name__ == "__main__":
    main()
