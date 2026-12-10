# Custom crafting workflows

This proposal describes a future recipe editor. Each step applies a currency, reads the item and chooses what to do next. Version 0.0.1 already supports mandatory open-slot filters in the standard crafting method.

## Original prototype

![Three step cards with separate success and failure routes](custom-craft-prototype.png)

The prototype places steps 1 and 2 side by side, with step 3 below step 1. The bottom-right space is empty. Each outlined card contains:

1. A step number at the top left and **Remove** at the top right.
2. A full-width **Use currency** selector. One visit applies the selected currency once.
3. A **For result** section with prefixes on the left and suffixes on the right.
4. Two visible destinations in brackets. **When failed** is on the left and **When success** is on the right.

| Step | When failed | When successful |
| --- | --- | --- |
| 1 | Repeat step 1 | Go to step 2 |
| 2 | Repeat step 2 | Go to step 3 |
| 3 | Return to step 1 | Send to results |

A miss on step 2 spends the currency for step 2 again. A miss on step 3 restarts step 1 on the same item. Only a successful third step finishes this example. The mockup leaves currencies and modifiers unspecified.

## Required behavior

Read the item again after every application. For an essence, check the remaining modifiers alongside the guaranteed property. The player chooses both destinations independently for every step.

### Mandatory open-slot filters

These additional requirements are separate from the drawing. Offer two orange conditions in each affix list for every item. Mark selected conditions **Required** and use integer counts in place of tiers.

| Condition | Passes when |
| --- | --- |
| Minimum open prefixes | Free prefixes ≥ minimum |
| Maximum open prefixes | Free prefixes ≤ maximum |
| Minimum open suffixes | Free suffixes ≥ minimum |
| Maximum open suffixes | Free suffixes ≤ maximum |

An unset bound imposes no restriction. Equal bounds require an exact count. Reject a minimum above the maximum or an impossible count for the base and rarity. Subtract occupied explicit affixes from the actual capacity. A guaranteed essence modifier occupies a slot. Count a multi-line hybrid affix once. Implicits consume no explicit slots. Open-slot conditions have no spawn weight and do not enter attempt estimates.

### Combining conditions

- Evaluate regular modifiers independently on each side. **Any** requires one selected modifier at the requested tier or better. Otherwise require all selected modifiers. An empty list passes.
- Every enabled orange condition must pass even under **Any**. A passing slot check cannot satisfy a regular modifier requirement.
- Take the success branch only when both sides and all mandatory checks pass. A step may contain only slot checks.
- Take the failure branch only after a reliable read shows a mismatch. Stop for inspection if the relevant modifier or slot count cannot be determined.

## Proposed editor behavior beyond the prototype

Choose the item and size in Filters, then select **Custom workflow** as the crafting method. Save the workflow and layout in the preset.

Use **Add step** to create a numbered card with an editable name. Configure three things per card.

1. **Action.** Apply one currency or just inspect the item. For an essence, choose family and strength. Resolve the source from mapped currency tabs.
2. **Conditions.** Keep prefixes on the left and suffixes on the right. Give each side independent tiers and an **Any** toggle. Display guaranteed essence modifiers separately.
3. **Destinations.** On each branch, choose a named step, repeat, send to results or stop. Only visiting an application step spends currency.

Allow renaming and reordering without breaking references. If a target is deleted, highlight the broken branch and require a replacement before starting.

### Two-step essence example

The target ring needs its guaranteed essence modifier, either fire or cold resistance at T2 or better, and exactly one open prefix for further crafting.

**Step 1.** Apply one essence and read the ring. Select both resistances at T2 with **Any** enabled. Set both orange prefix bounds to one.

**Step 2.** Store the ring and advance to the next base. A player could instead continue with another crafting step.

| Result after step 1 | Decision |
| --- | --- |
| T1 fire, one open prefix | Success → step 2 |
| T2 cold, two open prefixes | Failed → step 1, above maximum |
| T1 fire, no open prefix | Failed → step 1, below minimum |
| Only T3 cold, one open prefix | Failed → step 1, tier too low |
| Unreadable item | Stop without applying another essence |

Suppose the player sets a limit of 20 essences per ring. Check the twentieth result. If it passes, take step 2. Otherwise stop before spending a twenty-first essence.

### Execution, limits and recovery

Show the current item, step, attempt, spending and last transition in Crafter. Explain each condition with actual and required values. For example, “Step 1 failed. Found 0 open prefixes, required 1.”

Before starting, validate the entry step, destinations, layout and feasible ranges. Offer attempt or spending caps for loops. Reject cycles that only inspect an unchanged item.

Stop clicking on manual stop, depleted stock, exhausted limits, lost items, read errors or unconfirmed transfers. Show the reason. Leave the item in place if a transfer has not started. If interrupted mid-transfer, explain what to inspect.

On resume, reconcile the item and step. If currency may already have been applied, read the result first. Require manual inspection when state remains ambiguous to avoid duplicate spending or losing a good roll.
