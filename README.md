# rusty-hoops

Static HTML/CSS tournament bracket pool report generator written in Rust and backed by SQLite (zero external crate dependencies; dynamically loads system `libsqlite3`).

See [rusty-hoops.md](rusty-hoops.md) for the full specification.

## Usage

Initialize a realistic mid-tournament mock SQLite database and generate reports:

```bash
cargo run -- --db data/pool.db --init-mock --out dist
```

Or run steps separately:

```bash
cargo run -- --db data/pool.db --init-mock
cargo run -- --db data/pool.db --out dist
```

## Generated Files

```text
dist/
├── index.html                   # Current Standings (entry page)
├── scoresheet.html              # Live Score Sheet (63-game matrix + Teams & Scoring sidebars)
├── simulations.html             # Simulation Results (6 probability columns, 3 decimal places)
├── look_ahead/
│   └── <player_slug>.html       # Per-player rooting interest matrix
├── styles.css
└── mobile.css
```

## Tests

```bash
cargo test
```
