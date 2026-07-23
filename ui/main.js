// MicTap settings window logic.
// Uses the global Tauri API (withGlobalTauri) so no bundler/npm is needed.
// Falls back to no-ops when opened in a plain browser (for design preview).

const TAURI = window.__TAURI__;
const invoke = TAURI ? TAURI.core.invoke : async () => ({});
const listen = TAURI ? TAURI.event.listen : async () => () => {};

const DEFAULT_CONFIG = {
  toggle_hotkey: "F1",
  ptt_hotkey: "",
  ptt_mode: "push_to_talk",
  mic_id: "",
  mic_level: -1, // -1 = leave the OS input level alone
  mouse_hotkeys: false,
  start_muted: false,
  launch_at_startup: false,
};

let config = { ...DEFAULT_CONFIG };

// ---------- accelerator recording ----------
const MODS = [
  ["ctrlKey", "Control"],
  ["altKey", "Alt"],
  ["shiftKey", "Shift"],
  ["metaKey", "Super"],
];

// Map a KeyboardEvent.code to a Tauri accelerator key token.
function codeToKey(code) {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^Numpad[0-9]$/.test(code)) return "Num" + code.slice(6);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  const named = {
    Space: "Space", Enter: "Enter", Tab: "Tab",
    ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right",
    Minus: "Minus", Equal: "Equal", BracketLeft: "BracketLeft", BracketRight: "BracketRight",
    Semicolon: "Semicolon", Quote: "Quote", Comma: "Comma", Period: "Period",
    Slash: "Slash", Backslash: "Backslash", Backquote: "Backquote",
    Home: "Home", End: "End", PageUp: "PageUp", PageDown: "PageDown",
    Insert: "Insert", Delete: "Delete",
  };
  return named[code] || null;
}

// Friendly labels for mouse-button tokens reported by the backend.
const MOUSE_LABELS = {
  MouseLeft: "Mouse 1",
  MouseRight: "Mouse 2",
  MouseMiddle: "Mouse 3",
  MouseX1: "Mouse 4",
  MouseX2: "Mouse 5",
};

// Turn a binding token into a friendly keycap label.
function prettyLabel(accel, empty = "—") {
  if (!accel) return empty;
  if (accel.startsWith("Mouse")) {
    return MOUSE_LABELS[accel] || accel.replace("MouseX", "Mouse ");
  }
  return accel
    .split("+")
    .map((p) => (p === "Control" ? "Ctrl" : p === "Super" ? "Win/Cmd" : p))
    .join("+");
}

function legendOf(btn) {
  return btn.querySelector(".keycap__legend");
}

// One recorder is active at a time. It listens for a keyboard combo AND, via
// the backend capture mode, a mouse button — whichever the user presses first.
let active = null; // { btn, key }

function startRecording(btn) {
  stopRecording();
  active = { btn, key: btn.dataset.key };
  btn.classList.add("recording");
  legendOf(btn).textContent = config.mouse_hotkeys ? "PRESS…" : "PRESS KEY…";
  document.addEventListener("keydown", onKeyCapture, true);
  // Mouse capture only listens when the user has switched mouse hotkeys on —
  // that switch is what starts the input hook in the first place.
  if (config.mouse_hotkeys) invoke("begin_mouse_capture").catch(() => {});
}

function stopRecording() {
  if (!active) return;
  const { btn, key } = active;
  active = null;
  btn.classList.remove("recording");
  legendOf(btn).textContent = prettyLabel(config[key]);
  document.removeEventListener("keydown", onKeyCapture, true);
  invoke("cancel_mouse_capture").catch(() => {});
}

function commit(value) {
  if (!active) return;
  config[active.key] = value;
  stopRecording();
  save();
}

function onKeyCapture(e) {
  e.preventDefault();
  e.stopPropagation();
  if (!active) return;

  if (e.code === "Escape") return stopRecording();
  if (e.code === "Backspace" || e.code === "Delete") return commit("");

  const main = codeToKey(e.code);
  if (!main) return; // lone modifier — keep listening

  const parts = MODS.filter(([prop]) => e[prop]).map(([, name]) => name);
  if (!["Control", "Alt", "Shift", "Super"].includes(main)) parts.push(main);
  if (parts.length === 0) return;

  commit(parts.join("+"));
}

function bindRecorder(btn) {
  btn.addEventListener("click", () => startRecording(btn));
}

// ---------- render / persistence ----------
const seg = document.getElementById("ptt_mode");

function renderSeg() {
  seg.querySelectorAll(".seg__opt").forEach((o) =>
    o.classList.toggle("on", o.dataset.val === config.ptt_mode)
  );
}

function render() {
  document.querySelectorAll(".keycap.recorder").forEach((btn) => {
    if (!btn.classList.contains("recording")) {
      legendOf(btn).textContent = prettyLabel(config[btn.dataset.key]);
    }
  });
  renderSeg();
  const micSel = document.getElementById("mic_id");
  if (micSel) micSel.value = config.mic_id || "";
  document.getElementById("mouse_hotkeys").checked = config.mouse_hotkeys;
  document.querySelectorAll(".hint-bind").forEach((el, i) => {
    const what = i === 0 ? "Tap to cut / open." : "Hold to transmit.";
    el.textContent = `${what} ${config.mouse_hotkeys ? "Key, combo, or mouse button." : "Key or combo."}`;
  });
  document.getElementById("start_muted").checked = config.start_muted;
  document.getElementById("launch_at_startup").checked = config.launch_at_startup;

  const armed = !!config.toggle_hotkey || !!config.ptt_hotkey;
  document.getElementById("rail-sys").classList.toggle("ok", armed);
  document.getElementById("rail-sys-text").textContent = armed ? "READY" : "NO HOTKEY";
}

