# rusty-hoops Specification

This specification defines **rusty-hoops**, a Rust static report generator that reads tournament bracket pool data from a SQLite database and emits static HTML and CSS reports for participants.

These reports provide participants with game-by-game pick tracking, competitive standings, and pre-computed probabilistic outcomes as the 64-team single-elimination tournament progresses.

---

## 1. Architecture & Scope

### 1.1 Runtime Model

* **Generator:** A Rust CLI binary reads a SQLite database and writes deterministic static HTML/CSS files to an output directory. No server-side runtime (e.g., PHP) or web framework is required to serve the generated reports.
* **Links & Assets:** All links between pages and stylesheets use relative paths so the output directory works from any static file server or local filesystem.
* **Database:** SQLite with a documented schema and a realistic mid-tournament mock dataset (covering completed, eliminated, and pending picks across all rounds).

### 1.2 CLI Interface (Proposed)

```text
rusty-hoops --db <path/to/pool.db> --out <path/to/output_dir>
```

Optional helper for development/testing:

```text
rusty-hoops --db <path/to/pool.db> --init-mock
```

### 1.3 Generated Output Layout

```text
<out>/
├── index.html                   # Current Standings (entry page)
├── scoresheet.html              # Live Score Sheet
├── simulations.html             # Simulation Results
├── look_ahead/
│   └── <player_slug>.html       # Per-player rooting interest matrix
├── styles.css                   # Shared desktop/base styles
└── mobile.css                   # Narrow-viewport responsive styles (used by Standings and shared nav)
```

* Every page includes a simple shared navigation bar linking to **Standings** (`index.html`), **Score Sheet** (`scoresheet.html`), and **Simulations** (`simulations.html`), plus a metadata line showing tournament progress (e.g., games completed out of 63) and generation timestamp or snapshot label.
* `player_slug` is a URL-safe, unique identifier derived from the player's ID or slugified display name (e.g., `alice-smith` or `<id>-<slug>` to avoid collisions).

### 1.4 Out of Scope (v1)

* **Monte Carlo simulation engine** (legacy `make_sims.php` equivalent): v1 consumes pre-seeded `simulation_output` and `look_ahead_output` tables in SQLite.
* **Web server, authentication, or admin UI** for submitting picks or entering game results.
* **First Four / play-in games**: the bracket contains exactly 64 teams and 63 games.

---

## 2. Scoring & Bracket Structure

The tournament consists of 64 teams across 4 regions (16 teams per region, seeded 1–16) playing 63 single-elimination games across 6 rounds:

| Round # | Round Name | Games | Points / Correct Pick | Max Round Points |
| --- | --- | --- | --- | --- |
| 1 | Round of 64 | 32 | 1 | 32 |
| 2 | Round of 32 | 16 | 2 | 32 |
| 3 | Sweet 16 | 8 | 4 | 32 |
| 4 | Elite 8 | 4 | 6 | 24 |
| 5 | Final Four | 2 | 10 | 20 |
| 6 | Championship | 1 | 15 | 15 |
| **Total** | | **63** | | **155** |

* **Maximum possible score:** 155 points.
* **Elimination rule:** A team is eliminated once it loses any completed game. Any player pick for that team in the round it lost or any later round is considered `eliminated`.

---

## 3. SQLite Data Model

The generator expects the following base tables, pre-seeded report tables, and derived views.

### 3.1 Core Tables

| Table | Primary Key | Columns & Notes |
| --- | --- | --- |
| `teams` | `team_id` | `name` (TEXT), `short_name` (TEXT), `region` (TEXT), `seed` (INTEGER, 1–16). Exactly 64 rows (4 regions × 16 seeds). |
| `games` | `game_id` (1–63) | `round` (INTEGER, 1–6), `region` (TEXT, nullable for Final Four / Championship), `bracket_order` (INTEGER, display order within round), `points` (INTEGER, matches Section 2), `feeder_game_1` (INTEGER, nullable), `feeder_game_2` (INTEGER, nullable). |
| `players` | `player_id` | `name` (TEXT), `slug` (TEXT, unique), `display_order` (INTEGER, optional override for score sheet ordering). |
| `selections` | `(player_id, game_id)` | `team_id` (FK → `teams`). Exactly 63 picks per player. |
| `winners` | `game_id` | `team_id` (FK → `teams`), `loser_team_id` (FK → `teams`), `completed_at` (TEXT ISO-8601 timestamp or monotonic sequence integer). One row per completed game. |

