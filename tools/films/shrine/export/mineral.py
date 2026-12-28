import numpy as np
from scipy.ndimage import map_coordinates
from scipy.spatial import cKDTree

# Tiling mineral pigment for the shrine's slanting beds, flakes and small pits.
s = 512
rng = np.random.default_rng(4113)
y, x = np.mgrid[:s, :s] / s


def field(k, l, px=x, py=y):
    return map_coordinates(
        rng.normal(size=(k, l)), [py * k, px * l], order=1, mode="grid-wrap"
    )


def ramp(q):
    return np.clip(q, 0, 1)


a = field(8, 7)
b = field(26, 12, x, y + 0.017 * a)
c = field(63, 59)
dust = field(165, 165)
d, _ = cKDTree(rng.random((55, 2)), boxsize=1).query(np.stack([x, y], 2), k=2)
e = d[:, :, 1] - d[:, :, 0]
t = 0.882 + 0.045 * a + 0.045 * b + 0.024 * c + 0.018 * dust
t += 0.049 * ramp(0.69 * b + 0.65 * c + 0.16 * dust - 0.08)
t -= 0.25 * ramp(1.0 - e * 212) * ramp(b * 0.3 + 0.4 * c + 0.24)
t -= 0.17 * ramp(2 * (c + 0.6 * dust - 1.6))
t += 0.055 * ramp(2 * (b + 0.52 * c - 1.2))
out = np.full((s, s, 4), 255, "u1")
out[:, :, :3] = np.clip(t[:, :, None] * 255, 0, 255).astype("u1")
out.tofile("mineral.rgba")
