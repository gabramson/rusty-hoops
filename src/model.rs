use std::collections::HashMap;

use crate::sqlite::{Connection, Error};

pub const REGIONS: &[&str] = &["East", "Midwest", "South", "West"];

#[derive(Debug, Clone, Copy)]
pub struct RoundInfo {
    pub round: i64,
    pub name: &'static str,
    pub points: i64,
}

pub const ROUNDS: &[RoundInfo] = &[
    RoundInfo {
        round: 1,
        name: "Round of 64",
        points: 1,
    },
    RoundInfo {
        round: 2,
        name: "Round of 32",
        points: 2,
    },
    RoundInfo {
        round: 3,
        name: "Sweet 16",
        points: 4,
    },
    RoundInfo {
        round: 4,
        name: "Elite 8",
        points: 6,
    },
    RoundInfo {
        round: 5,
        name: "Final Four",
        points: 10,
    },
    RoundInfo {
        round: 6,
        name: "Championship",
        points: 15,
    },
];

pub fn round_name(round: i64) -> &'static str {
    ROUNDS
        .iter()
        .find(|r| r.round == round)
        .map(|r| r.name)
        .unwrap_or("Unknown Round")
}

#[derive(Debug, Clone)]
pub struct Team {
    pub team_id: i64,
    pub name: String,
    pub short_name: String,
    pub region: String,
    pub seed: i64,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub game_id: i64,
    pub round: i64,
    pub region: Option<String>,
    pub points: i64,
}

#[derive(Debug, Clone)]
pub struct Winner {
    pub game_id: i64,
    pub team_id: i64,
    pub completed_at: String,
}

#[derive(Debug, Clone)]
pub struct EliminatedInfo {
    pub eliminated_round: i64,
}

#[derive(Debug, Clone)]
pub struct PlayerScoreRow {
    pub player_id: i64,
    pub name: String,
    pub slug: String,
    pub current_points: i64,
}

#[derive(Debug, Clone)]
pub struct StandingsRow {
    pub rank: i64,
    pub is_tied: bool,
    pub player_id: i64,
    pub name: String,
    pub slug: String,
    pub current_points: i64,
    pub potential_points: i64,
    pub max_points: i64,
    pub best_finish: i64,
}

#[derive(Debug, Clone)]
pub struct RecentWinner {
    pub round: i64,
    pub region: Option<String>,
    pub points: i64,
    pub winner_name: String,
    pub winner_seed: i64,
    pub loser_name: String,
    pub loser_seed: i64,
    pub completed_at: String,
}

#[derive(Debug, Clone)]
pub struct SimulationMeta {
    pub iterations: i64,
    pub as_of_game_id: Option<i64>,
    pub generated_at: String,
}

#[derive(Debug, Clone)]
pub struct SimulationRow {
    pub player_id: i64,
    pub name: String,
    pub slug: String,
    pub pct_1st_outright: f64,
    pub pct_tie_1st_or_better: f64,
    pub pct_2nd_or_better: f64,
    pub pct_tie_2nd_or_better: f64,
    pub pct_3rd_or_better: f64,
    pub pct_tie_3rd_or_better: f64,
}

#[derive(Debug, Clone)]
pub struct LookAheadRow {
    pub player_id: i64,
    pub game_id: i64,
    pub round: i64,
    pub region: Option<String>,
    pub team_id: i64,
    pub win_delta_pct_1st: f64,
    pub pct_1st_if_win: f64,
    pub pct_top3_if_win: f64,
}

#[derive(Debug, Clone)]
pub struct TournamentData {
    pub teams: Vec<Team>,
    pub teams_by_id: HashMap<i64, Team>,
    pub games: Vec<Game>,
    pub winners_by_game: HashMap<i64, Winner>,
    pub eliminated_by_team: HashMap<i64, EliminatedInfo>,
    pub selections: HashMap<(i64, i64), i64>,
    pub score_sheet_players: Vec<PlayerScoreRow>,
    pub standings: Vec<StandingsRow>,
    pub recent_winners: Vec<RecentWinner>,
    pub simulation_meta: Option<SimulationMeta>,
    pub simulations: Vec<SimulationRow>,
    pub simulations_by_player: HashMap<i64, SimulationRow>,
    pub look_ahead_by_player: HashMap<i64, Vec<LookAheadRow>>,
    pub snapshot_label: String,
}

