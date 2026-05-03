# Aquaria — Aquarium Nitrogen-Cycle Reports as a Rust GitHub Action

Aquaria turns simple home fish-tank logs into an educational nitrogen-cycle stability report. It models a tank as a small nitrogen-processing ecosystem: waste enters as ammonia, nitrifying bacteria convert it through nitrite toward nitrate, plants and water changes export some load, and filter or stocking shocks can temporarily overwhelm the biofilter.

This repository is the tournament build for the **Rust + GitHub Action** slot. The original consumer app concept is adapted into a repo-based analyzer: keep tank files in a repository directory, run the action on push or manually, and receive a Markdown or JSON report artifact.

> Aquaria is educational planning software, not veterinary advice, medication guidance, a species-care encyclopedia, or a replacement for experienced aquarium help. Seek professional help for animal distress, repeated dangerous readings, deaths, or uncertainty.

## Inputs

Use either a single JSON `TankLog` file or a directory containing:

- `profile.json` — tank volume, age, filter, plant level, stocking notes, feeding routine
- `tests.csv` or `tests.json` — date, ammonia, nitrite, nitrate, optional pH/temp/method
- `events.csv` or `events.json` — water changes, filter cleaning/replacement, new fish, overfeeding, medication, power outage, deep clean, notes

Example `tests.csv`:

```csv
date,ammonia,nitrite,nitrate,ph,temperature_f,method
2026-04-28,0.25,0,0,7.0,78,strip
2026-05-01,0.75,0.10,0,7.0,78,liquid
```

Example `events.csv`:

```csv
date,kind,amount,note
2026-04-26,new_fish,1,betta came home
2026-04-30,overfeeding,,child gave extra food
```

Supported event kinds include `water_change`, `filter_rinse`, `filter_replace`, `new_fish`, `fish_death`, `medication`, `power_outage`, `deep_clean`, `overfeeding`, `feeding_change`, `cloudy_water`, and `note`.

## Local CLI usage

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo run -- --input fixtures/cycling-tank --output /tmp/AQUARIA-REPORT.md
cargo run -- --input fixtures/filter-crash --output /tmp/aquaria.json --format json
cargo run -- --input fixtures/filter-crash --output /tmp/report.md --fail-on critical
```

The report includes:

- Nitrogen-cycle state card: uncycled, ammonia-load pressure, nitrite bottleneck, nitrate export mismatch, possible biofilter disruption, or stable maintenance
- 25% water-change dilution math for the latest reading
- Biofilter protection warnings
- Load-step and disruption explanations
- Aquarium-store / vet conversation packet

## GitHub Action usage

```yaml
name: Aquarium report
on: [push, workflow_dispatch]
jobs:
  aquaria:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: mojomast/aquariaussy@main
        with:
          input: .aquaria
          output: AQUARIA-REPORT.md
          format: markdown
      - uses: actions/upload-artifact@v4
        with:
          name: aquaria-report
          path: AQUARIA-REPORT.md
```

`fail-on` can be set to `watch`, `warning`, or `critical` if you want the workflow to fail when the report contains at least that severity.

## Build and test

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo test
cargo build --release
cargo run -- --input fixtures/stable-planted --output /tmp/AQUARIA-REPORT.md
```

## Architecture

- `src/lib.rs` contains the data model, CSV/JSON loading, nitrogen-cycle classifier, dilution estimator, warning generator, and Markdown/JSON renderers.
- `src/main.rs` is a thin CLI wrapper suited to composite GitHub Actions.
- `action.yml` installs Rust, builds the binary from `$GITHUB_ACTION_PATH`, and runs it against the consuming repository's input directory.
- `fixtures/` contains realistic demo tanks used for tests and smoke runs.

## Safety boundaries

Aquaria deliberately avoids species-specific veterinary treatment, medication dosing, product recommendations, sensor integrations, and chemical instructions. It explains nitrogen-flow patterns and escalates uncertainty or repeated dangerous readings to experienced aquarium professionals or veterinary resources.
