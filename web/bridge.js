// The page's half of pkg/page: saves in localStorage, the clipboard, the clock and the ?agent
// observer, window.roadfolk (docs/live-steering.md).
const encoder = new TextEncoder();
export const AUTOSAVE = "roadfolk/autosave.sav";
export function base64(bytes) {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 32768)
    binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
  return btoa(binary);
}

export function browserBridge(canvas, mem, agent, signal, bakes, recovery = {}) {
  const win = canvas.ownerDocument.defaultView;
  const key = (p, n) => "roadfolk/" + mem.text(p, n);
  const pastes = [];
  let found = null;
  win.addEventListener("paste", e => {
    const text = e.clipboardData?.getData("text");
    if (text) pastes.push(encoder.encode(text));
  }, { signal });

  function copyFallback(text) {
    const doc = canvas.ownerDocument;
    const area = doc.createElement("textarea");
    area.value = text;
    doc.body.append(area);
    area.select();
    try { doc.execCommand("copy"); } catch { /* Clipboard denied. */ }
    area.remove();
    canvas.focus();
  }

  const SAVE = 1, FULL = 2;
  const waiting = new Map([[SAVE, new Set()], [FULL, new Set()]]);
  let requests = 0, snapshot = null, grid = null, project = null, focus = null;
  function ask(bit) {
    return new Promise((resolve, reject) => {
      const pending = waiting.get(bit);
      const waiter = { resolve, reject };
      waiter.timer = setTimeout(() => {
        pending.delete(waiter);
        if (!pending.size) requests &= ~bit;
        reject(new Error("No Roadfolk frame answered within 10 seconds"));
      }, 10000);
      pending.add(waiter);
      requests |= bit;
    });
  }
  function answer(bit, value) {
    const pending = waiting.get(bit);
    for (const waiter of pending) {
      clearTimeout(waiter.timer);
      waiter.resolve(value);
    }
    pending.clear();
  }
  function point(px, py) {
    const r = canvas.getBoundingClientRect();
    const x = Math.round(r.left + px * r.width / canvas.width);
    const y = Math.round(r.top + py * r.height / canvas.height);
    return x >= r.left && x < r.right && y >= r.top && y < r.bottom &&
      x >= 0 && x < win.innerWidth && y >= 0 && y < win.innerHeight ? { x, y } : null;
  }
  function view(sample) {
    const copy = structuredClone(sample);
    for (const name of ["keepAllTargets", "stockDownTargets", "stockUpTargets", "buildTargets", "priorityTargets"]) {
      const targets = copy?.[name];
      if (!targets) continue;
      for (const [k, pos] of Object.entries(targets)) {
        const p = point(pos.x, pos.y);
        if (p) targets[k] = p;
        else delete targets[k];
      }
    }
    return copy;
  }
  function setFocus(spec) {
    if (spec == null) return focus = null;
    const tile = t => Array.isArray(t) && t.length === 2 &&
      t.every(v => Number.isInteger(v) && v >= 0 && v < 4096);
    const to = spec.to ?? [];
    if (!tile(spec.near) || !Array.isArray(to) || to.length > 31 || !to.every(tile))
      throw new TypeError("focus expects near and up to 31 destination tiles");
    focus = Int32Array.from([...spec.near, ...to.flat()]);
    return structuredClone({ near: spec.near, to });
  }
  if (agent) {
    Object.defineProperty(win, "roadfolk", {
      configurable: true,
      value: Object.freeze({
        state: () => view(snapshot),
        walkGrid: () => structuredClone(grid),
        screen: (col, row) => project?.(col, row) ?? null,
        save: () => ask(SAVE),
        fullState: () => ask(FULL),
        focus: setFocus,
      }),
    });
    signal.addEventListener("abort", () => {
      delete win.roadfolk;
      for (const pending of waiting.values()) {
        for (const waiter of pending) {
          clearTimeout(waiter.timer);
          waiter.reject(new Error("Roadfolk closed"));
        }
        pending.clear();
      }
    }, { once: true });
  }
  return {
    ...bakeBridge(mem, bakes),
    rf_web_epoch_ms: () => BigInt(Date.now()),
    rf_web_storage_read(p, n) {
      found = null;
      try {
        const path = key(p, n);
        const data = win.localStorage.getItem(path);
        // A tab can replace the slot while we are hashing or opening.
        // Never feed a different world to the recovery load.
        if (path === AUTOSAVE && recovery.expected && data !== recovery.expected) return -1;
        if (data !== null) found = Uint8Array.from(atob(data), c => c.charCodeAt(0));
      } catch { found = new Uint8Array(); } // An unreadable slot is occupied. Only null means empty.
      return found?.length ?? -1;
    },
    rf_web_storage_take(p, cap) {
      if (!found || cap < found.length) return 0;
      mem.bytes(p, found.length).set(found);
      found = null;
      return 1;
    },
    rf_web_storage_write(k, kn, p, n) {
      const path = key(k, kn);
      let written = false, value;
      try {
        value = base64(mem.bytes(p, n));
        win.localStorage.setItem(path, value);
        written = true;
      } catch { /* The game handles inaccessible or full storage. */ }
      if (path === AUTOSAVE) recovery.onAutosave?.(written, value);
      return Number(written);
    },
    rf_web_storage_remove(p, n) {
      try { win.localStorage.removeItem(key(p, n)); return 1; }
      catch { return 0; }
    },
    rf_web_copy_text(p, n) {
      const text = mem.text(p, n);
      if (win.isSecureContext && win.navigator.clipboard)
        win.navigator.clipboard.writeText(text).catch(() => copyFallback(text));
      else copyFallback(text);
    },
    rf_web_paste_len: () => pastes[0]?.length ?? 0,
    rf_web_paste_take(p, cap) {
      if (!pastes.length || cap < pastes[0].length) return 0;
      mem.bytes(p, pastes[0].length).set(pastes.shift());
      return 1;
    },
    rf_web_agent_enabled: () => Number(agent),
    rf_web_agent_requests() {
      const bits = requests;
      requests = 0;
      return bits;
    },
    rf_web_agent_focus(p, cap) {
      if (!focus) return -1;
      const n = Math.min(cap, focus.length);
      mem.ints.set(focus.subarray(0, n), p >>> 2);
      return n;
    },
    rf_web_saved(mp, mn, p, n) {
      if (!agent) return;
      answer(SAVE, { ...JSON.parse(mem.text(mp, mn)), size: n, base64: base64(mem.bytes(p, n)) });
    },
    rf_web_snapshot(p, n, positions, cols, rows, ox, oy, scale) {
      if (!agent) return;
      snapshot = JSON.parse(mem.text(p, n));
      grid = snapshot.walkGrid ?? null;
      delete snapshot.walkGrid;
      if (snapshot.roads?.paths || snapshot.mode === "menu") answer(FULL, view(snapshot));
      delete snapshot.roads?.paths;
      project = null;
      if (snapshot.mode === "menu") return;
      // The next Wasm call can reuse or grow the positions buffer.
      const start = positions >>> 2;
      const xy = mem.floats.slice(start, start + cols * rows * 2);
      project = (col, row) => {
        if (!Number.isInteger(col) || !Number.isInteger(row) ||
            col < 0 || row < 0 || col >= cols || row >= rows) return null;
        const i = 2 * (row * cols + col);
        return point(ox + xy[i] * scale, oy + xy[i + 1] * scale);
      };
    },
  };
}

export function bakeBridge(mem, bakes) {
  let bake;
  return {
    rf_web_bake_enabled: (p, n) => Number(bakes?.enabled(mem.text(p, n)) ?? false),
    rf_web_bake_read(p, n) {
      bake = bakes?.read(mem.text(p, n));
      return bake?.length ?? -1;
    },
    rf_web_bake_take(p, n) {
      if (!bake || n !== bake.length) return 0;
      mem.bytes(p, n).set(bake);
      bake = null;
      return 1;
    },
    rf_web_bake_write(k, kn, p, n) { bakes?.write(mem.text(k, kn), mem.bytes(p, n)); },
  };
}
