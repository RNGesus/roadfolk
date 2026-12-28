// A disposable PageFs mount, never a save slot. Keys are fixed across builds:
// 32 buildings, 64 nature models, 640 figures (see apps/native/web_cache.blood).
const FIGURES = 96, END = FIGURES + 640, MiB = 1024 * 1024;
const limit = id => id < 32 ? 8 * MiB : id < FIGURES ? MiB / 2 : 96 * 1024;

function slot(path) {
  const match = /^bakes\/(models|figures)\/(\d+)\.bin$/.exec(path);
  if (!match) return -1;
  const n = Number(match[2]);
  if (match[1] === "models") return n < FIGURES ? n : -1;
  return n < END - FIGURES ? FIGURES + n : -1;
}

// The actual fetched module contains geometry, poses, palettes, shaders and
// bake settings. Include the WebGL implementation and the files actually sent,
// rather than fetching a manifest which might belong to a newer deployment.
export async function bakeVersion(wasm, files, driver, renderer) {
  async function hash(bytes) {
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    return Array.from(digest, b => b.toString(16).padStart(2, "0")).join("");
  }
  const inputs = await Promise.all([["native.wasm", wasm], ...files].map(async ([name, bytes]) => [name, await hash(bytes)]));
  return hash(new TextEncoder().encode(JSON.stringify([1, inputs, driver, renderer])));
}

export function bakeCache(signal) {
  const ready = new Map(), late = new Set();
  let db, version, models, stopped = false, writable = true;
  let reading = 0, writing = 0, batch;
  // Each stream advances independently. Leave at most one range request in
  // flight per stream. Don't resurrect entries the baker has already passed.
  const art = { next: 0, used: -1, end: FIGURES };
  const folk = { next: FIGURES, used: FIGURES - 1, end: END };

  function close() {
    stopped = true;
    ready.clear();
    batch = null;
    db?.close();
    db = null;
  }
  signal.addEventListener("abort", close, { once: true });

  function unpack(stream, record, start, end) {
    const { id, data } = record ?? {};
    if (!Number.isInteger(id) || id < start || id >= end || record.version !== version ||
        !(data instanceof Uint8Array) || data.byteOffset || data.byteLength !== data.buffer.byteLength ||
        data.length < 8 || data.length > limit(id)) return;
    if (id <= stream.used || reading + data.length > 32 * MiB) {
      late.add(id);
      return;
    }
    reading += data.length;
    ready.set(id, data);
  }

  function prefetch(stream) {
    stream.next = Math.max(stream.next, stream.used + 1);
    const start = stream.next;
    const count = start < 32 ? 4 : start < FIGURES ? 32 : 128;
    if (!db || stream.busy || start >= stream.end || start - stream.used > count / 2) return;
    const end = Math.min(start + count, stream.end);
    stream.next = end;
    stream.busy = true;
    try {
      const store = db.transaction("sprites").objectStore("sprites");
      // Only current builds: don't deserialize a whole obsolete catalogue.
      const range = IDBKeyRange.bound([version, start], [version, end], false, true);
      const get = store.index("build").getAll(range, count);
      get.onsuccess = () => {
        if (stopped) return;
        for (const record of get.result) unpack(stream, record, start, end);
        stream.busy = false;
        prefetch(stream);
      };
      get.onerror = close;
    } catch { close(); }
  }

  // Called in a task after frame one. Never await storage on the game path.
  async function start(wasm, files, driver, renderer) {
    try {
      if (stopped || !globalThis.indexedDB || !globalThis.crypto?.subtle) return;
      models = !!driver;
      version = await bakeVersion(wasm, files, driver, renderer);
      if (stopped) return;
      const request = indexedDB.open("roadfolk-bakes", 1);
      request.onupgradeneeded = () => {
        const store = request.result.createObjectStore("sprites", { keyPath: "id" });
        store.createIndex("build", ["version", "id"]);
      };
      request.onblocked = request.onerror = close;
      request.onsuccess = () => {
        if (stopped) return request.result.close();
        db = request.result;
        db.onversionchange = db.onclose = close;
        if (models) prefetch(art);
        prefetch(folk);
      };
    } catch { close(); }
  }

  function read(path) {
    const id = slot(path);
    if (id < 0 || !db || (!models && id < FIGURES)) return;
    const stream = id < FIGURES ? art : folk;
    const bytes = ready.get(id);
    // Can skip slots (the other HQ, for instance), or jump ahead on a miss.
    for (let i = stream.used + 1; i <= id; i++) {
      reading -= ready.get(i)?.length ?? 0;
      ready.delete(i);
    }
    stream.used = Math.max(stream.used, id);
    prefetch(stream);
    return bytes;
  }

  function write(path, bytes) {
    const id = slot(path), n = bytes.length;
    // A bake may already be running when the record arrives. Never suppress
    // repairs of records actually returned to Blood and rejected by its codec.
    if (late.has(id) || ready.has(id)) return;
    if (!db || !writable || id < 0 || (!models && id < FIGURES) || n < 8 || n > limit(id) || writing + n > 48 * MiB) return;
    try {
      // Copy just this slot, never the entire borrowed Wasm buffer. Share one
      // transaction across writes made in the same game callback.
      if (!batch) {
        const tx = db.transaction("sprites", "readwrite");
        batch = { store: tx.objectStore("sprites"), size: 0 };
        const current = batch;
        tx.oncomplete = () => { writing -= current.size; };
        tx.onabort = () => { writing -= current.size; writable = false; };
        queueMicrotask(() => { batch = null; });
      }
      batch.store.put({ id, version, data: bytes.slice() });
      writing += n;
      batch.size += n;
    } catch { writable = false; }
  }

  function enabled(path) {
    return !!db && (path === "bakes/figures" || (models && path === "bakes/models") ||
      (writable && path === "bakes/writable"));
  }
  return { start, enabled, read, write };
}