async function save() {
  render();
  try {
    await invoke("set_config", { config });
  } catch (e) {
    console.error("set_config failed", e);
  }
}

function setStatus(muted) {
  const plate = document.getElementById("status");
  plate.classList.toggle("muted", muted);
  document.getElementById("plate-word").textContent = muted ? "MUTED" : "LIVE";
  document.getElementById("plate-hint").textContent = muted
    ? "mic cut — press to open"
    : "mic open — press to cut";
}

// Populate the microphone picker. Empty list (e.g. macOS) hides the row.
async function populateMics() {
  const sel = document.getElementById("mic_id");
  const bank = document.getElementById("mic-bank");
  let mics = [];
  try {
    mics = await invoke("list_mics");
  } catch (e) {
    console.error("list_mics failed", e);
  }
  if (!Array.isArray(mics) || mics.length === 0) {
    if (bank) bank.style.display = "none";
    return;
  }
  sel.innerHTML = '<option value="">System default</option>';
  for (const m of mics) {
    const opt = document.createElement("option");
    opt.value = m.id;
    opt.textContent = m.name;
    sel.appendChild(opt);
  }
  sel.value = config.mic_id || "";
  // Stored mic no longer present -> fall back to system default.
  if (sel.value !== (config.mic_id || "")) {
    config.mic_id = "";
    save();
  }
}

// ---------- input level ----------
const levelSlider = document.getElementById("mic_level");
const levelOut = document.getElementById("mic_level_out");

function showLevel(value) {
  levelSlider.value = String(value);
  levelOut.textContent = `${value}%`;
}

// Until the user touches the fader we don't own the level, so show whatever the
// OS slider is currently at rather than a number MicTap made up.
async function refreshLevel() {
  if (config.mic_level >= 0) return showLevel(config.mic_level);
  let live = -1;
  try {
    live = await invoke("get_mic_level");
  } catch (e) {
    console.error("get_mic_level failed", e);
  }
  if (typeof live === "number" && live >= 0) {
    showLevel(live);
  } else {
    levelSlider.value = "100";
    levelOut.textContent = "—";
  }
}

// ---------- mouse hotkeys ----------
// rdev's hook can't be uninstalled once started, so be straight with the user
// about needing a restart to get back to a truly hook-free process.
async function updateMouseNote() {
  const note = document.getElementById("mouse_note");
  if (config.mouse_hotkeys) {
    note.textContent = "On — MicTap watches mouse buttons system-wide.";
    return;
  }
  let running = false;
  try {
    running = await invoke("mouse_hook_running");
  } catch (_) {}
  note.textContent = running
    ? "Off — restart MicTap to fully unload the hook."
    : "Off keeps MicTap hook-free for anti-cheat.";
}

// ---------- wire up ----------
async function init() {
  try {
    const loaded = await invoke("get_config");
    if (loaded && typeof loaded === "object") config = { ...DEFAULT_CONFIG, ...loaded };
  } catch (e) {
    console.error("get_config failed", e);
  }
  render();
  await populateMics();
  refreshLevel();
  updateMouseNote();

  document.querySelectorAll(".keycap.recorder").forEach(bindRecorder);

  // Recording ends if the user left-clicks away or the window loses focus.
  // Right/side clicks are left alone — those may be the button being bound.
  document.addEventListener(
    "mousedown",
    (e) => {
      if (active && e.button === 0 && !e.target.closest(".keycap.recorder")) stopRecording();
    },
    true
  );
  window.addEventListener("blur", stopRecording);

  seg.querySelectorAll(".seg__opt").forEach((opt) => {
    opt.addEventListener("click", () => {
      config.ptt_mode = opt.dataset.val;
      save();
    });
  });

  document.getElementById("mic_id").addEventListener("change", (e) => {
    config.mic_id = e.target.value;
    save();
    refreshLevel();
  });

  // Live readout while dragging; commit once the user lets go.
  levelSlider.addEventListener("input", () => {
    levelOut.textContent = `${levelSlider.value}%`;
  });
  levelSlider.addEventListener("change", () => {
    config.mic_level = Number(levelSlider.value);
    save();
  });

  document.getElementById("mouse_hotkeys").addEventListener("change", async (e) => {
    config.mouse_hotkeys = e.target.checked;
    if (!e.target.checked) {
      // Clear bindings that would point at a hook we're switching off.
      if (config.toggle_hotkey.startsWith("Mouse")) config.toggle_hotkey = "";
      if (config.ptt_hotkey.startsWith("Mouse")) config.ptt_hotkey = "";
    }
    await save();
    updateMouseNote();
  });

  document.getElementById("start_muted").addEventListener("change", (e) => {
    config.start_muted = e.target.checked;
    save();
  });
  document.getElementById("launch_at_startup").addEventListener("change", (e) => {
    config.launch_at_startup = e.target.checked;
    save();
  });

  document.getElementById("status").addEventListener("click", async () => {
    const muted = !document.getElementById("status").classList.contains("muted");
    setStatus(muted); // optimistic; the event confirms
    try {
      await invoke("set_muted", { muted });
    } catch (e) {
      console.error("set_muted failed", e);
    }
  });

  listen("mic-state", (event) => setStatus(event.payload.muted));

  // A mouse button was pressed while recording — bind it.
  listen("mouse-captured", (event) => commit(event.payload));

  // Allow right/side clicks to be captured without popping a context menu.
  document.addEventListener("contextmenu", (e) => e.preventDefault());

  try {
    const s = await invoke("get_state");
    setStatus(s && typeof s.muted === "boolean" ? s.muted : false);
  } catch (_) {
    setStatus(false);
  }
}

init();
