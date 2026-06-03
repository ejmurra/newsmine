# NewsMine — Game Design Document

## 1. High Concept

**NewsMine** is a 2D top-down factory automation game in the spirit of *Factorio* and *shapez.io*, reskinned around the production of news. The player runs a newsroom from a blank map, harvesting raw **sources** (tips, documents, interviews, data feeds), routing them through belts and processing buildings, and combining them into **stories** of escalating quality and complexity. Stories are shipped to **distribution channels** for *Reach*, the game's primary progression currency.

The core loop is the classic factory loop — extract, transport, transform, deliver — but the fiction reframes every node. A miner becomes a *Stringer*. A smelter becomes a *Fact-Checker*. A blueprint becomes a *Beat*. The fantasy is being a newsroom *and* an industrial logistics nerd at once.

## 2. Pillars

1. **Belts, not bylines.** This is a factory game first. The news theme decorates the mechanics; it does not gate them behind writing minigames or text input. Everything is spatial, visual, and automatable.
2. **Truth is a recipe.** Story quality is an emergent property of the inputs and the processing pipeline. A story made from one anonymous tip is not the same artifact as one made from a tip + a corroborating document + an on-record interview, and the game rewards the difference.
3. **Readable factories.** Following shapez.io: every item on a belt should be glanceable. A reader looking at a screenshot should be able to tell what's being made.

## 3. Core Loop

```
Extract sources  →  Transport on belts  →  Process & combine  →  Package as story  →  Ship to channel  →  Earn Reach  →  Unlock new buildings & sources  →  Bigger factory
```

Inside that loop, the moment-to-moment activity is: place a building, route a belt, watch the throughput counter, and tune the bottleneck.

## 4. Resources — Sources

Sources are the raw materials. Each has a visual shape/color signature on the belt so factories stay readable.

| Tier | Source | Icon motif | Where it comes from | Notes |
|---|---|---|---|---|
| 1 | **Tip** | Speech bubble | Tip Line (passive node) | Cheap, infinite, unreliable. The "iron ore" of NewsMine. |
| 1 | **Press Release** | Folded paper | PR Wire node | Abundant, biased, low-trust. |
| 2 | **Quote** | Quotation mark | Stringer building consuming a Tip + on-site time | First refined source. |
| 2 | **Document** | Page with seal | FOIA Office (long cycle time) | Slow to produce but high-value. |
| 2 | **Photo** | Camera frame | Photographer building at a Scene node | Required by many high-tier stories. |
| 3 | **Interview** | Microphone | Reporter consuming Quote + Subject access | The backbone of feature stories. |
| 3 | **Data Set** | Bar chart | Data Desk consuming Document(s) | For data journalism recipes. |
| 3 | **Expert Take** | Glasses | Rolodex building (limited throughput) | Rate-limited; encourages buffering. |

Each source carries a **Credibility** rating (0–100): how trustworthy the input is. Credibility flows through the pipeline and determines the final Reach value of the story it ends up in. This is the equivalent of purity in Factorio — it makes routing decisions interesting and rewards investing in fact-checking infrastructure.

## 5. Buildings

### Extraction
- **Tip Line** — passive trickle of Tips. Free, place anywhere.
- **PR Wire** — steady stream of Press Releases.
- **Stringer** — produces Quotes; must be placed adjacent to a *Beat* tile (city, capitol, sports, tech, etc.).
- **FOIA Office** — slow Document producer; outputs once every N seconds.
- **Photographer** — produces Photos at Scene tiles.
- **Rolodex** — produces Expert Takes at a fixed rate; cannot be sped up.

### Transport
- **Belts** (3 tiers, faster + denser like Factorio).
- **Splitters** and **Mergers** for routing logic.
- **Pneumatic Tubes** — long-haul transport, faster than belts but no merging mid-run. The game's "trains" analogue.
- **Buffer Desks** — chests.

### Processing (single-input transforms)
- **Fact-Checker** — consumes a source, raises Credibility, takes time. Belt-throughput tradeoff.
- **Editor** — trims length, raises clarity, slight Credibility bump.
- **Translation Desk** — converts foreign-language sources into usable inputs.

### Assembly (multi-input recipes)
- **Newsroom** — the core assembler. Configurable recipe slot.
- **Investigations Desk** — high-tier assembler with more input slots and a longer cycle.
- **Wire Combiner** — quick-and-dirty assembler for low-tier briefs.

