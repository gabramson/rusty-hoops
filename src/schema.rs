use std::collections::HashSet;

use crate::sqlite::{Connection, Error};

pub const SCHEMA_SQL: &str = include_str!("../sql/schema.sql");

const REQUIRED_TABLES: &[&str] = &[
    "teams",
    "games",
    "players",
    "selections",
    "winners",
    "simulation_meta",
    "simulation_output",
    "look_ahead_output",
];

const REQUIRED_VIEWS: &[&str] = &[
    "eliminated",
    "current_points",
    "points_summary",
    "sorted_selections",
    "recent_winners",
];

pub fn apply_schema(conn: &Connection) -> Result<(), Error> {
    conn.exec_batch(SCHEMA_SQL)
}

pub fn validate_database(conn: &Connection) -> Result<(), Error> {
    let tables: HashSet<String> = conn
        .query_map(
            "SELECT name FROM sqlite_master WHERE type = 'table'",
            &[],
            |r| Ok(r.get_string(0)),
        )?
        .into_iter()
        .collect();

    for req in REQUIRED_TABLES {
        if !tables.contains(*req) {
            return Err(Error::new(format!("Missing required table: {req}")));
        }
    }

    let views: HashSet<String> = conn
        .query_map(
            "SELECT name FROM sqlite_master WHERE type = 'view'",
            &[],
            |r| Ok(r.get_string(0)),
        )?
        .into_iter()
        .collect();

    for req in REQUIRED_VIEWS {
        if !views.contains(*req) {
            return Err(Error::new(format!("Missing required view: {req}")));
        }
    }

    let team_count = conn
        .query_one("SELECT COUNT(*) FROM teams", &[], |r| Ok(r.get_i64(0)))?
        .unwrap_or(0);
    if team_count != 64 {
        return Err(Error::new(format!(
            "Expected 64 teams in 'teams' table, found {team_count}"
        )));
    }

    let game_count = conn
        .query_one("SELECT COUNT(*) FROM games", &[], |r| Ok(r.get_i64(0)))?
        .unwrap_or(0);
    if game_count != 63 {
        return Err(Error::new(format!(
            "Expected 63 games in 'games' table, found {game_count}"
        )));
    }

    let bad_sel_refs = conn
        .query_one(
            "SELECT COUNT(*) FROM selections s
             LEFT JOIN players p ON p.player_id = s.player_id
             LEFT JOIN games g ON g.game_id = s.game_id
             LEFT JOIN teams t ON t.team_id = s.team_id
             WHERE p.player_id IS NULL OR g.game_id IS NULL OR t.team_id IS NULL",
            &[],
            |r| Ok(r.get_i64(0)),
        )?
        .unwrap_or(0);
    if bad_sel_refs > 0 {
        return Err(Error::new(format!(
            "Found {bad_sel_refs} selection rows referencing unknown player, game, or team"
        )));
    }

    let bad_winner_refs = conn
        .query_one(
            "SELECT COUNT(*) FROM winners w
             LEFT JOIN games g ON g.game_id = w.game_id
             LEFT JOIN teams wt ON wt.team_id = w.team_id
             LEFT JOIN teams lt ON lt.team_id = w.loser_team_id
             WHERE g.game_id IS NULL OR wt.team_id IS NULL OR lt.team_id IS NULL",
            &[],
            |r| Ok(r.get_i64(0)),
        )?
        .unwrap_or(0);
    if bad_winner_refs > 0 {
        return Err(Error::new(format!(
            "Found {bad_winner_refs} winner rows referencing unknown game or team"
        )));
    }

    let bad_sim_refs = conn
        .query_one(
            "SELECT COUNT(*) FROM simulation_output so
             LEFT JOIN players p ON p.player_id = so.player_id
             WHERE p.player_id IS NULL",
            &[],
            |r| Ok(r.get_i64(0)),
        )?
        .unwrap_or(0);
    if bad_sim_refs > 0 {
        return Err(Error::new(format!(
            "Found {bad_sim_refs} simulation_output rows referencing unknown player_id"
        )));
    }

    let bad_la_refs = conn
        .query_one(
            "SELECT COUNT(*) FROM look_ahead_output la
             LEFT JOIN players p ON p.player_id = la.player_id
             LEFT JOIN games g ON g.game_id = la.game_id
             LEFT JOIN teams t ON t.team_id = la.team_id
             WHERE p.player_id IS NULL OR g.game_id IS NULL OR t.team_id IS NULL",
            &[],
            |r| Ok(r.get_i64(0)),
        )?
        .unwrap_or(0);
    if bad_la_refs > 0 {
        return Err(Error::new(format!(
            "Found {bad_la_refs} look_ahead_output rows referencing unknown player, game, or team"
        )));
    }

    let incomplete_players = conn.query_map(
        "SELECT p.name, COUNT(s.game_id) AS cnt
         FROM players p
         LEFT JOIN selections s ON s.player_id = p.player_id
         GROUP BY p.player_id
         HAVING cnt != 63",
        &[],
        |r| Ok((r.get_string(0), r.get_i64(1))),
    )?;
    if let Some((name, cnt)) = incomplete_players.first() {
        return Err(Error::new(format!(
            "Player '{name}' has {cnt} selections (expected 63)"
        )));
    }

    let slugs = conn.query_map("SELECT slug FROM players", &[], |r| Ok(r.get_string(0)))?;
    for slug in slugs {
        validate_slug(&slug)?;
    }

    Ok(())
}

pub fn validate_slug(slug: &str) -> Result<(), Error> {
    if slug.is_empty()
        || slug == "."
        || slug == ".."
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(Error::new(format!(
            "Invalid player slug '{slug}': must contain only ASCII letters, digits, '-' or '_'"
        )));
    }
    Ok(())
}
