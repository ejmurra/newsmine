// Recipe codex modal. Browseable list of recipes, gated by the player's
// unlocked beats. Build as DOM; mount lazily when the codex hotkey fires.

export interface Codex {
  open(): void;
  close(): void;
  destroy(): void;
}

export function createCodex(_host: HTMLElement): Codex {
  // TODO: render recipe list from a static design-data import.
  return {
    open() {},
    close() {},
    destroy() {},
  };
}
