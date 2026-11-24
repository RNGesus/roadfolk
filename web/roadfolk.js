// Page glue for the browser build of Roadfolk (loaded after miniquad's gl.js).
//
// - Hands the page's URL query to the game, which reads it as its command line
//   (`?demo&art=fine&theme=desert` = `--demo --art fine --theme desert`).
// - Storage for saves and options: localStorage, keys prefixed `roadfolk/`, values base64.
// - Clipboard: copies text for the game and queues pasted text (Ctrl+V into a text field).
// - Live reload: `tools/web-dev.py` rewrites build.json after every build. The page polls it, reloads
//   when a newer build succeeded, and shows "rebuilding" and compiler errors in a corner panel.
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
window.addEventListener("paste", (event) => {
  const text = (event.clipboardData || window.clipboardData)?.getData("text");
  if (text) pastes.push(new TextEncoder().encode(text));
});

miniquad_add_plugin({
  name: "roadfolk",
  version: 2,
  register_plugin(importObject) {
    const env = importObject.env;
    const query = new TextEncoder().encode(location.search.replace(/^\?/, ""));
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
