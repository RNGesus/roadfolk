"""Build ONE instrumented release Wasm for both arms. Never patch the game tree."""
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / 'target/resident'


def change(path, old, new):
    p = work / path
    source = p.read_text()
    if source.count(old) != 1:
        raise ValueError(f'Experiment needs rebasing: {path}: {old}')
    p.write_text(source.replace(old, new))


OUT.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(dir=OUT) as directory:
    work = Path(directory)
    for folder in ('apps', 'pkg'):
        shutil.copytree(ROOT / folder, work / folder)
    for name in ('workspace.blood', 'package.lock'):
        shutil.copy(ROOT / name, work)

    change('pkg/platform/gpu.blood', 'pub extern service Gpu {', '''pub extern service Gpu {
    pub fn yield_bake() -> u32 = "rf_yield_bake"
    pub fn frozen() -> u32 = "rf_frozen"
    pub fn ready() -> u32 = "rf_ready"
    pub fn wait_pose() = "rf_wait_pose"
    pub fn collect(mut colour: [u8], mut other: [u8]) = "rf_collect"
    pub fn experiment() -> u32 = "rf_experiment"
    pub fn batch() -> u32 = "rf_batch"
    pub fn mark(stage: u32, count: u32) = "rf_mark"
    pub fn label(key: [u8], shrink: u32) = "rf_label"
    pub fn shade(pixels: [u8]) = "rf_shade"
    pub fn reference(w: u32, h: u32, ids: [u8], rgba: [u8], surface: [u8]) = "rf_reference"
    pub fn pose(vertices: [LitVertex], indices: [u32], params: [f32], mut rgba: [u8], mut surface: [u8]) = "rf_pose"''')
    # Share the game's exact vertex packing and sprite metadata / ground shadow generation.
    rig = 'pkg/bake/rig.blood'
    upload = (work / rig).read_text().split('priv fn upload(')[1].split('\n')[0]
    change(rig, 'priv fn upload(' + upload, 'priv fn packed(geo: live3d.Geo) -> Vec<platform.LitVertex> {')
    change(rig, '    let vb = ctx.create_lit_vertex_buffer', '''    vertices
}

priv fn upload(''' + upload + '''
    let vertices = packed(geo)
    let vb = ctx.create_lit_vertex_buffer''')
    bake = 'pkg/bake/bake.blood'
    # The PBO control defers the exact same Blood post pass until collection.
    change(bake, 'pub struct BakedSprite {', '''pub struct BakedSprite {
    pub extent: f32 = 0.0
    pub thin: bool = false''')
    change(bake, '        width: camera.w.to_u32(), height:',
           '        extent: camera.depth, thin: job.model.fine, width: camera.w.to_u32(), height:')
    change(bake, '    let fine = job.model.fine', '''    if platform.Gpu.experiment() == GL_PIPE { return empty_pose(!job.model.silhouette_shadow) }
    painted(move image, ids, sw, sh, camera.depth, job.model.fine, !job.model.silhouette_shadow)
}

priv fn painted(move image: Vec<u8>, ids: [u8], sw: u64, sh: u64, extent: f32, fine: bool, surface: bool) -> Frame needs { platform.Gpu } {''')
    change(bake, 'ids, sw, sh, camera.depth, if fine', 'ids, sw, sh, extent, if fine')
    change(bake, 'camera.w, camera.h, 0.45', 'sw / 2, sh / 2, 0.45')
    change(bake, 'camera.w, camera.h, if fine', 'sw / 2, sh / 2, if fine')
    change(bake, 'if job.model.silhouette_shadow { .None } else { .Some(surface_map',
           'if !surface { .None } else { .Some(surface_map')
    change(bake, '    Frame { rgba, surface_rgba }', '''    if surface_rgba is .Some(map) { platform.Gpu.reference((sw / 2).to_u32(), (sh / 2).to_u32(), ids, rgba, map) }
    else { platform.Gpu.reference((sw / 2).to_u32(), (sh / 2).to_u32(), ids, rgba, []) }
    Frame { rgba, surface_rgba }''')
    change(bake, 'priv fn assemble(move job: BakeJob,', '''priv fn assemble(move job: BakeJob, move base: Frame) -> BakedSprite {
    let product = Product { model: job.model, camera: job.camera, points: job.points, frames: job.frames }
    finish_product(move product, move base)
}

priv fn finish_product(move job: Product,''')
    catalog = 'pkg/bake/catalog.blood'
    with (work / catalog).open('a') as f:
        f.write((HERE / 'baker.inc').read_text())
    change(catalog, 'queue_for_world(mut bank: ModelBank, world: sim.World)',
           'queue_for_world(mut bank: ModelBank, world: sim.World, batch: u32 = 0)')
    change(catalog, '    bank.queue_all_buildings(world.hq_size())', '''    if batch == 3 {
        enqueue(mut bank, .Castle)
        return
    }
    if batch == 2 {
        enqueue(mut bank, .Building(.Well))
        return
    }
    bank.queue_all_buildings(world.hq_size())''')
    change(catalog, '    priv baker: Baker', '''    priv baker: Baker
    priv active: Option<Product> = .None
    priv pending: Map<ModelKey, BakedSprite> = Map.new()
    priv collected: u64 = 0''')
    change(catalog, 'bank.sprites.len() + (if bank.baker.busy()',
           'bank.sprites.len() + bank.pending.len() + (if bank.baker.busy() || bank.active.is_some()')
    change(catalog, '        let i = bank.sprites.len()', '''        let path = platform.Gpu.experiment()
        let pipe = path == GPU_PIPE || path == GL_PIPE
        if pipe && platform.Gpu.yield_bake() != 0 { return false }
        let i = bank.sprites.len() + bank.pending.len()
        if !bank.pending.is_empty() {
            let full = bank.pending.len() == 3 || i == bank.order.len()
            let ready = platform.Gpu.ready() != 0
            if full || ready {
                if !ready {
                    // Give Studio the remainder of this slice for figures. Only the
                    // offline batch may suspend Wasm for a map or block on a PBO.
                    if platform.Gpu.batch() == 0 { return false }
                    platform.Gpu.wait_pose()
                }
                bank.receive(path)?
                continue
            }
        }''')
    change(catalog, '        let building = reuse', '''        if std.mem.take(mut bank.active) is .Some(job) {
            if job.advance_gpu(bank.baker.rig.sky) {
                let base = empty_pose(!job.model.silhouette_shadow)
                bank.pending.insert(key, finish_product(move job, move base))
            } else { bank.active = .Some(job) }
            continue
        }
        let building = reuse''')
    change(catalog, '            // Drop oversized targets', '''            let shrink = i > 0 && priority(key) >= 4 && priority(key) != priority(bank.order[i - 1])
            platform.Gpu.label("$key", if shrink { 1 } else { 0 })
            if path == GPU_PIPE {
                bank.active = .Some(product(move model))
                continue
            }
            if path != 0 && !pipe {
                let sprite = resident(move model, bank.baker.rig.sky)
                bank.complete(key, move sprite)
                continue
            }
            // Drop oversized targets''')
    change(catalog, '            if building {', '''            if pipe {
                bank.pending.insert(key, move sprite)
                continue
            }
            if building {''')
    studio = 'apps/native/studio.blood'
    change(studio, 'st.bank.queue_for_world(g.world)', 'st.bank.queue_for_world(g.world, platform.Gpu.batch())')
    change(studio, 'if lineup { SHEET_W }', 'if lineup || platform.Gpu.batch() != 0 { SHEET_W }')
    for src in ('rgba', 'map'):
        pad = f'pad(w, h, {src}, mut m.scratch)'
        change(studio, pad, f'platform.Gpu.mark(3, 0)\n        {pad}\n        platform.Gpu.mark(4, 0)')
    change(studio, '    let until = platform.now_ns()', '''    if platform.Gpu.batch() != 0 {
        if platform.Gpu.batch() == 1 {
            let kinds: Set<sim.RuinKind> = Set.new()
            for r in w.ruins.all() { let _ = kinds.insert(r.kind) }
            for kind in sim.RUIN_KINDS {
                if !kinds.contains(kind) { st.bank.want_ruin(bake.RuinKey { kind, variant: 0, turn: 0 }) }
            }
            st.bank.queue_all_buildings(.Large)
        }
        platform.Gpu.mark(0, st.bank.progress().1)
        st.bank.finish_baking(mut ctx)?
        for key in st.bank.take_ready() {
            let .Some(s) = st.bank.get(key) else { fail platform.Error { kind: .Argument, message: "Missing sprite" } }
            if platform.Gpu.experiment() == 2 {
                if s.shadow is .Some(shade) { platform.Gpu.shade(shade.pixels) }
            } else if !st.sheet.file_model(ctx, mut art, key, s)? {
                fail platform.Error { kind: .Argument, message: "Sheet overflow" }
            }
        }
        ctx.check()?
        platform.Gpu.mark(1, st.bank.progress().0)
        return
    }
    let until = platform.now_ns()''')
    change(studio, '    art.progress = (ready', '''    if !st.is_working(art) { platform.Gpu.mark(2, ready) }
    art.progress = (ready''')
    # Matched visible frames: only freeze game dt, not Studio's work clock.
    change('apps/native/session.blood', 'let dt = s.fixed_dt ??',
           'let dt = if platform.Gpu.frozen() != 0 { 0.0 } else { s.fixed_dt ??')
    change('apps/native/session.blood', 's.last).to_f64() / 1_000_000_000.0', 's.last).to_f64() / 1_000_000_000.0 }')
    subprocess.run(['blood', 'build', 'nativeweb', '--target', 'wasm32-unknown-unknown', '--emit',
                    'cdylib', '--release', '-o', str(work / 'experiment.wasm')], cwd=work, check=True)
    (work / 'experiment.wasm').replace(OUT / 'experiment.wasm')
