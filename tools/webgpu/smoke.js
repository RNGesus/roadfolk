// Exercise the real event listener, the retained pictures (including poses),
// and the game's own picking and save code. No DOM image matching.
const key = (code, key) => {
  for (const type of ["keydown", "keyup"]) window.dispatchEvent(new KeyboardEvent(type, { code, key, cancelable: true }));
};
function check(ok, message) { if (!ok) throw Error(message); }

export async function playChecks(canvas, report, walk) {
  const agent = window.roadfolk;
  const checkpoints = report.steps = [];
  async function state(name, mode = "map", panel = "none") {
    const s = await agent.fullState();
    checkpoints.push([name, s.mode, s.panel, s.tool, s.hover, s.tick]);
    check(s.mode === mode && s.panel === panel, "Wrong mode or panel at " + name);
    return s;
  }
  const start = await state("start");
  check(start.seed === "7" && start.buildings.length > 10, "No test economy");
  key("Space", " ");
  const paused = await state("pause");
  check(paused.paused, "Space did not pause");
  const save = await agent.save();
  check(save.tick === paused.tick && save.size > 100 && atob(save.base64).length === save.size, "Save mismatch");
  report.saveBytes = save.size;
  key("KeyI", "i");
  await state("stock", "map", "stock");
  key("Escape", "Escape");
  key("Digit3", "3");
  const remove = await state("removal");
  check(remove.tool === "demolish", "Wrong tool");
  // Move well above the ground diamond onto the HQ's upper storey.
  const hq = start.buildings.find(b => b.kind === "Headquarters").tile;
  const point = agent.screen(...hq);
  const x = point.x, y = point.y - 100;
  window.dispatchEvent(new MouseEvent("mousemove", { clientX: x, clientY: y }));
  const roof = await state("roof");
  check(String(roof.hover) === String(hq), "Roof did not use the silhouette");
  key("Escape", "Escape");
  canvas.dispatchEvent(new WheelEvent("wheel", { deltaY: 100, cancelable: true }));
  const zoom = await state("zoom");
  check(zoom.camera.zoom < start.camera.zoom, "Wheel did not zoom");
  canvas.style.width = "960px";
  canvas.style.height = "600px";
  await state("resize");
  check(canvas.width === 960 && canvas.height === 600, "Canvas did not resize");
  canvas.style.width = canvas.style.height = "";
  await state("restore");
  if (walk) {
    key("KeyF", "f");
    const deadline = performance.now() + 90000;
    let s;
    do {
      check(performance.now() < deadline, "Walk did not open");
      s = await agent.fullState();
    } while (s.mode !== "walk");
    await state("walk", "walk");
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyW", key: "w" }));
    for (let i = 0; i < 10; i++) await agent.fullState();
    window.dispatchEvent(new KeyboardEvent("keyup", { code: "KeyW", key: "w" }));
    const moved = await state("move", "walk");
    check(s.player.x !== moved.player.x || s.player.y !== moved.player.y, "Walker did not move");
    key("KeyF", "f");
    await state("return");
  }
  const after = await agent.save();
  check(after.base64 === save.base64, "Viewing a paused world changed the save");

  // The viewing checks above must leave the paused world untouched.
  // Now use a legal map position to change it through real input.
  key("KeyB", "b");
  await state("palette", "map", "palette");
  // Only walking exports buildTargets. This is the documented Well
  // button on the fixed 1280x720 map. Assert the resulting tool below.
  function click(clientX, clientY) {
    const event = { clientX, clientY, button: 0 };
    canvas.dispatchEvent(new MouseEvent("mousedown", event));
    window.dispatchEvent(new MouseEvent("mouseup", event));
  }
  click(306, 221);
  const build = await state("build");
  check(build.tool === "Well" && build.sites.length, "No build sites");
  const site = agent.screen(...build.sites[0]);
  window.dispatchEvent(new MouseEvent("mousemove", { clientX: site.x, clientY: site.y }));
  const preview = await state("preview");
  check(preview.hoverLegal && String(preview.hover) === String(build.sites[0]), "Wrong placement preview");
  click(site.x, site.y);
  const placed = await state("placed");
  const well = placed.buildings.at(-1);
  check(placed.buildings.length === build.buildings.length + 1 && well.kind === "Well" &&
    String(well.tile) === String(preview.hover) && well.progress === 0, "Well placement failed");
  const plan = await agent.save();
  check(plan.tick === save.tick && plan.buildings === save.buildings + 1 && plan.base64 !== save.base64,
    "The save did not include the new building");
  report.built = { kind: well.kind, tile: well.tile, buildings: plan.buildings };
}

// These are real map pixels at 2.8x where the two reference drivers
// straddled the alpha cutoff. Record the result on other devices too.
// Click just once per location and cancel any pending removal.
export async function edgeChecks(canvas, report) {
  key("Space", " ");
  key("Digit3", "3");
  const state = () => window.roadfolk.fullState();
  const start = await state();
  check(start.seed === "7" && start.tick === 12000 && start.paused && start.mode === "map" &&
    start.tool === "demolish" && start.camera.zoom === 2.8, "Unexpected picking scene");
  report.picks = [];
  for (const [x, y] of [[930, 254], [715, 398], [852, 474]]) {
    const mouse = name => new MouseEvent(name, { clientX: x, clientY: y, button: 0 });
    window.dispatchEvent(mouse("mousemove"));
    const before = await state();
    check(before.tool === "demolish" && !before.confirmingRemoval, "Removal already selected");
    canvas.dispatchEvent(mouse("mousedown"));
    window.dispatchEvent(mouse("mouseup"));
    const after = await state();
    check(after.hover && String(after.hover) === String(before.hover), "Pointer moved during click");
    report.picks.push({ x, y, tile: after.hover, confirming: after.confirmingRemoval });
    if (after.confirmingRemoval) key("Escape", "Escape");
    const end = await state();
    check(!end.confirmingRemoval && end.tick === start.tick && end.buildings.length === start.buildings.length &&
      end.roads.flags === start.roads.flags && end.roads.segments === start.roads.segments, "Removal was not cancelled");
  }
}
