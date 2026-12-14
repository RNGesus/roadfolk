// Page glue for the browser build of Roadfolk (loaded after miniquad's gl.js).
//
// - Hands the page's URL query to the game, which reads it as its command line
//   (`?demo&seed=7` = `--demo --seed 7`).
// - Storage for saves and options: localStorage, keys prefixed `roadfolk/`, values base64.
// - Clipboard: copies text for the game and queues pasted text (Ctrl+V into a text field).
// - Live reload: `tools/web-dev.py` rewrites build.json after every build. The page polls it, reloads
//   when a newer build succeeded, and shows "rebuilding" and compiler errors in a corner panel.
// - Art knobs: with `?tune` (or `?tune=URL`), polls the server's tune.txt twice a second and hands each
//   change to the game (`crate::tune`). The dev server's /tune.html page edits that file.
"use strict";

const STORE_PREFIX = "roadfolk/";
const bytesAt = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len);
const textAt = (ptr, len) => new TextDecoder().decode(bytesAt(ptr, len));

function toBase64(bytes) {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

function fromBase64(text) {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

// Copy without the async clipboard API where it is missing (pages served over plain http).
function copyFallback(text) {
  const area = document.createElement("textarea");
  area.value = text;
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.append(area);
  area.select();
  try { document.execCommand("copy"); } catch { /* nothing more to try */ }
  area.remove();
  document.getElementById("glcanvas").focus();
}

const pastes = [];

// The newest knob text the game hasn't taken yet (see `?tune` above).
let tuneText = null;
const tuneUrl = new URLSearchParams(location.search).get("tune");
if (tuneUrl !== null) {
  let last = null;
  const pollTune = async () => {
    try {
      const response = await fetch(tuneUrl || "tune.txt", { cache: "no-store" });
      const text = response.ok ? await response.text() : null;
      if (text !== null && text !== last) {
        last = text;
        tuneText = new TextEncoder().encode(text);
      }
    } catch { /* no server: keep the built-in knobs */ }
    setTimeout(pollTune, 500);
  };
  pollTune();
}
window.addEventListener("paste", (event) => {
  const text = (event.clipboardData || window.clipboardData)?.getData("text");
  if (text) pastes.push(new TextEncoder().encode(text));
});

miniquad_add_plugin({
  name: "roadfolk",
  version: 5,
  register_plugin(importObject) {
    const env = importObject.env;
    const params = new URLSearchParams(location.search);
    const agent = params.has("agent");
    params.delete("agent");
    const query = new TextEncoder().encode(agent ? params.toString() : location.search.slice(1));
    env.roadfolk_agent_enabled = () => Number(agent);
    if (agent) {
      let snapshot = null;
      let project = null;
      let grid = null;
      // Macroquad uses logical pixels for both map and HUD. Don't apply DPR twice.
      const viewportPoint = (px, py) => {
        const rect = document.getElementById("glcanvas").getBoundingClientRect();
        const x = Math.round(rect.left + px);
        const y = Math.round(rect.top + py);
        return x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom &&
          x >= 0 && x < innerWidth && y >= 0 && y < innerHeight ? { x, y } : null;
      };
      const state = () => {
        const copy = JSON.parse(snapshot);
        for (const targets of [copy?.keepAllTargets, copy?.buildTargets]) {
          if (!targets) continue;
          for (const [ware, { x, y }] of Object.entries(targets)) {
            const point = viewportPoint(x, y);
            if (point) targets[ware] = point;
            else delete targets[ware];
          }
        }
        return copy;
      };
      env.roadfolk_snapshot = (ptr, len, positions, cols, rows, ox, oy, scale) => {
        const sample = JSON.parse(textAt(ptr, len));
        grid = sample.walkGrid ?? null;
        delete sample.walkGrid;
        snapshot = JSON.stringify(sample);
        project = null;
        if (sample.mode === "menu") return;
        // Walk positions are already projected (identity scale and origin);
        // clipped points are NaN, which fails the viewport checks below.
        // A single 32 KiB copy on a 64x64 map. Keep it private, outside the JSON and
        // detached from Wasm memory (which may grow or be reused before the query).
        const xy = new Float32Array(wasm_memory.buffer, positions, cols * rows * 2).slice();
        project = (col, row) => {
          if (!Number.isInteger(col) || !Number.isInteger(row) || col < 0 || row < 0 || col >= cols || row >= rows) return null;
          const i = 2 * (row * cols + col);
          return viewportPoint(ox + xy[i] * scale, oy + xy[i + 1] * scale);
        };
      };
      Object.defineProperty(window, "roadfolk", {
        value: Object.freeze({ state, walkGrid: () => grid?.map(row => row.slice()) ?? null, screen: (col, row) => project?.(col, row) ?? null }),
      });
    } else {
      env.roadfolk_snapshot = () => {};
    }
    env.roadfolk_query_len = () => query.length;
    env.roadfolk_query_copy = (ptr) => bytesAt(ptr, query.length).set(query);

    let found = null;
    env.roadfolk_store_read = (keyPtr, keyLen) => {
      found = null;
      try {
        const value = localStorage.getItem(STORE_PREFIX + textAt(keyPtr, keyLen));
        if (value !== null) found = fromBase64(value);
      } catch { /* storage disabled or a damaged value: treat as missing */ }
      return found ? found.length : -1;
    };
    env.roadfolk_store_take = (ptr) => {
      if (found) bytesAt(ptr, found.length).set(found);
      found = null;
    };
    env.roadfolk_store_write = (keyPtr, keyLen, dataPtr, dataLen) => {
      try {
        localStorage.setItem(STORE_PREFIX + textAt(keyPtr, keyLen), toBase64(bytesAt(dataPtr, dataLen)));
        return 1;
      } catch {
        return 0;
      }
    };
    env.roadfolk_store_remove = (keyPtr, keyLen) => {
      try { localStorage.removeItem(STORE_PREFIX + textAt(keyPtr, keyLen)); } catch { /* nothing stored */ }
    };

    env.roadfolk_copy_text = (ptr, len) => {
      const text = textAt(ptr, len);
      if (navigator.clipboard && window.isSecureContext) {
        navigator.clipboard.writeText(text).catch(() => copyFallback(text));
      } else {
        copyFallback(text);
      }
    };
    env.roadfolk_tune_len = () => (tuneText ? tuneText.length : -1);
    env.roadfolk_tune_take = (ptr) => {
      if (tuneText) bytesAt(ptr, tuneText.length).set(tuneText);
      tuneText = null;
    };

    env.roadfolk_paste_len = () => (pastes.length ? pastes[0].length : 0);
    env.roadfolk_paste_take = (ptr) => {
      const text = pastes.shift();
      if (text) bytesAt(ptr, text.length).set(text);
    };
  },
});

// The right button pans the map: keep the browser's context menu off the game.
document.getElementById("glcanvas").addEventListener("contextmenu", (event) => event.preventDefault());

const statusBox = document.getElementById("status");
let loadedId = null;
let dismissedError = null;

function show(kind, title, detail) {
  statusBox.className = kind;
  statusBox.replaceChildren();
  if (kind === "error") {
    const close = document.createElement("button");
    close.textContent = "hide";
    close.onclick = () => { dismissedError = detail; statusBox.hidden = true; };
    statusBox.append(close);
  }
  statusBox.append(title);
  if (detail) {
    const pre = document.createElement("pre");
    pre.textContent = detail;
    statusBox.append(pre);
  }
  statusBox.hidden = false;
}

async function readBuild() {
  const response = await fetch("build.json", { cache: "no-store" });
  if (!response.ok) throw new Error(`build.json: ${response.status}`);
  return response.json();
}

function report(build) {
  if (build.building) {
    show("busy", "Rebuilding…");
  } else if (!build.ok && build.error !== dismissedError) {
    show("error", "Build failed. Still running the last good build.", build.error);
  } else if (build.ok || build.error === dismissedError) {
    statusBox.hidden = true;
  }
}

async function poll() {
  try {
    const build = await readBuild();
    if (build.ok && build.id && build.id !== loadedId) {
      location.reload();
      return;
    }
    report(build);
  } catch {
    // No dev server (a static copy of the page) or it stopped: just keep playing.
    if (statusBox.className === "busy") statusBox.hidden = true;
  }
  setTimeout(poll, 1000);
}

async function start() {
  let build = null;
  try {
    build = await readBuild();
  } catch {
    // Served without build.json: load whatever is there, no live reload.
  }
  if (build && !build.id) {
    show("error", "No successful build yet.", build.error || "Waiting for the first build…");
    setTimeout(start, 1000);
    return;
  }
  loadedId = build ? build.id : null;
  load(loadedId ? `roadfolk.wasm?v=${encodeURIComponent(loadedId)}` : "roadfolk.wasm");
  if (build) {
    report(build);
    setTimeout(poll, 1000);
  }
}

start();
