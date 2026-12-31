import {showPiDialog} from "./pi-shell.js";
import { section, title, toggle, transfer } from "./settings.js";
import { themeControl } from "./theme.js";
import { configureControls } from "./controls.js";
import init, { BrowserGame, default_rules, grade_names } from "./pkg/sudoku.js";

const byId = (id) => document.getElementById(id);
const board = byId("board");
const level = byId("level");
const gameKey = "sudoku.game.v1";
const themeKey = "sudoku.theme.v1";
const scoreKey = "sudoku.scores.v1";
const emptyScores = '{"entries":[]}';
const themeFields = [
  "canvas", "surface", "key", "ink", "muted", "accent", "button-text",
  "hairline", "grid", "peer", "match", "selected", "region", "error", "error-bg", "hint",
];
const variants = new Map([
  ["Classic", "classic"], ["Diagonal", "diagonals"], ["Hyper", "hyper"],
  ["Anti-knight", "anti_knight"], ["Anti-king", "anti_king"], ["Non-consecutive", "non_consecutive"],
]);
let game;
let state;
let busy = false;
let colors = {};
let draftRules, draftColors;
const shell = themeControl(byId("theme"), applyTheme);
let storageProblem = false;
const cells = [];

const directions = { left: [-1, 0], right: [1, 0], up: [0, -1], down: [0, 1] };
function dispatchControl(action) {
  if (!state || document.querySelector("dialog[open]") || !action) return;
  if (directions[action]) dispatch("move", directions[action], true);
  else if (/^digit_[1-9]$/.test(action)) dispatch("digit", Number(action.at(-1)), true);
  else if (action === "shortcuts") byId("shortcuts-dialog").showModal();
  else dispatch(action);
}
const controlAction = configureControls({
  launcher: byId("input-settings"), touch: byId("touch-controls"), dispatch: dispatchControl,
  defaults: {
    up: ["ArrowUp"], down: ["ArrowDown"], left: ["ArrowLeft"], right: ["ArrowRight"],
    ...Object.fromEntries(Array.from({ length: 9 }, (_, i) => [`digit_${i+1}`, [String(i+1)]])),
    toggle_notes: ["p", " "], candidates: ["a"], hint: ["i"], undo: ["u"],
    redo: ["y"], reveal_solution: ["g"], erase: ["x", "Backspace", "Delete"], shortcuts: ["?"],
  },
});
function notice(message) {
  byId("notice").textContent = message;
  byId("notice").hidden = !message;
}

function read(key) {
  try {
    return localStorage.getItem(key);
  } catch {
    storageProblem = true;
    return null;
  }
}

function write(key, value) {
  try {
    localStorage.setItem(key, value);
    return true;
  } catch {
    storageProblem = true;
    notice("Local storage is unavailable or full. This session may be lost when you leave.");
    return false;
  }
}

function randomSeed() {
  const values = crypto.getRandomValues(new BigUint64Array(1));
  return values[0].toString();
}

function makeGrid() {
  for (let row = 0; row < 9; row++) {
    const group = document.createElement("div");
    group.className = "grid-row";
    group.setAttribute("role", "row");
    for (let column = 0; column < 9; column++) {
      const index = row * 9 + column;
      const button = document.createElement("button");
      button.type = "button";
      button.className = "cell";
      button.setAttribute("role", "gridcell");
      button.tabIndex = -1;
      const digit = document.createElement("span");
      digit.setAttribute("aria-hidden", "true");
      const marks = document.createElement("span");
      marks.className = "pencil-marks";
      marks.setAttribute("aria-hidden", "true");
      const slots = Array.from({ length: 9 }, () => {
        const mark = document.createElement("span");
        marks.append(mark);
        return mark;
      });
      button.append(digit, marks);
      button.addEventListener("click", () => dispatch("select", index, true));
      button.addEventListener("contextmenu", (event) => {
        event.preventDefault();
        dispatch("select", index, true);
        dispatch("toggle_notes");
      });
      group.append(button);
      cells.push({ button, digit, marks, slots });
    }
    board.append(group);
  }
  for (let digit = 1; digit <= 9; digit++) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = digit;
    button.addEventListener("click", () => dispatch("digit", digit));
    byId("pad").append(button);
  }
}

