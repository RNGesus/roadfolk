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
    change(bake, '    Frame { rgba, surface_rgba }', '''    if surface_rgba is .Some(map) { platform.Gpu.reference(camera.w.to_u32(), camera.h.to_u32(), ids, rgba, map) }
    else { platform.Gpu.reference(camera.w.to_u32(), camera.h.to_u32(), ids, rgba, []) }
    Frame { rgba, surface_rgba }''')
    change(bake, 'priv fn assemble(move job: BakeJob,', '''priv fn assemble(move job: BakeJob, move base: Frame) -> BakedSprite {
    let product = Product { model: job.model, camera: job.camera, points: job.points, frames: job.frames }
    finish_product(move product, move base)
}

priv fn finish_product(move job: Product,''')
    with (work / bake).open('a') as f:
        f.write((HERE / 'baker.inc').read_text())
    catalog = 'pkg/bake/catalog.blood'
    change(catalog, 'queue_for_world(mut bank: ModelBank, world: sim.World)',
           'queue_for_world(mut bank: ModelBank, world: sim.World, well: bool = false)')
    change(catalog, '    bank.queue_all_buildings(world.hq_size())', '''    if well {
        enqueue(mut bank, .Building(.Well))
        return
    }
    bank.queue_all_buildings(world.hq_size())''')
    change(catalog, '            // Drop oversized targets', '''            let shrink = i > 0 && priority(key) >= 4 && priority(key) != priority(bank.order[i - 1])
            platform.Gpu.label("$key", if shrink { 1 } else { 0 })
            if platform.Gpu.experiment() != 0 {
                let sprite = resident(move model, bank.baker.rig.sky)
                bank.complete(key, move sprite)
                continue
            }
            // Drop oversized targets''')
    studio = 'apps/native/studio.blood'
    change(studio, 'st.bank.queue_for_world(g.world)', 'st.bank.queue_for_world(g.world, platform.Gpu.batch() == 2)')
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
    subprocess.run(['blood', 'build', 'nativeweb', '--target', 'wasm32-unknown-unknown', '--emit',
                    'cdylib', '--release', '-o', str(work / 'experiment.wasm')], cwd=work, check=True)
    (work / 'experiment.wasm').replace(OUT / 'experiment.wasm')