### 3.2 Pre-Seeded Analytics Tables

| Table | Primary Key | Columns & Notes |
| --- | --- | --- |
| `simulation_meta` | `run_id` | `iterations` (INTEGER), `as_of_game_id` (INTEGER, nullable), `generated_at` (TEXT). Single active/latest row displayed as report context. |
| `simulation_output` | `player_id` | `pct_1st_outright` (REAL, 0–100), `pct_tie_1st_or_better` (REAL, 0–100), `pct_2nd_or_better` (REAL, 0–100), `pct_tie_2nd_or_better` (REAL, 0–100), `pct_3rd_or_better` (REAL, 0–100), `pct_tie_3rd_or_better` (REAL, 0–100). Values store percentages (or 0–1 probabilities converted consistently; spec assumes 0–100 percentage values formatted as `XX.XXX%`). |
| `look_ahead_output` | `(player_id, game_id, team_id)` | `win_delta_pct_1st` (REAL, change in 1st-place probability if `team_id` wins `game_id`), `pct_1st_if_win` (REAL), `pct_top3_if_win` (REAL), `impact_rank` (INTEGER, optional). Covers remaining unplayed games/teams relevant to rooting interest. |

### 3.3 Derived Views (or Equivalent SQL Queries)

These preserve the semantics of the original specification's views and helper classes (`GameWinners`, `Eliminated`) directly in SQLite/Rust:

* `eliminated`: Distinct `team_id` (plus `eliminated_round` and `eliminated_game_id`) derived from `winners.loser_team_id` joined with `games.round`.
* `current_points`: Per `player_id`, `SUM(games.points)` for completed games where `selections.team_id = winners.team_id`. Defaults to `0` if a player has no correct picks yet.
* `points_summary`: Per `player_id`, exposes:
  * `current_points` (INTEGER)
  * `potential_points` (INTEGER): `SUM(games.points)` for unplayed games where `selections.team_id` is **not** in `eliminated`
  * `max_points` (INTEGER): `current_points + potential_points`
  * `best_finish` (INTEGER, nullable or precomputed): best mathematical rank the player can still achieve (see note in Section 5)
* `sorted_selections`: Player metadata and display order joined with `current_points` for the Live Score Sheet.
* `recent_winners`: Most recently completed games from `winners` ordered by `completed_at DESC`, joined with `games` and `teams` (winner and loser).

---

## 4. Report 1: Live Score Sheet (`scoresheet.html`)

**Purpose:** Provides a granular, game-by-game visualization of all player selections and their current status (correct, eliminated, or pending).

### 4.1 Data Sources

* `sorted_selections` (player metadata and display order)
* `selections` (63 picks per player)
* `winners` (official completed game results)
* `eliminated` (teams that have lost and are out of contention)
* `current_points` (aggregate score per player)
* `teams` and `games` (reference sidebars and column headers)

### 4.2 Key Features

* **Grid Visualization:**
  * Dense HTML table where rows are players and columns represent the 63 tournament games ordered by `round ASC, bracket_order ASC`.
  * Two-tier column header: top tier groups games by round name (with `colspan` matching 32, 16, 8, 4, 2, 1); bottom tier identifies the game (e.g., region/game number or points value).
  * Fixed/sticky leading columns for player name (linked to their `look_ahead/<player_slug>.html` page if present) and `current_points`.
  * Horizontal scrolling container for narrow screens so the 63-column table remains usable without breaking page layout.
