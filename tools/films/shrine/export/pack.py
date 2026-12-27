import numpy as np, struct

f = open("roadfolk.bin", "rb")
n, m = np.fromfile(f, "<u4", 2)
v = np.fromfile(f, np.dtype([("p", "<f4", (8,)), ("c", "u1", (4,))]), n)
ix = np.fromfile(f, "<u4", m).reshape(-1, 3)
gnd = np.fromfile(f, "<f4").reshape(151, 151)
classes = v["c"][:, 3]
assert (np.ptp(classes[ix], axis=1) == 0).all()
f = open("shrine.bin", "wb")


def write(g, pts, col, idx):
    f.write(struct.pack("<III", g, len(pts), idx.size))
    a = np.empty(len(pts), v.dtype)
    a["p"] = pts
    a["c"][:, :3] = np.clip(col, 0, 255)
    a["c"][:, 3] = g
    f.write(a.tobytes())
    f.write(idx.astype("<u4").tobytes())
    print(g, len(pts), idx.size // 3)


for g in np.unique(classes):
    sub = ix[classes[ix[:, 0]] == g]
    ids, remap = np.unique(sub.ravel(), return_inverse=True)
    pts = v["p"][ids]
    c = v["c"][ids, :3].astype(float)
    xyz = pts[:, :3]
    nn = pts[:, 3:6]
    print("range", g, xyz.min(0), xyz.max(0), "norm", np.linalg.norm(nn, axis=1).min())
    if g in [13, 14, 2]:
        c *= np.array([1.09, 0.98, 0.926])
    if g == 1:
        c *= np.array([0.88, 0.75, 0.70])
    if g in [23, 5, 17]:
        c *= np.array([1.04, 1.005, 0.51])
    write(int(g), pts, c, remap)
# Ground matches the local game height field. Extend into the mist outside it.
y, x = np.mgrid[-75:76, -75:76]
x = x * 2.0
z = y * 2.0
a = np.arange(x.size).reshape(x.shape)[:-1, :-1].ravel()
i = np.array([a, a + 151, a + 1, a + 1, a + 151, a + 152]).T
h = gnd - 0.065
nx, nz = np.gradient(-h, 2.0)
norms = np.stack([nz, np.ones_like(h), nx], 2)
norms /= np.linalg.norm(norms, axis=2)[:, :, None]
p = np.concatenate([np.stack([x, h, z], 2), norms, np.stack([x, z], 2)], 2)
c = (
    np.array([99, 128, 64])
    * (
        1
        + 0.08 * np.cos(x * 0.26) * np.sin(z * 0.47)
        + 0.055 * np.sin(x * 0.88 + z * 0.75)
    )[:, :, None]
)
write(99, p.reshape(-1, 8), c.reshape(-1, 3), i)
# Include the actual trees and outcrops around the gate.
r = open("grove.bin", "rb")
while hdr := r.read(8):
    n, m = struct.unpack("<II", hdr)
    q = np.fromfile(r, v.dtype, n)
    ii = np.fromfile(r, "<u4", m)
    write(96, q["p"], q["c"][:, :3], ii)
with open("path.bin", "rb") as road:
    n, m = struct.unpack("<II", road.read(8))
    q = np.fromfile(road, v.dtype, n)
    ii = np.fromfile(road, "<u4", m)
    write(97, q["p"], q["c"][:, :3], ii)
f.close()
