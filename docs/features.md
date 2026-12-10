# Original feature brief

This document records the initial design for Path of Exile 1. See the [user guide](mvp.md) for current controls and behavior.

## Desktop workflow

Open a normal Windows window that the player can move, minimize and maximize. Preserve its size and position when crafting starts. Put language, theme and shortcut settings at the top right.

Let the player choose an item category (equipment, flask, map or jewel), an item type, a footprint and a crafting strategy. Include bows, staves, daggers, cluster jewels and other game categories. Size must be independent of type because bows and shields vary. Examples include a 1×3 wand and a 2×4 bow.

## First strategy

Start with Alteration plus optional Augmentation. With Augmentation disabled, roll only Alterations. Warn about the extra cost when the player wants both a prefix and a suffix. With Augmentation enabled, fill an open side if the other side already matches and the target needs another modifier.

Keep the currency in the stash and apply it to inventory items. Right-click a stack to select it and left-click the item to apply it. Read the result after each use. Keep matches, repeat on misses and warn when currency runs out.

For repeated rolls, select Alteration once and hold Shift across applications. If a wanted suffix leaves room for a prefix, or vice versa, hold Alt while keeping Shift down to apply Augmentation immediately where supported. Resume the Alteration sequence without selecting the stack again.

## Filters and item data

Show prefixes on the left and suffixes on the right. Give each side a search field, a scrollable candidate list and a separate list of selected modifiers. Support a minimum acceptable tier and an option to accept any selected modifier on that side. For example, a T4 flat physical damage target accepts T4 through T1.

Use a current Craft of Exile catalog. Store modifier text, tiers, value ranges and required item levels in JSON. Read clipboard descriptions while hovering over items. Use advanced descriptions for tier information. Skip wrong bases and items below the required level.

## Layout and progress

Record the source tab button and cells, inventory work area, currency locations and output tab. Show a preview when hovering over saved positions. Support configurable delays after clicks and tab changes.

Scan bases before crafting to establish progress. Show a progress bar and identify the item involved in an error. Process inventory batches until no eligible bases remain. The original sketch allowed carrying items on the cursor. The current app uses quick transfer and unloads the whole batch together.

Pause on manual mouse movement. Resume from the interrupted operation and reopen the correct tab. Support creating, saving, renaming, deleting and copying presets as Markdown.

## First acceptance scenario

1. Put utility flasks in one source tab. Choose one required prefix and several acceptable suffixes. Enable **Any** for suffixes.
2. Mark the currency tab and the Alteration and Augmentation stacks.
3. Clear unrelated inventory items and mark the usable cells.
4. Mark the output tab and check available space.
5. Start the run. Observe progress, pause and resume, and confirm that every result meets the target.

## Layout and shortcut revisions

- Organize the layout by stash tab. Allow multiple tabs per role, such as two sources and one Quad output. Share the character inventory across tabs.
- Prefer cells for currency, bases, inventory and results. Reserve point targets for tab buttons. Allow individual slots and rectangular groups.
- Offer 12×12 regular, 24×24 Quad and 1×1 presets. Default currency to a single cell and allow additional stacks.
- The initial F9/F10 proposal evolved into configurable NumPad shortcuts. NumPad 1 starts or resumes, NumPad 2 stops and NumPad 3 toggles click-through. Start mapping from the relevant card.
