// Observe the overhead map during a first-person trial: F, frame the settlement with ordinary
// drags and wheel notches, screenshot and crop, then F back and restore the walk pose.
// Observation only: no clicks with the left button, no placement in map mode.
import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import { dirname } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { gameState, readState } from "./game-state.mjs";
import { batch, interruptSignal, parseTile, walkTo } from "./walk-to.mjs";

const USAGE = "Usage: node tools/map-shot.mjs --session NAME --out PATH.png [--around COL,ROW --radius N] [--width PX]";
const MIN_ZOOM = 0.5, MAX_ZOOM = 3.5; // game.blood clamps the wheel zoom to these
const MARGIN = 40; // CSS pixels kept round the framed tiles

export function mapShotArgs(args) {
  const { values } = parseArgs({ args, options: {
    session: { type: "string" }, out: { type: "string" }, around: { type: "string" }, radius: { type: "string" },
    width: { type: "string", default: "1000" },
  } });
  const around = parseTile(values.around);
  const radius = values.radius === undefined ? undefined : Number(values.radius);
  const width = Number(values.width);
  if (!values.session || !values.out?.endsWith(".png") || (values.around !== undefined && !around) ||
      (radius !== undefined && (!Number.isSafeInteger(radius) || radius < 1 || radius > 30 || !around)) ||
      !Number.isSafeInteger(width) || width < 200) {
    throw new Error(USAGE);
  }
  return { session: values.session, out: values.out, around, radius: radius ?? (around ? 8 : undefined), width };
}

/** Centre and radius (in tiles) round all buildings, at least 4 and 2 spare. */
export function settlement(buildings) {
  const tiles = buildings.map(b => b.tile);
  if (!tiles.length) throw new Error("No buildings to frame; pass --around COL,ROW");
  const span = i => [Math.min(...tiles.map(t => t[i])), Math.max(...tiles.map(t => t[i]))];
  const [cols, rows] = [span(0), span(1)];
  const centre = [Math.round((cols[0] + cols[1]) / 2), Math.round((rows[0] + rows[1]) / 2)];
  const radius = Math.max(4, Math.ceil(Math.max(cols[1] - cols[0], rows[1] - rows[0]) / 2) + 2);
  return { centre, radius };
}

/** The tiles whose screen points bound the framed area. */
export function frameTiles([col, row], radius) {
  const tiles = [];
  for (const dy of [-radius, 0, radius]) {
    for (const dx of [-radius, 0, radius]) tiles.push([Math.max(0, col + dx), Math.max(0, row + dy)]);
  }
  return tiles;
}

/** Bounding box of projected points, padded and clipped to the viewport (CSS pixels). */
export function cropBox(points, view) {
  const seen = points.filter(Boolean);
  if (!seen.length) return { x: 0, y: 0, w: view.w, h: view.h };
  const x0 = Math.max(0, Math.min(...seen.map(p => p.x)) - MARGIN);
  const y0 = Math.max(0, Math.min(...seen.map(p => p.y)) - MARGIN);
  const x1 = Math.min(view.w, Math.max(...seen.map(p => p.x)) + MARGIN);
  const y1 = Math.min(view.h, Math.max(...seen.map(p => p.y)) + MARGIN);
  return { x: Math.floor(x0), y: Math.floor(y0), w: Math.ceil(x1 - x0), h: Math.ceil(y1 - y0) };
}

function browser(session, signal) {
  return {
    read: timeout => gameState({ session, timeout }),
    screen: (tile, timeout) => gameState({ session, screen: tile.join(), timeout }),
    input: (commands, timeout) => batch(session, commands, timeout),
    viewport: () => readState(session, 3000, "({ w: innerWidth, h: innerHeight })"),
    shoot(rect, out, width) {
      mkdirSync(dirname(out) || ".", { recursive: true });
      const raw = `${out.slice(0, -4)}.full.png`;
      execFileSync("agent-browser", ["--session", session, "screenshot", raw], { timeout: 15000, stdio: "ignore" });
      try {
        // Screenshots may be in device pixels: scale the CSS box by the image's width.
        const size = execFileSync("magick", ["identify", "-format", "%w", raw], { encoding: "utf8" });
        const s = Number(size) / rect.view.w;
        const box = `${Math.round(rect.w * s)}x${Math.round(rect.h * s)}+${Math.round(rect.x * s)}+${Math.round(rect.y * s)}`;
        execFileSync("magick", [raw, "-crop", box, "+repage", "-resize", `${width}x>`, out]);
        return execFileSync("magick", ["identify", "-format", "%wx%h", out], { encoding: "utf8" });
      } finally { rmSync(raw, { force: true }); }
    },
    walk: options => walkTo({ session, signal, run: true, ...options }),
  };
}

const same = (a, b) => (a === null && b === null) || (a?.[0] === b?.[0] && a?.[1] === b?.[1]);
const angle = (a, b) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
const pose = ({ tile, facing, heading, pitch }) => ({ tile, facing, heading, pitch });

