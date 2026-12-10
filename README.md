# PoE Crafter

**0.0.1 · Windows · Path of Exile 1 · LocalExile**

PoE Crafter automates Alteration crafting in Path of Exile 1 on Windows. Choose a base and the modifiers you want, mark your inventory and stash tabs, and let the app process items in batches.

[Downloads](https://github.com/MonSSteRFF/path-of-exile-crafter/releases) · [User guide](docs/mvp.md) · [Release notes](docs/releases/0.0.1.md) · [Roadmap](docs/backlog.md)

> [!CAUTION]
> **Use PoE Crafter only with [LocalExile](https://github.com/LocalExile/LocalExile).**
>
> PoE Crafter is an independent project. It is not affiliated with or endorsed by Grinding Gear Games (GGG). Automating gameplay on official servers without prior written permission from GGG violates the [Path of Exile Terms of Use](https://www.pathofexile.com/legal/terms-of-use-and-privacy-policy) (section 7, paragraph c) and may result in an account ban.

## Features

| Area | What you can do |
| --- | --- |
| Crafting | Transmute Normal items in one pass. Roll Magic items with Alterations and optionally use Augmentations and Annulments. |
| Filters | Choose bases, tiers and open affix slots. Inspect modifier weights and estimated attempts. |
| Inventory | Include eligible items already in your inventory and fill spare slots from the stash. |
| Stash | Map multiple tabs, scan for currency and pause when output tabs fill up. |
| Presets | Save changes automatically and share named recipes as Markdown. |
| Statistics | Track currency applications, active crafting time, click rates and errors. |
| Interface | Choose English or Russian, light or dark mode, shortcuts and window transparency. |

## Getting started

Download the ZIP from [Releases](https://github.com/MonSSteRFF/path-of-exile-crafter/releases).

1. Extract the ZIP and run `poe_crafter.exe`.
2. Open LocalExile in windowed or borderless mode. Use English item descriptions and open your stash.
3. In **Filters**, choose the item, its size and the modifiers you want.
4. In **Layout**, mark your inventory, currency and output tabs. Add source tabs if you want to load more bases.
5. Review the target in **Crafter** and press **Start**.

> [!WARNING]
> Start with a small batch. The app spends currency and can reroll eligible items already in the marked inventory slots. Move anything you want to keep unchanged out of those slots.

### Shortcuts

| Default shortcut | Action |
| --- | --- |
| `NumPad 1` | Start a batch or resume after a pause |
| `NumPad 2` | Stop and clear the queue |
| `NumPad 3` | Toggle click-through mode |

To rebind an action, click its button in Settings and press a key, optionally with Ctrl, Alt or Shift. Esc cancels recording.

### Local files

- `saves/presets.json` stores settings and presets. Markdown dialogs open in `saves/` by default.
- `saves/runtime-ms.txt` stores cumulative runtime.
- `logs/` contains session logs and click history.

## Roadmap

| Version | Planned work |
| --- | --- |
| 0.2 | Currency budgets and feasibility checks |
| 0.3 | Tab priorities, multi-tab scans and display profiles |
| 0.4 | AND/OR groups and exact values within tiers |
| 0.5 | Batch history and recovery |
| 0.6 | Map and jewel filters |
| 0.7 | [Custom crafting steps](docs/custom-craft-feature.md) with success and failure branches |
| 1.0 | Stable release |

Plans may change. See the [backlog](docs/backlog.md) for details.

## Contributing

Report bugs and suggestions in [Issues](https://github.com/MonSSteRFF/path-of-exile-crafter/issues). Target `main` for pull requests. See [Contributing](CONTRIBUTING.md) for local builds and review guidelines.
