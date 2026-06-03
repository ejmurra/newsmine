// Build-variant badge — bottom-right corner.
// Shows which WASM binary is active (parallel w/ thread count, or sequential)
// and opens a popover to switch. Switching stores the choice in localStorage
// and reloads the page so the new module is fetched.

import type { BuildInfo } from "@/wasm/bridge";
import { switchBuild } from "@/wasm/bridge";

const PILL: Partial<CSSStyleDeclaration> = {
  display: "flex",
  alignItems: "center",
  gap: "6px",
  padding: "5px 10px",
  background: "rgba(0,0,0,0.72)",
  border: "1px solid rgba(255,255,255,0.12)",
  borderRadius: "6px",
  fontFamily: "monospace",
  fontSize: "11px",
  color: "#ccc",
  cursor: "pointer",
  userSelect: "none",
  whiteSpace: "nowrap",
};

function dot(color: string): HTMLElement {
  const el = document.createElement("span");
  Object.assign(el.style, { width: "7px", height: "7px", borderRadius: "50%", background: color, flexShrink: "0" });
  return el;
}

function label(text: string, dim = false): HTMLElement {
  const el = document.createElement("span");
  el.textContent = text;
  if (dim) el.style.opacity = "0.5";
  return el;
}

export function createBuildBadge(host: HTMLElement, buildInfo: BuildInfo): void {
  const { variant, threads } = buildInfo;

  // ── Popover ────────────────────────────────────────────────────────────────

  const popover = document.createElement("div");
  Object.assign(popover.style, {
    display: "none",
    flexDirection: "column",
    gap: "4px",
    position: "absolute",
    bottom: "calc(100% + 8px)",
    right: "0",
    background: "rgba(10,10,10,0.92)",
    border: "1px solid rgba(255,255,255,0.14)",
    borderRadius: "8px",
    padding: "6px",
    minWidth: "180px",
  } satisfies Partial<CSSStyleDeclaration>);

  function makeOption(v: "parallel" | "sequential", text: string, dimText: string, active: boolean): HTMLElement {
    const btn = document.createElement("button");
    Object.assign(btn.style, {
      display: "flex",
      alignItems: "center",
      gap: "8px",
      padding: "6px 10px",
      background: active ? "rgba(255,255,255,0.08)" : "transparent",
      border: "none",
      borderRadius: "5px",
      color: active ? "#fff" : "#999",
      fontFamily: "monospace",
      fontSize: "11px",
      cursor: active ? "default" : "pointer",
      textAlign: "left",
      width: "100%",
    } satisfies Partial<CSSStyleDeclaration>);
    btn.appendChild(dot(v === "parallel" ? "#4f4" : "#88f"));
    btn.appendChild(label(text));
    btn.appendChild(label(dimText, true));
    if (!active) {
      btn.addEventListener("click", () => switchBuild(v));
    }
    return btn;
  }

  const threadCount = navigator.hardwareConcurrency ?? 4;
  const cappedThreads = Math.min(threadCount, 8);

  popover.appendChild(makeOption("parallel",    "PARALLEL",    `${cappedThreads}t`, variant === "parallel"));
  popover.appendChild(makeOption("sequential", "SEQUENTIAL", "",                   variant === "sequential"));

  // ── Badge pill ─────────────────────────────────────────────────────────────

  const badge = document.createElement("div");
  Object.assign(badge.style, {
    ...PILL,
    position: "absolute",
    bottom: "8px",
    right: "8px",
    zIndex: "100",
  } as Partial<CSSStyleDeclaration>);

  const isParallel = variant === "parallel";
  badge.appendChild(dot(isParallel ? "#4f4" : "#88f"));
  badge.appendChild(label(isParallel ? "PARALLEL" : "SEQUENTIAL"));
  if (isParallel && threads > 0) {
    badge.appendChild(label(`${threads}t`, true));
  }

  // Caret
  const caret = document.createElement("span");
  caret.textContent = "▾";
  caret.style.opacity = "0.5";
  caret.style.fontSize = "9px";
  badge.appendChild(caret);

  badge.style.position = "absolute";
  badge.appendChild(popover);

  // Toggle popover on badge click
  let open = false;
  badge.addEventListener("click", (e) => {
    e.stopPropagation();
    open = !open;
    popover.style.display = open ? "flex" : "none";
    caret.textContent = open ? "▴" : "▾";
  });
  document.addEventListener("click", () => {
    if (open) {
      open = false;
      popover.style.display = "none";
      caret.textContent = "▾";
    }
  });

  host.appendChild(badge);
}