### Output
- **Newsstand** — ships physical stories; Reach scales with local population tile.
- **Web CMS** — ships digital stories; Reach scales with Credibility.
- **Cable Studio** — consumes Video-tagged stories; high Reach but demands Photo input.

## 6. Recipes — Stories

Recipes are visible in a tech-tree-style codex and execute in a Newsroom (or higher assembler). Each recipe takes inputs, time, and produces a typed Story item that travels on belts to a channel.

| Story Type | Recipe (minimum) | Cycle | Notes |
|---|---|---|---|
| **Brief** | 1 Press Release | Fast | The starter recipe. Low Reach. |
| **News Item** | 1 Tip + 1 Quote | Fast | Workhorse story. |
| **Local Story** | 1 Quote + 1 Photo | Medium | Newsstand bonus. |
| **Feature** | 1 Interview + 1 Photo + 1 Quote | Slow | Core mid-game output. |
| **Explainer** | 1 Expert Take + 1 Data Set | Medium | Web CMS bonus. |
| **Investigation** | 2 Documents + 1 Interview + 1 Quote | Very slow | Big Reach payoff. |
| **Data Story** | 1 Data Set + 1 Expert Take + 1 Photo | Slow | Requires Data Desk. |

### Story attributes (computed at assembly time)
- **Reach value** = base(recipe) × avg(Credibility) × channel fit.
- **Credibility** of the resulting story is the weighted average of inputs, dragged down by any unchecked source.
- **Tags** (Video / Local / National / Tech / etc.) propagate from sources and gate which channels accept the story.

This is the design equivalent of shapez's stacked/painted shapes: the *combination* of inputs is the puzzle, not just the count.

## 7. Progression

### Tech tree — *The Beats*
Reach is spent in a research-style tree of *Beats* the player can unlock:

- **City Desk** → Local Story, Photographer.
- **Politics** → FOIA Office, Investigation recipe.
- **Tech** → Data Desk, Explainer.
- **Culture** → Interview improvements, Feature bonuses.
- **Multimedia** → Cable Studio, Video tag system.

Each beat unlocks new sources, recipes, buildings, and map nodes.

### Map
Procedurally generated map with **Beat tiles** (resource patches): a *Capitol* tile lets a Stringer make political Quotes, a *Stadium* tile produces sports Quotes, etc. Like Factorio ore patches, these run out (the story moves on) and force the factory to expand.

Different tile types produce different source types — a Tech Campus tile will yield higher-Credibility Tech-tagged sources, making tile selection and routing central to factory design.

## 8. UI / Readability

- **Belt items**: each source has a unique silhouette (speech bubble, microphone, page-with-seal). Stories use composite icons that visibly stack their inputs — a Feature shows a tiny mic + camera + quote, like shapez's shape badges.
- **Credibility ring**: a thin colored ring around any source/story icon, green→red. Visible from normal zoom.
- **Throughput overlay**: hover a building to see in/out rates per cycle.
- **Codex**: full recipe browser, searchable, with per-recipe sample blueprints.

## 9. Endgame

Sandbox **Media Empire** mode: the player acquires competing outlets (new map regions), each with their own demand profiles and tile compositions. The goal is maximizing total Reach across all active channels — a pure throughput and logistics puzzle.

## 10. What's deliberately *not* in scope

- No writing minigame. No text input. No moral choice prompts.
- No real-world political content or named figures. Topics are generic. The game is about the *plumbing* of news, not its content.
- No antagonist systems (no Heat, no Corrections mechanic, no News Fatigue).
- No time-gated News Cycles or external demand shocks — the factory's own throughput ceiling is the only constraint.
- No PvP. No live service. Single-player with optional co-op factories (stretch).

## 11. Open Questions

- Should Credibility be a single scalar or a vector (accuracy / bias / sourcing)? Vector is richer but harder to surface in UI. Lean scalar for v1.
- Are Belt tiers (speed/density) sufficient for mid-game complexity, or do we need Pneumatic Tubes to carry the "trains" moment?
- Map depletion rate: how fast should Beat tiles run dry? Too fast forces expansion before the player is ready; too slow removes the "expand or stagnate" tension.
- Co-op: shared factory or adjacent factories trading stories on a wire? The latter is more interesting but doubles the design surface.