export async function mapShot({ session, out, around, radius, width = 1000, signal }, runner = browser(session, signal)) {
  const started = performance.now();
  const result = { out, around: null, radius: null, zoom: null, crop: null, size: null, pose: null };
  let state, toggled = false;
  async function wait(description, check, timeout = 5000) {
    const until = performance.now() + timeout;
    do {
      state = await runner.read(2000);
      if (check(state)) return state;
      await delay(100);
    } while (performance.now() < until);
    throw new Error(`Timed out waiting for ${description} (mode=${state.mode}, panel=${state.panel})`);
  }
  // One input, then a new snapshot with the camera moved. False if nothing changed.
  async function nudge(commands, moved) {
    const before = state.camera;
    await runner.input(commands, 3000);
    try {
      await wait("camera", s => s.mode === "map" && moved(before, s.camera), 1500);
      return true;
    } catch { return false; }
  }
  try {
    state = await runner.read(2000);
    if (state.mode !== "walk" || !state.player) throw new Error("Expected first person. Open Roadfolk with ?walk&agent.");
    const recorded = pose(state.player);
    result.pose = { recorded };
    signal?.throwIfAborted();
    // The one F press a first-person trial allows, and the one that brings it back below.
    toggled = true;
    await runner.input([["press", "f"]], 3000);
    await wait("map view", s => s.mode === "map");
    const area = around ? { centre: around, radius } : settlement(state.buildings);
    Object.assign(result, { around: area.centre, radius: area.radius });
    const view = await runner.viewport();
    const middle = { x: view.w / 2, y: view.h / 2 };
    const tiles = frameTiles(area.centre, area.radius);
    let wheel = 120; // positive scrolls down: zoom out. Flipped if the game disagrees.
    let points = [];
    for (let i = 0; i < 16; i++) {
      signal?.throwIfAborted();
      const zoom = state.camera.zoom;
      const centre = await runner.screen(area.centre, 2000);
      const zoomBy = async sign => {
        const changed = await nudge([["mouse", "move", String(middle.x), String(middle.y)], ["mouse", "wheel", String(sign * wheel)], ["wait", "120"]],
          (a, b) => b.zoom !== a.zoom);
        if (changed && Math.sign(state.camera.zoom - zoom) === sign) wheel = -wheel;
        return changed;
      };
      if (!centre) {
        if (zoom <= MIN_ZOOM + 1e-3 || !await zoomBy(1)) break;
        continue;
      }
      if (Math.hypot(centre.x - middle.x, centre.y - middle.y) > 24) {
        // A right drag moves the map with the pointer; a short one would cancel the tool.
        const half = { x: (centre.x + middle.x) / 2, y: (centre.y + middle.y) / 2 };
        const at = p => ["mouse", "move", String(Math.round(p.x)), String(Math.round(p.y))];
        if (!await nudge([at(centre), ["mouse", "down", "right"], ["wait", "80"], at(half), ["wait", "80"], at(middle), ["wait", "80"],
          ["mouse", "up", "right"]], (a, b) => a.x !== b.x || a.y !== b.y)) break;
        continue;
      }
      points = [];
      for (const tile of tiles) points.push(await runner.screen(tile, 2000));
      const box = cropBox(points, view);
      const clipped = points.some(p => !p) || box.x <= 0 || box.y <= 0 || box.x + box.w >= view.w || box.y + box.h >= view.h;
      if (clipped && zoom > MIN_ZOOM + 1e-3) {
        if (!await zoomBy(1)) break;
      } else if (!clipped && box.w < view.w * 0.45 && box.h < view.h * 0.45 && zoom < MAX_ZOOM - 1e-3) {
        if (!await zoomBy(-1)) break;
      } else break;
    }
    result.zoom = state.camera.zoom;
    await delay(400); // let the last frame draw
    const box = cropBox(points, view);
    result.crop = box;
    result.size = runner.shoot({ ...box, view }, out, width);
  } catch (error) {
    result.reason = error.message;
  }
  if (toggled) {
    try {
      if (state?.mode !== "walk") {
        await runner.input([["mouse", "up", "right"], ["press", "f"]], 3000);
        await wait("first person", s => s.mode === "walk" && !!s.player);
      }
      await restore();
    } catch (error) {
      result.reason = `${result.reason ? `${result.reason}; ` : ""}restore failed: ${error.message}`;
    }
  }
  return { ...result, elapsedMs: Math.round(performance.now() - started) };

  // F walks back in south of where the map looked, not where the walker stood. Walk back
  // and turn to the recorded heading and pitch if it differs.
  async function restore() {
    const { recorded } = result.pose;
    const matches = p => same(p.tile, recorded.tile) && angle(p.heading, recorded.heading) <= 0.1 &&
      Math.abs(p.pitch - recorded.pitch) <= 0.1;
    result.pose.afterF = pose(state.player);
    result.pose.restoredBy = "F";
    if (!matches(state.player)) {
      result.pose.restoredBy = "walk-to";
      const target = recorded.tile.join();
      await runner.walk({ target, within: 0 });
      await runner.walk({ target, face: true, heading: recorded.heading, pitch: recorded.pitch, timeout: 10000 });
      state = await runner.read(2000);
    }
    result.pose.final = pose(state.player);
    result.pose.matched = matches(state.player);
    result.pose.facingMatched = same(state.player.facing, recorded.facing);
    if (!result.pose.matched) throw new Error(`pose not restored: at ${state.player.tile}, heading ${state.player.heading}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let result;
  try { result = await mapShot({ ...mapShotArgs(process.argv.slice(2)), signal: interruptSignal() }); }
  catch (error) { result = { reason: error.message }; }
  console.log(JSON.stringify(result));
  if (result.reason) process.exitCode = 1;
}
