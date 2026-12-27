// The numeric wire format is platform/event.blood, independent of DOM keyCode.
const codes = new Map(Object.entries({
  Space: 32, Minus: 45, Equal: 61, Comma: 44, Period: 46, Slash: 47,
  Escape: 256, Enter: 257, Tab: 258, Backspace: 259, Insert: 260, Delete: 261,
  ArrowRight: 262, ArrowLeft: 263, ArrowDown: 264, ArrowUp: 265,
  PageUp: 266, PageDown: 267, Home: 268, End: 269,
  NumpadDecimal: 330, NumpadDivide: 331, NumpadMultiply: 332,
  NumpadSubtract: 333, NumpadAdd: 334, NumpadEnter: 335,
  ShiftLeft: 340, ControlLeft: 341, AltLeft: 342, MetaLeft: 342,
  ShiftRight: 344, ControlRight: 345, AltRight: 346, MetaRight: 346,
}));
for (let i = 0; i < 10; i++) {
  codes.set("Digit" + i, 48 + i);
  codes.set("Numpad" + i, 320 + i);
}
for (let i = 0; i < 12; i++) codes.set("F" + (i + 1), 290 + i);
const controls = new Map(Object.entries({ Backspace: 8, Enter: 13, Tab: 9, Escape: 27, Delete: 127 }));

export function listen(canvas, emit, signal) {
  const held = new Map(), buttons = new Set();
  const win = canvas.ownerDocument.defaultView;
  const on = (target, name, fn) => target.addEventListener(name, fn, { signal, passive: false });
  on(win, "keydown", e => {
    if (e.isComposing) return;
    const letter = /^[a-z]$/i.test(e.key) ? e.key.toUpperCase().charCodeAt(0) : 0;
    const code = held.get(e.code) || codes.get(e.code) || letter ||
      (/^Key[A-Z]$/.test(e.code) ? e.code.charCodeAt(3) : 0);
    if (code) {
      emit(1, code, Number(e.repeat || held.has(e.code)), 0);
      held.set(e.code, code);
    }
    if (e.metaKey || e.ctrlKey) return; // Keep browser paste and other shortcuts.
    const char = controls.get(e.key) ?? ([...e.key].length === 1 ? e.key.codePointAt(0) : 0);
    if (char) emit(3, char);
    if (code || char) e.preventDefault();
  });
  on(win, "keyup", e => {
    const code = held.get(e.code);
    if (code) emit(2, code);
    held.delete(e.code);
  });
  on(win, "focus", () => emit(9, 1));
  on(win, "blur", () => {
    for (const code of held.values()) emit(2, code);
    held.clear();
    // Cancel pending clicks before releasing held buttons. A synthetic
    // mouseup must never confirm a removal when the window loses focus.
    emit(9, 0);
    for (const code of buttons) emit(6, code, x, y);
    buttons.clear();
  });
  let x = 0, y = 0;
  function pointer(e, kind) {
    const rect = canvas.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    x = (e.clientX - rect.left) * canvas.width / rect.width;
    y = (e.clientY - rect.top) * canvas.height / rect.height;
    const button = [0, 2, 1][e.button];
    if (kind === 4) return emit(4, 0, x, y);
    if (button === undefined) return;
    if (kind === 5) {
      canvas.focus();
      buttons.add(button);
    } else if (!buttons.delete(button)) return;
    emit(kind, button, x, y);
  }
  on(canvas, "mousedown", e => pointer(e, 5));
  on(win, "mousemove", e => pointer(e, 4));
  on(win, "mouseup", e => pointer(e, 6));
  on(canvas, "contextmenu", e => e.preventDefault());
  on(canvas, "wheel", e => {
    e.preventDefault();
    const units = [100, 3, 1][e.deltaMode] || 100;
    emit(7, 0, e.deltaX / units, -e.deltaY / units);
  });
}
