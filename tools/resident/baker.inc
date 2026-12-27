
// Appended only to the throwaway copy of bake.blood. A pose is the unit of submission;
// the base computes shadow and sky maps once, which its animation frames reuse.
priv struct Product {
    model: live3d.Model
    camera: Camera
    points: Vec<math.Vec3>
    frames: Vec<Frame> = []
}

priv fn submit_pose(geo: live3d.Geo, params: [f32], camera: Camera, surface: bool) -> Frame needs { platform.Gpu } {
    let n = if platform.Gpu.experiment() == 2 { 0 } else { camera.w * camera.h * 4 }
    let rgba: Vec<u8> = Vec.filled(n, 0)
    let map: Vec<u8> = Vec.filled(if surface { n } else { 0 }, 0)
    platform.Gpu.pose(packed(geo), geo.indices, params, mut rgba, mut map)
    Frame { rgba, surface_rgba: if surface { .Some(map) } else { .None } }
}

priv fn resident(move model: live3d.Model, sky: [math.Vec3]) -> BakedSprite needs { platform.Gpu } {
    let points = positions(model.geo)
    let camera = fit_camera(points)
    let sun = live3d.unit3(live3d.SUN)
    let (p, strength) = model.lamp ?? (math.Vec3.ZERO, 0.0)
    let surface = !model.silhouette_shadow
    let params: Vec<f32> = [camera.w.to_f32(), camera.h.to_f32(), camera.depth, if model.fine { 1.0 } else { 0.0 },
        sun.x, sun.y, sun.z, if surface { 1.0 } else { 0.0 }, p.x, p.y, p.z, strength]
    for v in columns(camera.matrix) { params.push(v) }
    for v in columns(fit(points, live3d.SUN, 1.0).0) { params.push(v) }
    for d in sky {
        for v in columns(fit(points, d, 1.0).0) { params.push(v) }
    }
    for d in sky {
        params.push(d.x)
        params.push(d.y)
        params.push(d.z)
        params.push(0.0)
    }
    let base = submit_pose(model.geo, params, camera, surface)
    let frames: Vec<Frame> = []
    if model.spin is .Some(spin) {
        for i in 0..live3d.SPIN_FRAMES {
            let angle = spin.cycle * i.to_f32() / live3d.SPIN_FRAMES.to_f32()
            frames.push(submit_pose(model.geo.turned(spin, angle), [], camera, surface))
        }
    } else {
        for pose in model.poses { frames.push(submit_pose(pose, [], camera, surface)) }
    }
    let product = Product { model, camera, points, frames }
    finish_product(move product, move base)
}