* **Cell Content:** Displays the picked team's `short_name` (with optional full name and seed in a `title` tooltip).
* **Status Indicators (CSS classes):**
  * `winner`: Applied when the player's pick matches the official winner for that game.
  * `eliminated`: Applied when the picked team has lost prior to or during that game's round (i.e., `eliminated_round <= game.round`).
  * `pending`: Applied when the game is not yet completed and the picked team is still alive.
* **Hover Highlight:** Hovering over any player row highlights the entire row in gold (using high enough specificity so the gold highlight remains legible across status cells).
* **Winner Row:** A footer row labeled **Winner** at the bottom of the table displays the official winning team for each completed game and leaves unplayed games blank/pending.
* **Reference Sidebars (two-column reference section):**
  * **Left — Teams Block:** Lists all 64 teams grouped in 4 columns by region, displaying seed and team name, ordered by increasing seed (1–16). Each team is rendered using either a `team-live` or `team-eliminated` shade based on current elimination status.
  * **Right — Scoring Block:** Displays the points-per-round scoring table with **no borders** and **left-justified** fields:

    | Round | Points |
    | --- | --- |
    | Round of 64 | 1 |
    | Round of 32 | 2 |
    | Sweet 16 | 4 |
    | Elite 8 | 6 |
    | Final Four | 10 |
    | Championship | 15 |

---

## 5. Report 2: Current Standings (`index.html`)

**Purpose:** Displays the pool leaderboard, ranking players by current success and theoretical remaining potential.

### 5.1 Data Sources

* `points_summary` (`current_points`, `potential_points`, `max_points`, `best_finish`)
* `recent_winners` (latest completed games)

### 5.2 Key Features

* **Sorting Logic:**
  1. `current_points` descending
  2. `potential_points` descending (tiebreaker)
  3. `best_finish` ascending (if available)
  4. `player.name` ascending (deterministic final tiebreaker)
* **Columns:** Rank, Player Name (linked to `look_ahead/<player_slug>.html` when available), Current Points, Potential Points, Max Score (`Current + Potential`), and Best Finish.
* **Rank Ties:** Standard competition ranking (`1, 1, 3`) based on equal `(current_points, potential_points)` or equal `current_points` — displayed clearly (e.g., `1`, `T-1`, or numeric rank).
* **Competitive Context (`best_finish`):** Shows the best rank each player can still mathematically achieve. Because exact optimal-bracket `best_finish` across coupled games is non-trivial, `best_finish` is supplied directly by `points_summary` (precomputed/stored in mock data or approximated conservatively in SQL as `1 + COUNT(other players with current_points > player.max_points)` if not precomputed).
* **Recent Winners Panel:** Displays the most recent completed games (e.g., last 8–10) showing round name, winning team, defeated team, and completion timestamp/order.
* **Mobile-Friendly Layout:** Links `mobile.css` alongside `styles.css` to provide a responsive, narrow-width layout suitable for quick checks on phones.

---

## 6. Report 3: Simulation Results (`simulations.html`)

**Purpose:** Provides a forward-looking, probabilistic analysis of tournament outcomes based on pre-calculated Monte Carlo simulations of the remaining bracket.

### 6.1 Data Sources

* `simulation_output` (pre-calculated probabilities per player)
* `simulation_meta` (iteration count and snapshot timestamp)
* `players` (names and slugs for links)

### 6.2 Key Features

* **Probabilistic Columns:** All 6 columns formatted as percentages to **3 decimal places** (e.g., `12.345%`):
  1. **1st** — First Place (Outright)
  2. **Tie 1st+** — Tie 1st Place or better
  3. **2nd+** — Second Place or better
  4. **Tie 2nd+** — Tie 2nd Place or better
  5. **3rd+** — Third Place or better
  6. **Tie 3rd+** — Tie 3rd Place or better
* **Default Sort Order:** `pct_1st_outright` DESC, then `pct_tie_1st_or_better` DESC, then `pct_2nd_or_better` DESC, then `player.name` ASC.
* **Metadata Header:** Displays the number of simulated iterations (e.g., "Based on 10,000 simulations") and snapshot time / games completed.
* **Navigation to Deep-Dive:** Each player's name is hyperlinked to `look_ahead/<player_slug>.html`.