impl TournamentData {
    pub fn completed_games(&self) -> usize {
        self.winners_by_game.len()
    }

    pub fn load(conn: &Connection) -> Result<Self, Error> {
        let teams = conn.query_map(
            "SELECT team_id, name, short_name, region, seed
             FROM teams
             ORDER BY region ASC, seed ASC, team_id ASC",
            &[],
            |r| {
                Ok(Team {
                    team_id: r.get_i64(0),
                    name: r.get_string(1),
                    short_name: r.get_string(2),
                    region: r.get_string(3),
                    seed: r.get_i64(4),
                })
            },
        )?;
        let teams_by_id: HashMap<i64, Team> =
            teams.iter().map(|t| (t.team_id, t.clone())).collect();

        let games = conn.query_map(
            "SELECT game_id, round, region, points
             FROM games
             ORDER BY round ASC, bracket_order ASC, game_id ASC",
            &[],
            |r| {
                Ok(Game {
                    game_id: r.get_i64(0),
                    round: r.get_i64(1),
                    region: r.get_opt_string(2),
                    points: r.get_i64(3),
                })
            },
        )?;

        let winners_vec = conn.query_map(
            "SELECT game_id, team_id, completed_at FROM winners",
            &[],
            |r| {
                Ok(Winner {
                    game_id: r.get_i64(0),
                    team_id: r.get_i64(1),
                    completed_at: r.get_string(2),
                })
            },
        )?;
        let latest_winner_time = winners_vec
            .iter()
            .map(|w| w.completed_at.as_str())
            .max()
            .map(str::to_string);
        let winners_by_game: HashMap<i64, Winner> =
            winners_vec.into_iter().map(|w| (w.game_id, w)).collect();

        let eliminated_by_team: HashMap<i64, EliminatedInfo> = conn
            .query_map(
                "SELECT team_id, eliminated_round FROM eliminated",
                &[],
                |r| Ok((r.get_i64(0), EliminatedInfo { eliminated_round: r.get_i64(1) })),
            )?
            .into_iter()
            .collect();

        let selections: HashMap<(i64, i64), i64> = conn
            .query_map(
                "SELECT player_id, game_id, team_id FROM selections",
                &[],
                |r| Ok(((r.get_i64(0), r.get_i64(1)), r.get_i64(2))),
            )?
            .into_iter()
            .collect();

        let score_sheet_players = conn.query_map(
            "SELECT player_id, name, slug, current_points FROM sorted_selections",
            &[],
            |r| {
                Ok(PlayerScoreRow {
                    player_id: r.get_i64(0),
                    name: r.get_string(1),
                    slug: r.get_string(2),
                    current_points: r.get_i64(3),
                })
            },
        )?;

        let mut standings = conn.query_map(
            "SELECT p.player_id, p.name, p.slug, ps.current_points, ps.potential_points, ps.max_points, ps.best_finish
             FROM points_summary ps
             JOIN players p ON p.player_id = ps.player_id
             ORDER BY ps.current_points DESC, ps.potential_points DESC, ps.best_finish ASC, p.name ASC",
            &[],
            |r| {
                Ok(StandingsRow {
                    rank: 0,
                    is_tied: false,
                    player_id: r.get_i64(0),
                    name: r.get_string(1),
                    slug: r.get_string(2),
                    current_points: r.get_i64(3),
                    potential_points: r.get_i64(4),
                    max_points: r.get_i64(5),
                    best_finish: r.get_i64(6),
                })
            },
        )?;
        assign_competition_ranks(&mut standings);

        let recent_winners = conn.query_map(
            "SELECT round, region, points, winner_name, winner_seed, loser_name, loser_seed, completed_at
             FROM recent_winners
             LIMIT 10",
            &[],
            |r| {
                Ok(RecentWinner {
                    round: r.get_i64(0),
                    region: r.get_opt_string(1),
                    points: r.get_i64(2),
                    winner_name: r.get_string(3),
                    winner_seed: r.get_i64(4),
                    loser_name: r.get_string(5),
                    loser_seed: r.get_i64(6),
                    completed_at: r.get_string(7),
                })
            },
        )?;

        let simulation_meta = conn.query_one(
            "SELECT iterations, as_of_game_id, generated_at
             FROM simulation_meta
             ORDER BY run_id DESC
             LIMIT 1",
            &[],
            |r| {
                Ok(SimulationMeta {
                    iterations: r.get_i64(0),
                    as_of_game_id: r.get_opt_i64(1),
                    generated_at: r.get_string(2),
                })
            },
        )?;

        let simulations = conn.query_map(
            "SELECT p.player_id, p.name, p.slug,
                    so.pct_1st_outright, so.pct_tie_1st_or_better,
                    so.pct_2nd_or_better, so.pct_tie_2nd_or_better,
                    so.pct_3rd_or_better, so.pct_tie_3rd_or_better
             FROM simulation_output so
             JOIN players p ON p.player_id = so.player_id
             ORDER BY so.pct_1st_outright DESC,
                      so.pct_tie_1st_or_better DESC,
                      so.pct_2nd_or_better DESC,
                      p.name ASC",
            &[],
            |r| {
                Ok(SimulationRow {
                    player_id: r.get_i64(0),
                    name: r.get_string(1),
                    slug: r.get_string(2),
                    pct_1st_outright: r.get_f64(3),
                    pct_tie_1st_or_better: r.get_f64(4),
                    pct_2nd_or_better: r.get_f64(5),
                    pct_tie_2nd_or_better: r.get_f64(6),
                    pct_3rd_or_better: r.get_f64(7),
                    pct_tie_3rd_or_better: r.get_f64(8),
                })
            },
        )?;
        let simulations_by_player: HashMap<i64, SimulationRow> = simulations
            .iter()
            .map(|s| (s.player_id, s.clone()))
            .collect();

        let look_ahead_rows = conn.query_map(
            "SELECT la.player_id, la.game_id, g.round, g.region, la.team_id,
                    la.win_delta_pct_1st, la.pct_1st_if_win, la.pct_top3_if_win
             FROM look_ahead_output la
             JOIN games g ON g.game_id = la.game_id
             JOIN teams t ON t.team_id = la.team_id
             ORDER BY la.player_id ASC,
                      la.win_delta_pct_1st DESC,
                      g.round ASC,
                      g.bracket_order ASC,
                      t.seed ASC",
            &[],
            |r| {
                Ok(LookAheadRow {
                    player_id: r.get_i64(0),
                    game_id: r.get_i64(1),
                    round: r.get_i64(2),
                    region: r.get_opt_string(3),
                    team_id: r.get_i64(4),
                    win_delta_pct_1st: r.get_f64(5),
                    pct_1st_if_win: r.get_f64(6),
                    pct_top3_if_win: r.get_f64(7),
                })
            },
        )?;
        let mut look_ahead_by_player: HashMap<i64, Vec<LookAheadRow>> = HashMap::new();
        for row in look_ahead_rows {
            look_ahead_by_player
                .entry(row.player_id)
                .or_default()
                .push(row);
        }

        let snapshot_label = if let Some(meta) = &simulation_meta {
            meta.generated_at.clone()
        } else if let Some(ts) = latest_winner_time {
            ts
        } else {
            "Pre-tournament".to_string()
        };

        Ok(Self {
            teams,
            teams_by_id,
            games,
            winners_by_game,
            eliminated_by_team,
            selections,
            score_sheet_players,
            standings,
            recent_winners,
            simulation_meta,
            simulations,
            simulations_by_player,
            look_ahead_by_player,
            snapshot_label,
        })
    }
}

fn assign_competition_ranks(rows: &mut [StandingsRow]) {
    let mut i = 0;
    while i < rows.len() {
        let mut j = i + 1;
        while j < rows.len()
            && rows[j].current_points == rows[i].current_points
            && rows[j].potential_points == rows[i].potential_points
        {
            j += 1;
        }
        let rank = (i + 1) as i64;
        let tied = j - i > 1;
        for row in &mut rows[i..j] {
            row.rank = rank;
            row.is_tied = tied;
        }
        i = j;
    }
}
