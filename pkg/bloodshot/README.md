# Bloodshot geometry for Roadfolk

Use this package to model a smooth shell with a controlled ridge, or cut a hole through
a solid. It runs on the CPU in Blood 0.0.30, including Wasm. It needs no separate
installation. The [live3d adapter](../live3d/bloodshot.blood) feeds the same indexed
mesh into the map baker and the walk. For armour, branches and other tapered
forms, start with [Roadfolk's Z-up loft kit](../live3d/API.md#sculpted-forms).
For cloth, split UV seams and colour along ridges, see the
[sheet and tint example](../live3d/API.md#open-sheets-and-painted-folds).

## Start with a cage

In a `live3d` builder, shape a few large quads and preview the silhouette before
adding detail. This block has a crease along one lower edge.

```blood
let cage = bloodshot.QuadMesh.box(bloodshot.v3(4.0, 2.0, 3.0))
cage.crease(0, 1, 1.0)
let mesh = cage.subdivide(2).to_mesh(70.0)
g.bloodshot_mesh(.Limestone, 1.0, math.Vec3.Z, mesh)
```

- Bloodshot uses **Y up**. Give the cage width, height and depth in model units.
  The adapter rotates positions and normals to `(x, -z, y)`, then adds the Z-up
  Roadfolk origin to positions. Keep counter-clockwise winding.
- For a custom cage, use `push_vertex` with UVs and `push_quad` with four indices.
  Inspect the [box vertex order](quad_mesh.blood) before creasing a stock box.
  Crease weight 1 keeps the edge sharp for one pass. Each pass quadruples the
  number of quads. Two passes turn a six-face box into 192 triangles.
- The angle passed to `to_mesh` controls shading. Smaller angles split more normals.
  Use 180 degrees for smooth shading. Subdivision can pull corners inward, so
  check the resulting bounds and contact with the ground.
- Each nonempty mesh gets one ink ID and one Roadfolk material. Use `g.one_part`
  to group adjacent meshes. The adapter carries through UVs. Supply model-scale
  UVs for directional grain. The stock box and solid mesher use normalized UVs.
- Use shared vertices on props and buildings. The [animal painter](../walk/animals.blood)
  assigns labels by counting unshared corners in a fixed order. A sculpt using
  shared vertices there would need new labels. For a building, inspect the
  grass at its feet as [greenery placement](../live3d/kit_greenery.blood) uses
  the first normal of each triangle to identify vertical faces.

## Cut a solid

The [GPU test](../bake/bloodshot_tests.blood) builds a limestone panel on an oak
plinth. It pushes a box and a cylinder, then uses `SmoothSubtract` to round the
lip of the hole. The same postfix format supports unions, intersections, smooth
blends and hollow shells. The 14 × 14 × 6 grid produces 4,776 stone triangles.
The plinth adds 192, for a combined 2,486 vertices and 4,968 triangles.

Keep the surface inside the sampling bounds. The box radius extends each half-size
outward, so leave space for it on all axes. Set the three grid dimensions to
match the proportions of the model and give `SdfGrid3D.max_tris` an explicit
budget. A grid that's too coarse can close a narrow opening. A dense grid can
cost more triangles than a whole building. Handle `bloodshot.Error` at the
builder boundary and inspect its `message`. Generate a mesh once per variant
and reuse it wherever possible.

## Check the result

Run from the repository root. The GPU test saves the panel to
`/tmp/bake-bloodshot.png`. During modelling, run just the adapter tests with
`tools/blood test live3d -k Bloodshot`. For the full geometry and integration checks run

```sh
tools/blood test -k Bloodshot
tools/blood test --release -k Bloodshot
```

The tests cover topology, triangle limits, winding, materials, ink groups,
roof height, walk occlusion and a native GPU bake. For a game asset, also
check its [turntable, parts and gameplay views](../../docs/art-review.md).
Use [`tools/mesh-report`](../../docs/art-review.md#compare-mesh-data-before-and-after-an-edit)
to compare mesh data across revisions or verify that a tint changed only RGB.

## Source and updates

Vendored from [Anomaly Bloodshot at d38ad2d](https://github.com/anomalyco/bloodshot/tree/d38ad2d78d4d852b6efe1e6a5ff682a4772ab0db/src/geometry)
under the included [MIT license](LICENSE). Keep the copyright and license with
copies of the code. This `dev` revision uses Blood 0.0.29 and
retains the selected geometry from [v0.1.2](https://github.com/anomalyco/bloodshot/releases/tag/v0.1.2).
This package has no studio runtime, GPU host or film dependencies.

| Local file | Upstream source under `src/geometry/` | Local changes |
| --- | --- | --- |
| [quad_mesh.blood](quad_mesh.blood) | `mesh/quad_mesh.blood` | Unchanged |
| [mesh.blood](mesh.blood) | `mesh/transform3d.blood`, `mesh/mesh3d.blood`, `mesh/mesh3d_ops.blood`, `mesh/displace3d.blood` | Selected vector, mesh and edge helpers (including `EDGE_CHAIN_CAP` and `edge_bucket_cap`) plus a local dot product |
| [normals.blood](normals.blood) | `mesh/mesh3d_hardsurface.blood` | Position clustering and crease normals only |
| [sdf3d.blood](sdf3d.blood) | `sdf/sdf3d.blood` | Local error type and constructor in place of studio diagnostics |
| [sdf3d_mesh.blood](sdf3d_mesh.blood) | `sdf/sdf3d_mesh.blood`, `sdf/sdf3d_mc.blood` | Same local diagnostics; only `SDF_NO_VERT` from the marching cubes file |

When updating, compare these files against the pinned revision, reapply the local
changes, update the source link and rerun the geometry and full game suites.
