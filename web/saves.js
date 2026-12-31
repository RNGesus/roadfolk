// This page must work on the original origin, including plain HTTP, even
// when the game module or renderer cannot load. Listing is read-only.
const names = ["autosave", ...Array.from({ length: 8 }, (_, i) => "slot" + (i + 1))];

export function savedGames(storage) {
  const games = [];
  for (const name of names) {
    const file = name + ".sav";
    const value = storage.getItem("roadfolk/" + file);
    if (value === null) continue;
    let bytes;
    try {
      bytes = Uint8Array.from(atob(value), c => c.charCodeAt(0));
    } catch { /* Keep listing the other slots even if one is damaged. */ }
    if (!bytes?.length) {
      games.push({ file, label: "Could not read this slot" });
      continue;
    }
    // A header is useful for identification but never required to export.
    // Older bare worlds and newer versions must come out byte for byte too.
    const header = new TextDecoder().decode(bytes.subarray(0, 1024)).split("\0", 1)[0];
    const label = header.startsWith("RFSAVE1\n") && /^name=(.+)$/m.exec(header)?.[1];
    games.push({ file, label: label || "Saved game", bytes });
  }
  return games;
}

// Import one file into a free manual slot. Resolve the destination only
// after every async step, so an occupied or unreadable slot always wins.
export async function restoreSave(storage, file) {
  if (!file?.size || file.size > 8 * 1024 * 1024) throw Error("Choose a nonempty save up to 8 MiB.");
  const bytes = new Uint8Array(await file.arrayBuffer());
  const { validSave } = await import("./host.js");
  if (!await validSave(bytes)) throw Error("Roadfolk cannot load this file. Check its version or try another copy.");
  const { base64 } = await import("./bridge.js");
  const value = base64(bytes);
  for (const name of names.slice(1)) {
    const key = "roadfolk/" + name + ".sav";
    if (storage.getItem(key) !== null) continue;
    storage.setItem(key, value);
    if (storage.getItem(key) !== value) throw Error("Could not confirm the stored copy. Check your save slots.");
    return name.slice(4);
  }
  throw Error("All eight manual slots are occupied. No files were changed.");
}