function draw(focus = false) {
  state = JSON.parse(game.state());
  for (const [index, cell] of state.cells.entries()) {
    const { button, digit, marks, slots } = cells[index];
    const modifiers = [
      cell.highlight,
      cell.given && "given",
      cell.region && "region",
      cell.conflict && "conflict",
      cell.focus && "focus",
    ].filter(Boolean);
    button.className = ["cell", ...modifiers].join(" ");
    button.tabIndex = state.cursor === index ? 0 : -1;
    button.setAttribute("aria-selected", String(state.cursor === index));
    digit.hidden = cell.value === 0;
    digit.textContent = cell.value || "";
    marks.hidden = cell.value !== 0 || cell.notes === 0;
    const visibleNotes = [];
    for (const [i, slot] of slots.entries()) {
      const value = cell.notes & (1 << (i + 1)) ? i + 1 : "";
      slot.textContent = value;
      if (value) visibleNotes.push(value);
    }
    const label = cell.value
      ? `${cell.value}${cell.given ? ", given" : ""}`
      : visibleNotes.length ? `notes ${visibleNotes.join(", ")}` : "empty";
    button.setAttribute("aria-label", `Row ${Math.floor(index / 9) + 1}, column ${index % 9 + 1}, ${label}${cell.conflict ? ", error" : ""}`);
  }
  if (focus) cells[state.cursor].button.focus({ preventScroll: true });
  byId("variant").textContent = `${state.variant} · 9 × 9`;
  byId("seed").textContent = state.seed;
  byId("timer").textContent = state.elapsed;
  byId("mistakes").textContent = state.mistakes;
  byId("hints").textContent = state.hints;
  byId("digits").setAttribute("aria-pressed", String(!state.notes));
  byId("notes").setAttribute("aria-pressed", String(state.notes));
  byId("progress").value = state.filled;
  byId("progress-count").textContent = `${state.filled} / 81`;
  byId("session-title").textContent = state.solved ? "Puzzle solved" : "Progress";
  byId("grade").textContent = state.analysis.solved
    ? `Logic grade · ${titleCase(state.analysis.grade)} · ${state.analysis.hardest}`
    : `Logic solver stalled after ${state.analysis.steps} deductions`;
  byId("status").textContent = state.status;
  byId("status").hidden = !state.status;
  document.querySelector('[data-action="reveal_solution"]').hidden = !state.rules.god_mode;
  for (const button of byId("pad").children) button.disabled = state.solved;
  for (const button of document.querySelectorAll("[data-action]")) {
    button.disabled = {
      undo: !state.canUndo, redo: !state.canRedo, erase: state.solved,
      candidates: state.solved, hint: state.solved || !state.rules.hints,
      reveal_solution: state.solved,
    }[button.dataset.action];
  }
}

function persist() {
  if (!game) return;
  if (state.solved) {
    try {
      const updated = game.record(read(scoreKey) ?? emptyScores, new Date().toISOString());
      if (updated && write(scoreKey, updated)) game.mark_recorded();
    } catch (error) {
      notice(`Rankings could not be saved. ${error.message}`);
    }
  }
  write(gameKey, game.save());
}

function dispatch(type, value, focus = false) {
  if (!game || busy) return;
  game.dispatch(JSON.stringify({ type, value }));
  draw(focus);
  persist();
}

function titleCase(text) {
  return text[0].toUpperCase() + text.slice(1);
}

function validateColors(candidate) {
  if (!candidate || typeof candidate !== "object" || Array.isArray(candidate)) throw Error("Invalid theme colors.");
  for (const [key, value] of Object.entries(candidate)) {
    if (!themeFields.includes(key) || typeof value !== "string" || !/^#[0-9a-f]{6}$/i.test(value)) {
      throw Error(`Invalid theme color “${key}”.`);
    }
  }
  return candidate;
}

