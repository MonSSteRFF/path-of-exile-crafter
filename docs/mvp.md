# Getting started with PoE Crafter

Run `poe_crafter.exe` from the extracted folder. For a local build, run `cargo build --release` and open `target/release/poe_crafter.exe`. The app saves settings in `saves/presets.json` and runtime in `saves/runtime-ms.txt`. Markdown dialogs start in `saves/`. On launch, the app moves legacy files from beside the executable if the destination does not already exist. Existing saves take priority. Logs stay in `logs/`.

> [!CAUTION]
> Use only with [LocalExile](https://github.com/LocalExile/LocalExile). PoE Crafter is independent of Grinding Gear Games. Automating gameplay on official servers without prior written permission violates the [Terms of Use](https://www.pathofexile.com/legal/terms-of-use-and-privacy-policy) (section 7, paragraph c) and can result in an account ban.

## First batch of utility flasks

1. Open Path of Exile 1 in windowed or borderless mode. Use English item text. Open your stash and inventory. Keep tab buttons in fixed positions.
2. Start with one Normal or identified Magic utility flask. Hover over it and press Ctrl+Alt+C. Paste into a text editor to confirm the base, item level and any explicit modifiers are readable.
3. In Filters, choose Flask and Utility Flask. Select an exact base to exclude other flask types. Set the footprint, usually 1×2. Pick a prefix and acceptable suffixes, select the weakest acceptable tier for each and enable **Any** on the suffix side if one match is enough.
4. In Layout, use the plus buttons to add source, inventory and output cards. Rename cards in place. Record each stash tab button with the next click in the game. Esc cancels. Hover over saved coordinates to preview the location and use the cross to remove it. Inventory regions are shared and must not overlap.
5. Drag a rectangle around the cells with the left mouse button. Move the frame to adjust it or drag outside to redraw. Check the estimated rows and columns, from 1 to 24, then apply. Quick layouts include 12×5 inventory, 12×12 regular and 24×24 Quad tabs. Click or drag over the preview to include or exclude cells. Highlight the entire footprint of each item.
6. Assign currency as described below. Review the target and press Start. The app focuses the game without clicking, checks currency and scans the marked cells. Reading items replaces the system clipboard.
7. Moving the mouse pauses crafting. If a transfer was interrupted, leave items in place. Resume checks the transfer before continuing. You can use the interface while paused. The current batch keeps its original filters and layout. Updated delays take effect on resume.

Stop and crafting errors clear the queue and progress. Currency totals remain visible until the next run.

## Controls and visibility

| Key | Default action |
| --- | --- |
| NumPad 1 | Start or resume |
| NumPad 2 | Stop and reset the queue |
| NumPad 3 | Toggle click-through mode |

Click an action in Settings and press a key with optional Ctrl, Alt or Shift. Esc cancels. Release modifiers to start crafting. You can use Alt+Tab or enable Always on top.

During crafting, clicks pass through the window. Pausing or finishing restores interaction. Manual click-through defaults to 40% visibility. Press the shortcut again to restore the window.

Hover over an eye in Settings to preview visibility. Adjust the crafting window, manual overlay, currency scan, point selection, backgrounds and grid separately. Selection backgrounds default to black at 0% visibility. A nearly invisible layer still intercepts clicks during mapping. The preview itself does not capture game clicks.

## Moving a batch

Eligible Normal and Magic items already in the marked inventory join the first batch. Move items you want to preserve out of those slots. Ineligible items stay in place and their slots are excluded. Leave source areas unset to craft from inventory alone.

The app fills free slots from source tabs with Ctrl+Shift+left click. The game chooses the destination, so mark all places where transferred items may land. The app locates the batch, crafts every item and only then unloads results with the same shortcut.

For a dedicated output such as a Flask Tab, enable **Skip slot checks**. Only the tab button is required. Existing grid settings return if you disable the option. The app still verifies that each item leaves the inventory.

If an item remains, the app tries the next output. When all outputs are unavailable, it pauses. Free space and resume to retry that item without rerolling it.

## Currency decisions

- **Transmutation.** Assign a stack when using Normal bases. Before rolling Alterations, the app holds Shift and transmutes Normal items across the batch. It verifies each change to Magic. Items that already match wait for unloading.
- **Alteration.** The app can reuse a selected stack with Shift. It reads the item after each roll and stops if repeated readings suggest that nothing changed.
- **Augmentation.** Enable this to fill a missing affix when the other side matches and the recipe permits it. The Shift+Alt shortcut is automatic when the mapped stack allows it. Otherwise the app selects the assigned orb directly.
- **Annulment.** Enable separately and assign a stack. After an Alteration rolls one wanted and one blocking modifier, the app can try one removal if that could finish the item or allow Augmentation. Losing the wanted modifier restarts Alterations. Keeping it triggers another target check and optional Augmentation. A failed Augmentation does not trigger a second Annulment. An unconfirmed removal stops the run.

Assign multiple stacks through saved points or grid cells. You can copy the Alteration grid dimensions and bounds while keeping separate cell selections. When a stack runs out, the app checks other mapped stacks. If none remain, replenish currency and inspect the inventory before restarting.

## Finding currency

1. Add a card for each currency tab and record its button. Identical coordinates on different tabs are independent. Open the corresponding tab in the game.
2. Choose the Currency/Essence layout, regular 12×12 or Quad 24×24. Start the scan or assign stacks manually.
3. Leave the mouse alone while the scanner reads English descriptions with Ctrl+C. Moving it or pressing Stop cancels without replacing the layout.
4. Expand the last scan to see each confirmed stack, quantity and coordinates. Hover over a row to highlight its position.

Scanning updates only the selected tab. For each supported orb found, the scanner updates or creates its first card. Extra manual assignments remain. Check old positions if an orb was missing. Other currencies and essences may appear in the report.

## Open prefixes and suffixes

Orange filters set minimum and maximum free slots on either side. They remain mandatory with **Any** enabled. Magic crafting allows zero or one open slot per side. A minimum of one keeps that side empty. A maximum of zero requires an affix. Use × to clear a condition.

For example, select several prefixes, accept any of them and require one open suffix. Only items with a matching prefix and no suffix qualify. Augmentation would fill the reserved slot, so the app skips it. Resolve conflicting requirements before starting. See the [custom workflow proposal](custom-craft-feature.md) for future branching rules.

## Statistics and estimates

The app tracks clicks, completed and skipped items, currency applications by type and total spending. Counts come from application clicks. A missed input or disconnect can leave the actual balance different. CPS and CPM average clicks over active crafting time, excluding pauses. A zero cap disables that limit.

The estimate for a modifier is the mean number of Alterations needed for its selected tier or better, without Augmentation. It assumes all tiers are available. Half of rolls draw one weighted affix from the combined pool. The other half draw one from each side. A complete pair can cost considerably more. Estimates are not spending limits.

## Cursor and timing

| Setting | Normal default | Speed mode default |
| --- | --- | --- |
| After click | 150 ms | 0 ms |
| Tab switch | 500 ms | 30 ms minimum |
| Item inspection | 30 ms | 11 ms |
| Extra delay | 0–10 ms | None |
| Movement | Curved, 50 ms ±25% | Instant |
| Click caps | 5 per rolling second, 240 per rolling minute | Disabled |

Batch verification waits at least 25 ms before its first read. Short cursor corrections take about a quarter of the configured travel time. The app checks cursor position before clicking. Extra delay varies per click, including tab changes.

Click spread defaults to 40% of the available margin from the cell center and applies to both mouse buttons. Zero centers clicks. Repeated Shift clicks on one item stay within one pixel per axis of the anchor. For manual points without a measured grid, the app checks the nearby item text. Identical descriptions cannot distinguish adjacent items, so mark centers carefully. Tab buttons use the recorded coordinates.

**i am speed mode (localexile)** is shared between Crafter and Settings. Its separate inspection and tab delays appear when enabled. Inactive normal settings retain their values. Click spread remains active. The app does not detect the client automatically.

These defaults are application settings. GGG publishes [API limits and macro guidance](https://www.pathofexile.com/developer/docs). No confirmed gameplay click threshold is available. Slower automation still falls under the terms linked above.

## Sharing presets

Export Markdown writes one preset. Copy Markdown puts the same content on the clipboard. The JSON block contains the name, filters, layout and coordinates. Global settings stay local. On narrow windows, look in the More menu.

Import adds and selects a preset. Duplicate names receive a number. The JSON name takes precedence over the heading. Older shared currency layouts migrate into one tab. Recheck coordinates and grid dimensions on a different computer.

## Logs

Each launch creates a session file in `logs/`. The app keeps the latest five. Look for `STATUS` transitions, `STAGE` changes and `BATCH` slot readings. Logs also record focus changes, coordinates, currency checks, crafting decisions and stop reasons. Click events have a separate journal in `logs/clicks/`.

## Modifier catalog

The executable embeds a snapshot of ordinary modifiers from [Craft of Exile](https://www.craftofexile.com/). To refresh it, download the [data](https://www.craftofexile.com/json/data/main/poec_data.json) and [English names](https://www.craftofexile.com/json/data/lang/poec_lang.us.json). From the repository root, run the following command and rebuild.

```sh
node tools/catalog.cjs poec_data.json poec_lang.us.json
```

Matching uses modifier text and the tier from advanced descriptions. Differences in wording can cause missed matches. Utility flasks are the initial test case. Verify other categories in the client before committing a large batch.
