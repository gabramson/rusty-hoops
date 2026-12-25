PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS teams (
    team_id    INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    short_name TEXT NOT NULL,
    region     TEXT NOT NULL,
    seed       INTEGER NOT NULL CHECK (seed BETWEEN 1 AND 16),
    UNIQUE (region, seed)
);

CREATE TABLE IF NOT EXISTS games (
    game_id       INTEGER PRIMARY KEY CHECK (game_id BETWEEN 1 AND 63),
    round         INTEGER NOT NULL CHECK (round BETWEEN 1 AND 6),
    region        TEXT,
    bracket_order INTEGER NOT NULL,
    points        INTEGER NOT NULL CHECK (points > 0),
    feeder_game_1 INTEGER REFERENCES games(game_id),
    feeder_game_2 INTEGER REFERENCES games(game_id)
);

CREATE TABLE IF NOT EXISTS players (
    player_id     INTEGER PRIMARY KEY,
    name          TEXT NOT NULL,
    slug          TEXT NOT NULL UNIQUE,
    display_order INTEGER
);

CREATE TABLE IF NOT EXISTS selections (
    player_id INTEGER NOT NULL REFERENCES players(player_id),
    game_id   INTEGER NOT NULL REFERENCES games(game_id),
    team_id   INTEGER NOT NULL REFERENCES teams(team_id),
    PRIMARY KEY (player_id, game_id)
);

CREATE TABLE IF NOT EXISTS winners (
    game_id       INTEGER PRIMARY KEY REFERENCES games(game_id),
    team_id       INTEGER NOT NULL REFERENCES teams(team_id),
    loser_team_id INTEGER NOT NULL REFERENCES teams(team_id),
    completed_at  TEXT NOT NULL,
    CHECK (team_id != loser_team_id)
);

CREATE TABLE IF NOT EXISTS simulation_meta (
    run_id        INTEGER PRIMARY KEY,
    iterations    INTEGER NOT NULL CHECK (iterations > 0),
    as_of_game_id INTEGER REFERENCES games(game_id),
    generated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS simulation_output (
    player_id              INTEGER PRIMARY KEY REFERENCES players(player_id),
    pct_1st_outright       REAL NOT NULL,
    pct_tie_1st_or_better  REAL NOT NULL,
    pct_2nd_or_better      REAL NOT NULL,
    pct_tie_2nd_or_better  REAL NOT NULL,
    pct_3rd_or_better      REAL NOT NULL,
    pct_tie_3rd_or_better  REAL NOT NULL
);

CREATE TABLE IF NOT EXISTS look_ahead_output (
    player_id         INTEGER NOT NULL REFERENCES players(player_id),
    game_id           INTEGER NOT NULL REFERENCES games(game_id),
    team_id           INTEGER NOT NULL REFERENCES teams(team_id),
    win_delta_pct_1st REAL NOT NULL,
    pct_1st_if_win    REAL NOT NULL,
    pct_top3_if_win   REAL NOT NULL,
    impact_rank       INTEGER,
    PRIMARY KEY (player_id, game_id, team_id)
);

CREATE VIEW IF NOT EXISTS eliminated AS
SELECT
    w.loser_team_id AS team_id,
    MIN(g.round)    AS eliminated_round,
    w.game_id       AS eliminated_game_id
FROM winners w
JOIN games g ON g.game_id = w.game_id
GROUP BY w.loser_team_id;

CREATE VIEW IF NOT EXISTS current_points AS
SELECT
    p.player_id,
    COALESCE(SUM(CASE WHEN s.team_id = w.team_id THEN g.points ELSE 0 END), 0) AS current_points
FROM players p
LEFT JOIN selections s ON s.player_id = p.player_id
LEFT JOIN winners w ON w.game_id = s.game_id
LEFT JOIN games g ON g.game_id = s.game_id
GROUP BY p.player_id;

CREATE VIEW IF NOT EXISTS points_summary AS
WITH base AS (
    SELECT
        p.player_id,
        COALESCE(SUM(CASE WHEN w.game_id IS NOT NULL AND s.team_id = w.team_id THEN g.points ELSE 0 END), 0) AS current_points,
        COALESCE(SUM(CASE WHEN w.game_id IS NULL AND e.team_id IS NULL THEN g.points ELSE 0 END), 0) AS potential_points
    FROM players p
    LEFT JOIN selections s ON s.player_id = p.player_id
    LEFT JOIN games g ON g.game_id = s.game_id
    LEFT JOIN winners w ON w.game_id = s.game_id
    LEFT JOIN eliminated e ON e.team_id = s.team_id
    GROUP BY p.player_id
)
SELECT
    b.player_id,
    b.current_points,
    b.potential_points,
    (b.current_points + b.potential_points) AS max_points,
    (
        1 + (
            SELECT COUNT(*)
            FROM base other
            WHERE other.player_id != b.player_id
              AND other.current_points > (b.current_points + b.potential_points)
        )
    ) AS best_finish
FROM base b;

CREATE VIEW IF NOT EXISTS sorted_selections AS
SELECT
    p.player_id,
    p.name,
    p.slug,
    p.display_order,
    cp.current_points
FROM players p
JOIN current_points cp ON cp.player_id = p.player_id
ORDER BY
    CASE WHEN p.display_order IS NULL THEN 1 ELSE 0 END ASC,
    p.display_order ASC,
    cp.current_points DESC,
    p.name ASC;

CREATE VIEW IF NOT EXISTS recent_winners AS
SELECT
    w.game_id,
    g.round,
    g.region,
    g.points,
    w.team_id       AS winner_team_id,
    wt.name         AS winner_name,
    wt.short_name   AS winner_short_name,
    wt.seed         AS winner_seed,
    w.loser_team_id AS loser_team_id,
    lt.name         AS loser_name,
    lt.short_name   AS loser_short_name,
    lt.seed         AS loser_seed,
    w.completed_at
FROM winners w
JOIN games g ON g.game_id = w.game_id
JOIN teams wt ON wt.team_id = w.team_id
JOIN teams lt ON lt.team_id = w.loser_team_id
ORDER BY w.completed_at DESC, w.game_id DESC;