function applyTheme() {
  const root = document.documentElement;
  for (const key of themeFields) root.style.removeProperty(`--${key}`);
  for (const [key, value] of Object.entries(colors)) root.style.setProperty(`--${key}`, value);
  if (colors.canvas) root.style.setProperty("--shell", colors.canvas);
  else root.style.removeProperty("--shell");
  document.querySelector('meta[name="theme-color"]').content = getComputedStyle(root).getPropertyValue("--canvas").trim();
}

function reportSettings(message) {
  const warning = byId("config-error");
  warning.hidden = !message;
  warning.textContent = message;
}

function showRules(rules) {
  draftRules = structuredClone(rules);
  const fields = byId("rule-fields");
  fields.replaceChildren();
  toggle(fields, "God Mode", Boolean(draftRules.god_mode), value => { draftRules.god_mode = value; });
  const advanced = section(fields, "Puzzle rules");
  const descriptions = { rows: "Unique digits in rows", columns: "Unique digits in columns",
    boxes: "Unique digits in boxes", check_solution: "Check entries against the solution",
    symmetry: "Symmetric clues", prune_notes: "Remove invalid notes automatically" };
  for (const [key, value] of Object.entries(draftRules)) {
    if (key === "god_mode" || typeof value !== "boolean") continue;
    toggle(advanced, descriptions[key] ?? title(key), value, next => {
      draftRules[key] = next;
      byId("preset").value = "custom";
    });
  }
}

function showSettings() {
  byId("preset").value = variants.get(state.variant) ?? "custom";
  byId("palette").value = shell.get();
  draftColors = structuredClone(colors);
  showRules(state.rules);
  byId("seed-input").value = "";
  reportSettings("");
  void showPiDialog(byId("settings-dialog"), "shape:pencil");
}

function showScores() {
  byId("scores-scope").textContent = `${state.variant} · ${titleCase(state.difficulty)} · Current rules`;
  const list = byId("score-list");
  list.replaceChildren();
  try {
    const results = JSON.parse(game.rankings(read(scoreKey) ?? emptyScores));
    if (!results.length) {
      list.textContent = "Finish a puzzle with these rules to start your rankings.";
    } else {
      const table = document.createElement("table");
      table.className = "score-table";
      const head = table.createTHead().insertRow();
      for (const label of ["Rank", "Time", "Errors", "Hints"]) {
        const cell = document.createElement("th");
        cell.scope = "col";
        cell.textContent = label;
        head.append(cell);
      }
      const body = table.createTBody();
      for (const [index, score] of results.entries()) {
        const row = body.insertRow();
        for (const value of [index + 1, score.time, score.mistakes, score.hints]) {
          row.insertCell().textContent = value;
        }
      }
      list.append(table);
    }
  } catch (error) {
    list.textContent = error.message;
  }
  void showPiDialog(byId("scores-dialog"), "shape:grid");
}

async function newGame(seed, rules, onError, onDone = () => {}) {
  if (busy) return;
  busy = true;
  board.setAttribute("aria-busy", "true");
  byId("new").disabled = true;
  try {
    if (!storageProblem) notice("");
    await new Promise((resolve) => setTimeout(resolve, 0));
    const replacement = new BrowserGame(level.value, seed, JSON.stringify(rules));
    game?.free();
    game = replacement;
    onDone();
    draw();
    persist();
  } catch (error) {
    onError(error.message);
  } finally {
    busy = false;
    board.setAttribute("aria-busy", "false");
    byId("new").disabled = false;
  }
}

