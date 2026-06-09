// Developer console. Toggle with ~ (Backquote).
//
// Commands are registered via `register(name, handler)`. The handler receives
// the argument tokens and may return a string to print, or void.
//
// Built-in commands: help, clear, stats.
// The `stats` command toggles a live performance overlay (top-right corner)
// that updates each frame via onFrame().

import type { FrameSnapshot } from "@/wasm/types";
import { ITEM_STRIDE } from "@/wasm/types";
import type { PerfSampler } from "@/engine/perf";

type CommandHandler = (args: string[]) => string | void;

export interface FrameTimings {
  simMs: number;
  hotMs: number;
  coldMs: number;
  beltSyncMs: number;
  itemSyncMs: number;
  buildingsMs: number;
  timeScale: number;
}

// Exponential moving average — α=0.1 gives ~30-frame smoothing.
function ema(prev: number, next: number, alpha = 0.1): number {
  return prev * (1 - alpha) + next * alpha;
}

export interface DevConsole {
  register(name: string, handler: CommandHandler): void;
  onFrame(snap: FrameSnapshot, items: Float32Array, timings?: FrameTimings): void;
  destroy(): void;
}

export function createConsole(host: HTMLElement, perf: PerfSampler): DevConsole {
  let isOpen = false;
  let statsVisible = localStorage.getItem("newsmine-stats") === "1";

  // ── Stats panel (top-right, always in DOM, hidden until `stats` is run) ──

  const statsPanel = document.createElement("pre");
  Object.assign(statsPanel.style, {
    display: "none",
    position: "absolute",
    top: "8px",
    right: "8px",
    margin: "0",
    padding: "8px 12px",
    background: "rgba(0,0,0,0.72)",
    borderRadius: "6px",
    fontSize: "12px",
    fontFamily: "monospace",
    color: "#4f4",
    lineHeight: "1.7",
    pointerEvents: "none",
  } satisfies Partial<CSSStyleDeclaration>);
  host.appendChild(statsPanel);

  // ── Console overlay (full-width, bottom of screen) ──

  const overlay = document.createElement("div");
  Object.assign(overlay.style, {
    display: "none",
    position: "absolute",
    bottom: "0",
    left: "0",
    right: "0",
    height: "220px",
    flexDirection: "column",
    background: "rgba(10,10,10,0.88)",
    borderTop: "1px solid rgba(255,255,255,0.12)",
    fontFamily: "monospace",
    fontSize: "13px",
    color: "#ddd",
  } satisfies Partial<CSSStyleDeclaration>);

  const outputEl = document.createElement("div");
  Object.assign(outputEl.style, {
    flex: "1",
    overflowY: "auto",
    padding: "6px 12px",
  });

  const inputRow = document.createElement("div");
  Object.assign(inputRow.style, {
    display: "flex",
    alignItems: "center",
    padding: "5px 12px",
    borderTop: "1px solid rgba(255,255,255,0.08)",
    gap: "6px",
    flexShrink: "0",
  } satisfies Partial<CSSStyleDeclaration>);

  const promptLabel = document.createElement("span");
  promptLabel.textContent = ">";
  promptLabel.style.color = "#4f4";

  const inputEl = document.createElement("input");
  Object.assign(inputEl.style, {
    flex: "1",
    background: "transparent",
    border: "none",
    outline: "none",
    color: "#fff",
    fontFamily: "monospace",
    fontSize: "13px",
  } satisfies Partial<CSSStyleDeclaration>);

  inputRow.append(promptLabel, inputEl);
  overlay.append(outputEl, inputRow);
  host.appendChild(overlay);

  // ── Command registry ──

  const commands = new Map<string, CommandHandler>();

  const register = (name: string, handler: CommandHandler) => {
    commands.set(name, handler);
  };

  const print = (text: string, color?: string) => {
    const line = document.createElement("div");
    if (color) line.style.color = color;
    line.textContent = text;
    outputEl.appendChild(line);
    outputEl.scrollTop = outputEl.scrollHeight;
  };

  const execute = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    print(`> ${trimmed}`, "#666");
    const parts = trimmed.split(/\s+/);
    const cmd = parts[0]!;
    const args = parts.slice(1);
    const handler = commands.get(cmd);
    if (handler) {
      const result = handler(args);
      if (result != null) print(result);
    } else {
      print(`unknown command: ${cmd}  (type "help")`, "#f88");
    }
  };

  // Apply persisted stats state immediately (before any command runs).
  statsPanel.style.display = statsVisible ? "block" : "none";

  // ── Built-in commands ──

  register("help", () => `commands: ${[...commands.keys()].sort().join("  ")}`);

  register("clear", () => { outputEl.innerHTML = ""; });

  register("stats", () => {
    statsVisible = !statsVisible;
    statsPanel.style.display = statsVisible ? "block" : "none";
    localStorage.setItem("newsmine-stats", statsVisible ? "1" : "0");
    return statsVisible ? "stats on" : "stats off";
  });

  // ── Open / close ──

  const setOpen = (next: boolean) => {
    isOpen = next;
    overlay.style.display = next ? "flex" : "none";
    if (next) {
      inputEl.value = "";
      inputEl.focus();
    }
  };

  // ── Keyboard handling ──

  inputEl.addEventListener("keydown", (e) => {
    e.stopPropagation(); // prevent game shortcuts while console is open
    if (e.key === "Enter") {
      execute(inputEl.value);
      inputEl.value = "";
    } else if (e.key === "Escape" || e.code === "Backquote") {
      setOpen(false);
    }
  });

  const onWindowKey = (e: KeyboardEvent) => {
    if (e.code === "Backquote") {
      e.preventDefault();
      setOpen(!isOpen);
    }
  };
  window.addEventListener("keydown", onWindowKey);

  // ── Frame update ──

  // EMA state for per-section timings
  let avgSim = 0, avgHot = 0, avgCold = 0, avgBelt = 0, avgItem = 0, avgBuild = 0;

  return {
    register,

    onFrame(snap: FrameSnapshot, items: Float32Array, timings?: FrameTimings) {
      if (!statsVisible) return;

      if (timings) {
        avgSim   = ema(avgSim,   timings.simMs);
        avgHot   = ema(avgHot,   timings.hotMs);
        avgCold  = ema(avgCold,  timings.coldMs);
        avgBelt  = ema(avgBelt,  timings.beltSyncMs);
        avgItem  = ema(avgItem,  timings.itemSyncMs);
        avgBuild = ema(avgBuild, timings.buildingsMs);
      }

      const fps  = perf.fps.toFixed(1).padStart(6);
      const avg  = perf.avgMs.toFixed(2).padStart(6);
      const max  = perf.maxMs.toFixed(2).padStart(6);
      const itemCount = String(items.length / ITEM_STRIDE).padStart(6);
      const beltCount = String(snap.belts.length).padStart(6);
      const tick = snap.tick.toLocaleString().padStart(6);

      const ms = (v: number) => v.toFixed(2).padStart(6);

      const ts = timings?.timeScale ?? 1;
      const tsLine = ts !== 1
        ? `timescale${ts === 0 ? "  PAUSED" : String(ts).padStart(7)}\n`
        : "";

      statsPanel.textContent =
        `fps      ${fps}\n` +
        `frame    ${avg}ms  max ${max}ms\n` +
        `─────────────────────────\n` +
        `sim      ${ms(avgSim)}ms\n` +
        `snap hot ${ms(avgHot)}ms\n` +
        `snap cold${ms(avgCold)}ms  (tick-only)\n` +
        `belts    ${ms(avgBelt)}ms  (tick-only)\n` +
        `items    ${ms(avgItem)}ms\n` +
        `buildings${ms(avgBuild)}ms\n` +
        `─────────────────────────\n` +
        `items    ${itemCount}\n` +
        `belts    ${beltCount}\n` +
        `tick     ${tick}\n` +
        tsLine;
    },

    destroy() {
      window.removeEventListener("keydown", onWindowKey);
      host.removeChild(overlay);
      host.removeChild(statsPanel);
    },
  };
}
