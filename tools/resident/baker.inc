
// Only in the experiment Wasm. One active rig; pending sprites are private until
// every pose has been collected. No pointer into Wasm survives a submission.
priv const GL_PIPE: u32 = 3
priv const GPU_PIPE: u32 = 4

priv struct Product {
    model: live3d.Model
    camera: Camera
    points: Vec<math.Vec3>
    frames: Vec<Frame> = []
    params: Vec<f32> = []
    base: Option<Frame> = .None
}

priv fn empty_pose(surface: bool) -> Frame {
    Frame { rgba: [], surface_rgba: if surface { .Some([]) } else { .None } }
}

priv fn submit_pose(geo: live3d.Geo, params: [f32], camera: Camera, surface: bool) -> Frame needs { platform.Gpu } {
    let n = if platform.Gpu.experiment() == 1 { camera.w * camera.h * 4 } else { 0 }
    let rgba: Vec<u8> = Vec.filled(n, 0)
    let map: Vec<u8> = Vec.filled(if surface { n } else { 0 }, 0)
    platform.Gpu.pose(packed(geo), geo.indices, params, mut rgba, mut map)
    Frame { rgba, surface_rgba: if surface { .Some(map) } else { .None } }
}

priv fn product(move model: live3d.Model) -> Product {
    let points = positions(model.geo)
    let camera = fit_camera(points)
    let sun = live3d.unit3(live3d.SUN)
    let (p, strength) = model.lamp ?? (math.Vec3.ZERO, 0.0)
    let params: Vec<f32> = [camera.w.to_f32(), camera.h.to_f32(), camera.depth, if model.fine { 1.0 } else { 0.0 },
        sun.x, sun.y, sun.z, if model.silhouette_shadow { 0.0 } else { 1.0 }, p.x, p.y, p.z, strength]
    for v in columns(camera.matrix) { params.push(v) }
    for v in columns(fit(points, live3d.SUN, 1.0).0) { params.push(v) }
    Product { model, camera, points, params }
}

// Give Studio a budget check between groups of camera fits, individual poses
// and the CPU ground shadow. Only the base refreshes the 25 lighting maps.
priv fn Product.advance_gpu(mut job: Product, sky: [math.Vec3]) -> bool needs { platform.Gpu } {
    let surface = !job.model.silhouette_shadow
    if job.base.is_none() {
        let start = (job.params.len() - 44) / 16
        if start < sky.len() {
            for i in start..std.num.min(start + AO_STEP, sky.len()) {
                for v in columns(fit(job.points, sky[i], 1.0).0) { job.params.push(v) }
            }
            return false
        }
        for d in sky {
            job.params.push(d.x)
            job.params.push(d.y)
            job.params.push(d.z)
            job.params.push(0.0)
        }
        job.base = .Some(submit_pose(job.model.geo, job.params, job.camera, surface))
        return false
    }
    let i = job.frames.len()
    if job.model.spin is .Some(spin) {
        if i == live3d.SPIN_FRAMES { return true }
        let angle = spin.cycle * i.to_f32() / live3d.SPIN_FRAMES.to_f32()
        job.frames.push(submit_pose(job.model.geo.turned(spin, angle), [], job.camera, surface))
    } else {
        if i == job.model.poses.len() { return true }
        job.frames.push(submit_pose(job.model.poses[i], [], job.camera, surface))
    }
    false
}

priv fn resident(move model: live3d.Model, sky: [math.Vec3]) -> BakedSprite needs { platform.Gpu } {
    let job = product(move model)
    while !job.advance_gpu(sky) {}
    let base = std.mem.take(mut job.base) ?? empty_pose(false)
    finish_product(move job, move base)
}

priv fn receive_pose(s: BakedSprite, path: u32) -> Frame needs { platform.Gpu } {
    let w = s.width.to_u64()
    let h = s.height.to_u64()
    let surface = s.surface_rgba.is_some()
    if path == GL_PIPE {
        let image: Vec<u8> = Vec.filled(w * h * 16, 0)
        let ids: Vec<u8> = Vec.filled(w * h * 16, 0)
        platform.Gpu.collect(mut image, mut ids)
        return painted(move image, ids, w * 2, h * 2, s.extent, s.thin, surface)
    }
    let rgba: Vec<u8> = Vec.filled(w * h * 4, 0)
    let map: Vec<u8> = Vec.filled(if surface { w * h * 4 } else { 0 }, 0)
    platform.Gpu.collect(mut rgba, mut map)
    Frame { rgba, surface_rgba: if surface { .Some(map) } else { .None } }
}

priv fn ModelBank.receive(mut bank: ModelBank, path: u32) needs { platform.Gpu } fails { platform.Error } {
    let key = bank.order[bank.sprites.len()]
    let .Some(s) = bank.pending.remove(key) else {
        fail platform.Error { kind: .Argument, message: "Missing pending $key" }
    }
    let frame = receive_pose(s, path)
    if bank.collected == 0 {
        s.rgba = frame.rgba
        s.surface_rgba = frame.surface_rgba
    } else { s.frames[bank.collected - 1] = move frame }
    if bank.collected == s.frames.len() {
        bank.collected = 0
        bank.complete(key, move s)
    } else {
        bank.collected += 1
        bank.pending.insert(key, move s)
    }
}
