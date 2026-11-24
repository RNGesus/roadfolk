// Page glue for the browser build of Roadfolk (loaded after miniquad's gl.js).
//
// - Hands the page's URL query to the game, which reads it as its command line
//   (`?demo&art=fine&theme=desert` = `--demo --art fine --theme desert`).
// - Live reload: `tools/web-dev.py` rewrites build.json after every build. The page polls it, reloads
//   when a newer build succeeded, and shows "rebuilding" and compiler errors in a corner panel.
"use strict";

miniquad_add_plugin({
  name: "roadfolk",
  version: 1,
  register_plugin(importObject) {
    const query = new TextEncoder().encode(location.search.replace(/^\?/, ""));
    importObject.env.roadfolk_query_len = () => query.length;
    importObject.env.roadfolk_query_copy = (ptr) => {
      new Uint8Array(wasm_memory.buffer, ptr, query.length).set(query);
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