### 6.3 Sub-Report: Player Look Ahead (`look_ahead/<player_slug>.html`)

**Purpose:** Provides a personalized "rooting interest" matrix showing which remaining team outcomes would most benefit a specific player's final rank.

* **Data Sources:** `look_ahead_output`, `players`, `games`, `teams`, `simulation_output` (for baseline summary).
* **Key Features:**
  * Summary header showing the player's current baseline rank, points, max score, and simulation probabilities, with links back to `simulations.html` and `index.html`.
  * **Rooting Interest Matrix:** Table of upcoming games / candidate team wins ordered by highest positive swing (`win_delta_pct_1st DESC`), displaying:
    * Round and game identifier
    * Team (with seed and region)
    * Conditional 1st-place probability if that team wins (`XX.XXX%`)
    * Change vs. baseline (`+X.XXX%` / `-X.XXX%`)
    * Conditional Top-3 probability (`XX.XXX%`)
  * Positive swings and negative swings are visually distinguished (e.g., green/positive vs. red/negative classes).
  * If a player has no remaining `look_ahead_output` rows (e.g., tournament finished or mathematically eliminated), display a clear empty-state message.

---

## 7. Edge Cases & Invariants

* **Pre-tournament (0 winners):** All picks are `pending`, `current_points = 0`, `potential_points = 155`, `recent_winners` shows a "No games completed yet" message, and the Teams block shows all 64 teams as Live.
* **Tournament complete (63 winners):** `potential_points = 0`, `max_points = current_points`, no `pending` cells remain, and `look_ahead` pages gracefully display a "Tournament complete" notice.
* **Ties:** Sorting is always strictly deterministic via `player.name ASC` as final tiebreaker.
* **HTML Escaping:** All player names, team names, and database strings must be properly HTML-escaped before rendering.
* **Determinism:** Running the generator twice against the same SQLite database (excluding optional generation timestamp or passing a fixed timestamp) produces byte-identical output files.
* **Data Validation:** The generator should fail with a clear error message if required tables are missing, a player has invalid/missing game references, or a `simulation_output` / `look_ahead_output` references an unknown `player_id`.

---

## 8. Acceptance Criteria

1. Running the generator against the mock SQLite database succeeds and creates `index.html`, `scoresheet.html`, `simulations.html`, `look_ahead/<player_slug>.html`, `styles.css`, and `mobile.css`.
2. **Live Score Sheet** renders all 63 game columns grouped under the 6 standard round headers, highlights hovered rows in gold, marks `winner`/`eliminated`/`pending` cells accurately, includes the bottom **Winner** row, displays the 4-region Teams block on the left (sorted by seed with live/eliminated shading), and displays the borderless, left-justified Scoring block on the right.
3. **Current Standings** sorts players correctly, shows `Max = Current + Potential`, displays `Best Finish` and recent winners, and renders cleanly at narrow mobile widths via `mobile.css`.
4. **Simulation Results** displays all 6 probability columns formatted to 3 decimal places as percentages (e.g., `12.345%`) and links every player name to a valid `look_ahead/<player_slug>.html` page.
5. All relative links and CSS references resolve cleanly with no broken links.
6. The mock database exercises a realistic mid-tournament snapshot (e.g., through Round of 32 or Sweet 16) with multiple players, upsets, eliminated picks, ties, and realistic pre-seeded simulation/look-ahead numbers.

---

## 9. Legacy Notes

This specification evolves the original `rusty-hoops` concept into a static Rust + SQLite generator:

* Legacy PHP endpoints (`simulations.php`, `look_ahead.php`) map to static HTML files (`simulations.html`, `look_ahead/<player_slug>.html`).
* Legacy helper classes (`GameWinners`, `Eliminated`) map to SQLite views and/or Rust query logic.
* The legacy simulation runner (`make_sims.php`) is deferred; v1 uses pre-seeded `simulation_output` and `look_ahead_output` tables.