function bind() {
  byId("new").addEventListener("click", () => newGame(randomSeed(), state.rules, notice));
  byId("replay").addEventListener("click", () => {
    dispatch("replay");
    level.value = state.difficulty;
  });
  byId("settings").addEventListener("click", showSettings);
  byId("scores").addEventListener("click", showScores);
  byId("shortcuts").addEventListener("click", () => byId("shortcuts-dialog").showModal());
  byId("digits").addEventListener("click", () => state.notes && dispatch("toggle_notes"));
  byId("notes").addEventListener("click", () => !state.notes && dispatch("toggle_notes"));
  byId("seed-copy").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(state.seed);
      notice("Seed copied.");
    } catch {
      notice(`Seed ${state.seed}`);
    }
  });
  for (const button of document.querySelectorAll("[data-action]")) {
    button.addEventListener("click", () => dispatch(button.dataset.action));
  }
  byId("preset").addEventListener("change", (event) => {
    const preset = event.target.value;
    if (preset === "custom") return;
    const rules = JSON.parse(default_rules());
    if (preset !== "classic") rules[preset] = true;
    showRules(rules);
  });
  byId("palette").addEventListener("change", () => { draftColors = {}; });
  transfer(byId("settings-transfer"), candidate => {
    if (!byId("settings-dialog").open) return;
    const structured = Object.hasOwn(candidate, "rules");
    const rules = structured ? candidate.rules : candidate;
    const nextColors = validateColors(structured ? candidate.colors ?? {} : draftColors);
    const palette = structured ? candidate.theme ?? shell.get() : shell.get();
    if (!["system", "dark", "light"].includes(palette)) throw Error("Unknown theme.");
    const preview = new BrowserGame(level.value, "42", JSON.stringify(rules));
    const validated = JSON.parse(preview.state()).rules;
    preview.free();
    draftColors = nextColors;
    showRules(validated);
    byId("preset").value = "custom";
    byId("palette").value = palette;
    reportSettings("");
  }, () => ({rules: draftRules, theme: byId("palette").value, colors: draftColors}),
  "sudoku-settings.json", reportSettings);
  byId("customizer").addEventListener("submit", (event) => {
    event.preventDefault();
    reportSettings("");
    const updateTheme = () => {
      colors = draftColors;
      write(themeKey, JSON.stringify({ colors }));
      shell.set(byId("palette").value);
      byId("settings-dialog").close();
    };
    const seed = byId("seed-input").value.trim();
    if (!seed && JSON.stringify(draftRules) === JSON.stringify(state.rules)) updateTheme();
    else newGame(seed || randomSeed(), draftRules, reportSettings, updateTheme);
  });

  window.addEventListener("keydown", (event) => {
    if (!state || document.querySelector("dialog[open]") || event.altKey || event.isComposing
      || /^(INPUT|SELECT|TEXTAREA)$/.test(event.target.tagName)) return;
    const key = event.key.toLowerCase();
    const shortcut = event.metaKey || event.ctrlKey;
    if (shortcut) {
      if (key !== "z" && key !== "y") return;
      event.preventDefault();
      dispatch(key === "y" || event.shiftKey ? "redo" : "undo", undefined, true);
      return;
    }
    if (key === " " && event.target.tagName === "BUTTON" && !board.contains(event.target)) return;
    const action = controlAction(event);
    if (action) {
      event.preventDefault();
      dispatchControl(action);
    }
  });
  window.addEventListener("pagehide", persist);
}

try {
  await init();
  for (const name of grade_names()) level.add(new Option(titleCase(name), name));
  makeGrid();
  try {
    const stored = JSON.parse(read(themeKey) ?? "null");
    if (stored) colors = validateColors(stored.colors);
    applyTheme();
  } catch {
    notice("The saved theme colors were invalid.");
  }
  const params = new URLSearchParams(location.search);
  const seed = params.get("seed");
  const saved = read(gameKey);
  try {
    if (seed === null && saved) game = BrowserGame.restore(saved);
  } catch {
    notice("The previous save could not be restored.");
  }
  if (!game) {
    const difficulty = grade_names().includes(params.get("difficulty")) ? params.get("difficulty") : "medium";
    game = new BrowserGame(difficulty, seed ?? randomSeed(), default_rules());
  }
  if (seed !== null) history.replaceState(null, "", location.pathname);
  draw();
  level.value = state.difficulty;
  board.setAttribute("aria-busy", "false");
  bind();
  persist();
  if (storageProblem) notice("Local storage is unavailable. Progress may be lost when you leave.");
  setInterval(() => {
    if (state.solved) return;
    byId("timer").textContent = game.elapsed();
  }, 250);
  setInterval(() => { if (!state.solved) persist(); }, 10000);
} catch (error) {
  notice(`Sudoku could not start. ${error.message}`);
  board.setAttribute("aria-busy", "false");
}
