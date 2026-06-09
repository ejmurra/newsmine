// Top-left menu button → dropdown with Settings and Scenarios.
//
// All styling is inline so there's no separate stylesheet to maintain.
// Clicks outside the panel close it.

import type { Sim } from "@/wasm/bridge";
import type { FrameSnapshot } from "@/wasm/types";

export interface Menu {
  draw(snap: FrameSnapshot): void;
  destroy(): void;
}

const PANEL_BG   = "rgba(15,15,20,0.95)";
const BORDER     = "1px solid rgba(255,255,255,0.08)";
const ITEM_HOVER = "rgba(255,255,255,0.07)";

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  styles: Partial<CSSStyleDeclaration> = {},
): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  Object.assign(e.style, styles);
  return e;
}

function divider(): HTMLHRElement {
  const hr = document.createElement("hr");
  Object.assign(hr.style, {
    margin: "4px 0",
    border: "none",
    borderTop: "1px solid rgba(255,255,255,0.08)",
  } satisfies Partial<CSSStyleDeclaration>);
  return hr;
}

export function createMenu(host: HTMLElement, sim: Sim): Menu {
  // ── Button ──────────────────────────────────────────────────────────────
  const btn = el("button", {
    position: "absolute",
    top: "10px",
    left: "10px",
    padding: "5px 10px",
    background: PANEL_BG,
    border: BORDER,
    borderRadius: "6px",
    color: "#eee",
    fontSize: "13px",
    cursor: "pointer",
    display: "flex",
    alignItems: "center",
    gap: "6px",
    backdropFilter: "blur(4px)",
    zIndex: "100",
    fontFamily: "system-ui, sans-serif",
  });
  btn.textContent = "☰  NewsMine";

  // ── Panel ────────────────────────────────────────────────────────────────
  const panel = el("div", {
    position: "absolute",
    top: "38px",
    left: "10px",
    width: "220px",
    background: PANEL_BG,
    border: BORDER,
    borderRadius: "8px",
    padding: "4px 0",
    backdropFilter: "blur(8px)",
    zIndex: "100",
    display: "none",
    fontFamily: "system-ui, sans-serif",
    fontSize: "13px",
    color: "#eee",
    boxShadow: "0 8px 24px rgba(0,0,0,0.5)",
  });

  // ── Settings item (stub) ─────────────────────────────────────────────────
  const settingsItem = menuItem("⚙  Settings", true);
  panel.appendChild(settingsItem);
  panel.appendChild(divider());

  // ── Scenarios item ───────────────────────────────────────────────────────
  const scenariosItem = menuItem("▶  Scenarios");
  panel.appendChild(scenariosItem);

  const scenarioList = el("div", {
    display: "none",
    padding: "2px 0 4px 0",
    maxHeight: "calc(100vh - 120px)",
    overflowY: "auto",
    overflowX: "hidden",
  });
  panel.appendChild(scenarioList);

  function buildScenarioList() {
    scenarioList.innerHTML = "";
    const scenarios = sim.listScenarios();
    for (const s of scenarios) {
      const row = el("div", {
        padding: "7px 16px 7px 28px",
        cursor: "pointer",
        lineHeight: "1.3",
      });
      const name = el("div", { fontWeight: "500", color: "#e2e8f0" });
      name.textContent = s.name;
      const desc = el("div", { fontSize: "11px", color: "#64748b", marginTop: "1px" });
      desc.textContent = s.description;
      row.appendChild(name);
      row.appendChild(desc);

      row.addEventListener("pointerenter", () => {
        row.style.background = ITEM_HOVER;
      });
      row.addEventListener("pointerleave", () => {
        row.style.background = "";
      });
      row.addEventListener("click", () => {
        sim.loadScenario(s.id);
        closePanel();
      });
      scenarioList.appendChild(row);
    }
  }

  let scenariosOpen = false;
  scenariosItem.addEventListener("click", () => {
    scenariosOpen = !scenariosOpen;
    if (scenariosOpen) {
      buildScenarioList();
      scenarioList.style.display = "block";
      scenariosItem.querySelector<HTMLSpanElement>(".arrow")!.textContent = "▼";
    } else {
      scenarioList.style.display = "none";
      scenariosItem.querySelector<HTMLSpanElement>(".arrow")!.textContent = "▶";
    }
  });

  // ── Toggle ───────────────────────────────────────────────────────────────
  let open = false;

  function openPanel() {
    open = true;
    panel.style.display = "block";
    btn.style.borderColor = "rgba(255,255,255,0.2)";
  }

  function closePanel() {
    open = false;
    panel.style.display = "none";
    btn.style.borderColor = "rgba(255,255,255,0.08)";
    scenariosOpen = false;
    scenarioList.style.display = "none";
    const arrow = scenariosItem.querySelector<HTMLSpanElement>(".arrow");
    if (arrow) arrow.textContent = "▶";
  }

  btn.addEventListener("click", (e) => {
    e.stopPropagation();
    open ? closePanel() : openPanel();
  });

  const onDocClick = () => { if (open) closePanel(); };
  panel.addEventListener("click", (e) => e.stopPropagation());
  document.addEventListener("click", onDocClick);

  host.appendChild(btn);
  host.appendChild(panel);

  return {
    draw(_snap) {
      // Reserved for future stat display in the button (reach, tick, etc.)
    },
    destroy() {
      document.removeEventListener("click", onDocClick);
      btn.remove();
      panel.remove();
    },
  };
}

function menuItem(label: string, disabled = false): HTMLDivElement {
  const item = el("div", {
    padding: "8px 14px",
    cursor: disabled ? "default" : "pointer",
    color: disabled ? "#4b5563" : "#e2e8f0",
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
  });

  // Split label so we can replace the leading arrow with a class-tagged span.
  const hasArrow = label.startsWith("▶");
  if (hasArrow) {
    const arrowSpan = document.createElement("span");
    arrowSpan.className = "arrow";
    arrowSpan.textContent = "▶";
    arrowSpan.style.marginRight = "6px";
    arrowSpan.style.fontSize = "10px";
    item.appendChild(arrowSpan);
    const text = document.createElement("span");
    text.style.flex = "1";
    text.textContent = label.replace("▶  ", "");
    item.appendChild(text);
  } else {
    item.textContent = label;
  }

  if (!disabled) {
    item.addEventListener("pointerenter", () => {
      item.style.background = ITEM_HOVER;
    });
    item.addEventListener("pointerleave", () => {
      item.style.background = "";
    });
  }
  return item;
}
