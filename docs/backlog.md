# PoE Crafter roadmap

Before spending the first orb, I want to know which items the app will touch, how much it can spend and where each result will go.

This is a proposal. Release numbers describe the intended order. Dates and scope may change after playtesting. Some milestones extend features already available in the [current app](mvp.md). See the [original brief](features.md) for context.

## Player priorities

| Priority | Concern | Proposed improvement |
| --- | --- | --- |
| P0 | Losing a valuable roll or spending the entire stash | Dry runs, protected modifiers and budgets |
| P0 | Recovering items after a transfer error | Per-item history and a fresh inventory check |
| P1 | Mapping the same stash every league | Layout profiles independent of recipes |
| P1 | Accepting several combinations | Condition groups and explanations using real items |
| P1 | Combining two sources into one Quad output | Routing and space checks |
| P2 | Knowing whether a batch paid off | Cost per success, history and manual sale prices |

## 0.2 · Spending limits and checks before starting

### Warn about impossible targets

Show required and available prefixes and suffixes whenever filters change. Account for rarity, exact base, experimental Heist bases, Breach restrictions, occupied or fixed modifiers, exclusive groups and item level. Alternatives under **Any** consume one slot. Highlight conflicts and block impossible recipes. List unsuitable items separately in mixed batches before spending currency.

Test a regular ring, a Helical Ring, body armour and a flask. Requiring two suffixes on a Magic item should trigger an immediate warning. Switching to **Any** should clear it if the remaining conditions are feasible.

- [ ] Scan without moving items or spending currency. Report eligible bases, free slots and orb counts.
- [ ] Explain skipped cells with type, rarity, item level and reason. Distinguish empty cells from failed reads.
- [ ] Set per-item and per-batch limits for each currency. Reserve a minimum stash balance. Check every limit before spending.
- [ ] Read starting modifiers. Set aside protected rolls for manual review even if the full target is incomplete.
- [ ] Compare application clicks with stack changes. Flag uncertain totals as estimates.
- [ ] Keep shortcut remapping, conflict checks and persistence covered by tests. The original mapping shortcut proposal evolved into NumPad 3 for click-through. NumPad 1 starts or resumes and NumPad 2 stops.

**Acceptance test.** Run ten utility flasks including an existing match and a low-level base. Preserve the match, explain the skip and stop before exceeding the budget.

## 0.3 · Multiple stash tabs

- [ ] Name tabs and assign roles, buttons and multiple non-overlapping regions. Share inventory across tabs.
- [ ] Use cells for items and point targets for tab buttons. Support exclusions, separate regions and copying grids.
- [ ] Prioritize sources and backup stacks. Route finished, unfinished and manual-review items separately.
- [ ] Check the full footprint, occupied cells and gaps. Highlight overlaps before starting.
- [ ] Save layouts by resolution and interface scale. Recheck reference points after moving the game window.
- [ ] Scan multiple tabs, preview differences and confirm new positions. Flag missing stacks and identify each source tab.

**Acceptance test.** Process two regular source tabs with a currency tab and a Quad output. When the destination fills, pause before picking up another item.

## 0.4 · Recipes players can share

- [ ] Combine AND/OR groups, alternative pairs, minimum match counts, required modifiers and exclusions.
- [ ] Set thresholds within a tier. Choose a line and comparison direction for hybrid modifiers.
- [ ] Explain incompatible groups, base restrictions, insufficient item level and slot conflicts.
- [ ] Evaluate pasted item text. Show each condition, the next action and its reason.
- [ ] Preview Markdown and JSON imports. Separate shared goals from coordinates, shortcuts and budgets. Flag obsolete modifiers after catalog updates.
- [ ] Parse English and Russian item text and search both languages independently of the interface language.

**Acceptance test.** Another player imports a flask recipe, maps their stash and gets the same decision for both language versions of an item.

## 0.5 · History and recovery

- [ ] Record original text, result, spending, time, source cell and last confirmed location per item. Explain stops without requiring technical logs.
- [ ] End the run on error. Offer a separate reconciliation of stash, inventory and pending transfers. Preview remaining work before restarting.
- [ ] Provide distinct sounds for success, budget exhaustion and errors, with volume, quiet mode and a tray summary.
- [ ] Calculate cost per attempt and per success including failures, bases and exchange rates. Separate realized sales from estimated remaining inventory value.
- [ ] Export CSV for league comparisons and a short shareable summary.

**Acceptance test.** Interrupt a transfer. Show the last confirmed operation, exclude finished items on rescan and retain spending against the budget.

## 0.6 · Maps and jewels

- [ ] Add required and forbidden map modifiers, minimum quantity, rarity and pack size, per-character profiles and a preview for poe.re imports.
- [ ] Route ready, rejected and changed maps separately. Require explicit Vaal use and inspect again after corruption.
- [ ] Filter cluster jewels by enchantment, passive count, key modifiers and notable combinations.
- [ ] Score regular and Abyss jewels by weight and accept different combinations for different builds.
- [ ] Add Chaos and Alchemy plus Scouring strategies for Rare items with separate budgets and protected rolls.

**Acceptance test.** Every map either fits the selected build or goes to a separate area with an explanation.

## 0.7 · Multi-step crafting

See the [workflow editor prototype](custom-craft-feature.md).

- [ ] Define transitions for Alteration → Augmentation → Regal, including a result check and explicit failure handling.
- [ ] Select essence family and strength from available stock. Include the guaranteed modifier and a spending cap.
- [ ] Check resonator recipes, fossil availability and attempt cost before assembly.
- [ ] Set separate Ichor and Ember goals and protect the completed side.
- [ ] Require explicit selection and individual caps for risky actions such as Annulment and Exalted Orbs. Offer manual confirmation per step.

**Acceptance test.** Preview branches on sample items, limit each component and stop before a risky step.

## 1.0 · Stable release

- [ ] Test setup through reporting on regular, Currency, Essence and Quad tabs, with multiple monitors and Windows scaling levels.
- [ ] Build an anonymized bilingual regression corpus covering hybrid modifiers, decimals, enchantments, fractured and corrupted items.
- [ ] Version catalog updates by league, check recipe compatibility and support rollback.
- [ ] Test preset migration and backup restoration. Add guided setup with a trial scan.

**Acceptance test.** A new player can configure a first batch independently. Upgrading preserves recipes, layouts and shortcuts.

## Unscheduled ideas

- Compare socket, link and colour costs between currency and the crafting bench.
- Estimate Harvest exchange returns using league prices, lifeforce, trade volume and manual price overrides.
- Sort divination cards by list and value.
- Estimate success probability and spending distributions with the data version shown.
- Investigate Path of Exile 2 item text, currencies and mechanics separately.

## Revisiting priorities

After each trial batch, record missed bases, incorrect currency uses, manual interventions and setup time. Prioritize reproducible rerolls of completed items, overspending and lost item locations ahead of new crafting methods.
