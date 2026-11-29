# Commander Deck Builder

A Rust tool that builds the strongest possible **Magic: The Gathering Commander (EDH)** deck for a chosen commander and power bracket, designed for **4-player pods**.

## Inputs

| Bracket | Commander(s) | Theme | Win condition |
|---|---|---|---|
| 1 Exhibition | Required | Optional | Optional |
| 2 Core | Required | Optional | Optional |
| 3 Upgraded | Required | Optional | Optional |
| 4 Optimized | Required | Optional | Optional |
| 5 cEDH | Required | Optional | Not asked (just build the best deck) |

- Supports a single commander or a legal pair (Partner, Background, Friends Forever, etc.).
- If theme or win condition is blank, the builder derives them from the commander's text and says what it chose.
- Optional: budget, forced includes/excludes.

## Example

Commander: Jon Irenicus, Shattered One (Dimir) · Bracket 4 · Theme: give opponents the worst cards possible.

## How it works

1. **Card data:** Scryfall bulk data (cached locally); EDHREC and Commander Spellbook for popularity, synergy and combos.
2. **Legality filter:** Commander-legal cards within the commander's color identity.
3. **Bracket rules:** Game Changer limits, mass land destruction, extra turns, early two-card combos and tutors enforced per the official Commander Brackets (verify exact limits against the current guide).
4. **Strategy profile:** commander text + theme + win condition produce a plan with its own role quotas (ramp, draw, removal, wipes, protection) and a land count tuned to curve, ramp and colors.
5. **Context-aware scoring:** cards are scored by what they do *in this deck*, not general power. A good card that does nothing for the plan is cut; cards that conflict with the plan are penalized. Every card must have a stated role.
6. **4-player adjustments:** favor wipes, repeatable and "each opponent" effects, politics and multi-opponent win conditions over single-target answers.
7. **Gap check:** verify the deck has a way to win, protection and a good curve; replacements must fill a gap.
8. **cEDH (bracket 5):** prioritize fast mana, free interaction, tutors and proven combos; lean 28-32 lands.

## Output

A legal 100-card list with a short reason per card, exportable to Moxfield / Archidekt.

## Status

Rust rough-draft prototype. It may use estimated demo cards when no Scryfall cache is present.

## Launch the browser app

Download a release and open `index.html`, or double-click `launch.command` on macOS. The launcher starts the local Rust server and opens `http://127.0.0.1:3000/` in the browser.

From source:

```sh
cargo run --release
```

Then open `http://127.0.0.1:3000/`.

## CLI usage

Build with arguments:

```sh
cargo run -- build --commander "Krenko, Mob Boss" --bracket 3 --theme goblins --win-condition "go wide" --budget 150 --include "Goblin Warchief,Etali" --exclude "Black Lotus" --format moxfield
```

Formats are `text` (default), `moxfield`, or `archidekt`. Bracket 1-4 use a conservative denylist; bracket 5 permits stronger choices.

Refresh Scryfall's default-card bulk data:

```sh
cargo run -- data refresh
```

The cache is stored at `data/scryfall-default-cards.json`. Without a cache or a usable bulk-data file, the builder generates a deterministic estimated/demo list and labels the output clearly.
