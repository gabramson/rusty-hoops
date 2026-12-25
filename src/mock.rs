use std::collections::HashMap;

use crate::model::{REGIONS, ROUNDS};
use crate::schema::apply_schema;
use crate::sqlite::{Connection, Error, Param};

const R1_PAIRINGS: [(i64, i64); 8] = [
    (1, 16),
    (8, 9),
    (5, 12),
    (4, 13),
    (6, 11),
    (3, 14),
    (7, 10),
    (2, 15),
];

struct TeamSeed {
    name: &'static str,
    short: &'static str,
}

const EAST_TEAMS: [TeamSeed; 16] = [
    TeamSeed { name: "Duke", short: "DUKE" },
    TeamSeed { name: "Alabama", short: "ALA" },
    TeamSeed { name: "Wisconsin", short: "WIS" },
    TeamSeed { name: "Arizona", short: "ARIZ" },
    TeamSeed { name: "Oregon", short: "ORE" },
    TeamSeed { name: "BYU", short: "BYU" },
    TeamSeed { name: "Saint Mary's", short: "SMC" },
    TeamSeed { name: "Mississippi St", short: "MSST" },
    TeamSeed { name: "Baylor", short: "BAY" },
    TeamSeed { name: "Vanderbilt", short: "VAN" },
    TeamSeed { name: "VCU", short: "VCU" },
    TeamSeed { name: "Liberty", short: "LIB" },
    TeamSeed { name: "Akron", short: "AKR" },
    TeamSeed { name: "Montana", short: "MONT" },
    TeamSeed { name: "Robert Morris", short: "RMU" },
    TeamSeed { name: "Mount St Mary's", short: "MSM" },
];

const MIDWEST_TEAMS: [TeamSeed; 16] = [
    TeamSeed { name: "Houston", short: "HOU" },
    TeamSeed { name: "Tennessee", short: "TENN" },
    TeamSeed { name: "Kentucky", short: "UK" },
    TeamSeed { name: "Purdue", short: "PUR" },
    TeamSeed { name: "Clemson", short: "CLEM" },
    TeamSeed { name: "Illinois", short: "ILL" },
    TeamSeed { name: "UCLA", short: "UCLA" },
    TeamSeed { name: "Gonzaga", short: "GONZ" },
    TeamSeed { name: "Georgia", short: "UGA" },
    TeamSeed { name: "Utah State", short: "USU" },
    TeamSeed { name: "Texas", short: "TEX" },
    TeamSeed { name: "McNeese", short: "MCN" },
    TeamSeed { name: "High Point", short: "HPU" },
    TeamSeed { name: "Troy", short: "TROY" },
    TeamSeed { name: "Wofford", short: "WOF" },
    TeamSeed { name: "SIU Edwardsville", short: "SIUE" },
];

const SOUTH_TEAMS: [TeamSeed; 16] = [
    TeamSeed { name: "Auburn", short: "AUB" },
    TeamSeed { name: "Michigan State", short: "MSU" },
    TeamSeed { name: "Iowa State", short: "ISU" },
    TeamSeed { name: "Texas A&M", short: "TAMU" },
    TeamSeed { name: "Michigan", short: "MICH" },
    TeamSeed { name: "Ole Miss", short: "MISS" },
    TeamSeed { name: "Marquette", short: "MARQ" },
    TeamSeed { name: "Louisville", short: "LOU" },
    TeamSeed { name: "Creighton", short: "CREI" },
    TeamSeed { name: "New Mexico", short: "UNM" },
    TeamSeed { name: "North Carolina", short: "UNC" },
    TeamSeed { name: "UC San Diego", short: "UCSD" },
    TeamSeed { name: "Yale", short: "YALE" },
    TeamSeed { name: "Lipscomb", short: "LIP" },
    TeamSeed { name: "Bryant", short: "BRY" },
    TeamSeed { name: "Alabama State", short: "ALST" },
];

const WEST_TEAMS: [TeamSeed; 16] = [
    TeamSeed { name: "Florida", short: "FLA" },
    TeamSeed { name: "St. John's", short: "SJU" },
    TeamSeed { name: "Texas Tech", short: "TTU" },
    TeamSeed { name: "Maryland", short: "MD" },
    TeamSeed { name: "Memphis", short: "MEM" },
    TeamSeed { name: "Missouri", short: "MIZ" },
    TeamSeed { name: "Kansas", short: "KU" },
    TeamSeed { name: "UConn", short: "UCONN" },
    TeamSeed { name: "Oklahoma", short: "OU" },
    TeamSeed { name: "Arkansas", short: "ARK" },
    TeamSeed { name: "Drake", short: "DRK" },
    TeamSeed { name: "Colorado State", short: "CSU" },
    TeamSeed { name: "Grand Canyon", short: "GCU" },
    TeamSeed { name: "UNC Wilmington", short: "UNCW" },
    TeamSeed { name: "Omaha", short: "OMA" },
    TeamSeed { name: "Norfolk State", short: "NORF" },
];

const REGION_LISTS: [&[TeamSeed; 16]; 4] = [&EAST_TEAMS, &MIDWEST_TEAMS, &SOUTH_TEAMS, &WEST_TEAMS];

struct MockPlayer {
    id: i64,
    name: &'static str,
    slug: &'static str,
    display_order: i64,
    chalk_bias: f64,
}

const PLAYERS: [MockPlayer; 10] = [
    MockPlayer { id: 1, name: "Alice Chen", slug: "alice-chen", display_order: 1, chalk_bias: 0.78 },
    MockPlayer { id: 2, name: "Marcus Vance", slug: "marcus-vance", display_order: 2, chalk_bias: 0.62 },
    MockPlayer { id: 3, name: "Sofia Patel", slug: "sofia-patel", display_order: 3, chalk_bias: 0.70 },
    MockPlayer { id: 4, name: "Jordan Brooks", slug: "jordan-brooks", display_order: 4, chalk_bias: 0.55 },
    MockPlayer { id: 5, name: "Devon Kim", slug: "devon-kim", display_order: 5, chalk_bias: 0.85 },
    MockPlayer { id: 6, name: "Elena Rostova", slug: "elena-rostova", display_order: 6, chalk_bias: 0.66 },
    MockPlayer { id: 7, name: "Liam O'Connor", slug: "liam-oconnor", display_order: 7, chalk_bias: 0.58 },
    MockPlayer { id: 8, name: "Maya Jackson", slug: "maya-jackson", display_order: 8, chalk_bias: 0.74 },
    MockPlayer { id: 9, name: "Noah Alvarez", slug: "noah-alvarez", display_order: 9, chalk_bias: 0.60 },
    MockPlayer { id: 10, name: "Priya Nair", slug: "priya-nair", display_order: 10, chalk_bias: 0.72 },
];

struct GameDef {
    game_id: i64,
    round: i64,
    region: Option<&'static str>,
    bracket_order: i64,
    points: i64,
    feeder_1: Option<i64>,
    feeder_2: Option<i64>,
}

/// Minimal deterministic PRNG (SplitMix64) used only for generating mock data.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

fn team_id(region_idx: usize, seed: i64) -> i64 {
    (region_idx as i64) * 16 + seed
}

fn seed_of(tid: i64) -> i64 {
    ((tid - 1) % 16) + 1
}

fn build_games() -> Vec<GameDef> {
    let mut games = Vec::with_capacity(63);

    // Round 1 (games 1..=32)
    for r in 0..4 {
        for p in 0..8 {
            let gid = (r * 8 + p + 1) as i64;
            games.push(GameDef {
                game_id: gid,
                round: 1,
                region: Some(REGIONS[r]),
                bracket_order: gid,
                points: ROUNDS[0].points,
                feeder_1: None,
                feeder_2: None,
            });
        }
    }

    // Round 2 (games 33..=48)
    for r in 0..4 {
        for p in 0..4 {
            let gid = (32 + r * 4 + p + 1) as i64;
            let f1 = (r * 8 + p * 2 + 1) as i64;
            let f2 = f1 + 1;
            games.push(GameDef {
                game_id: gid,
                round: 2,
                region: Some(REGIONS[r]),
                bracket_order: (r * 4 + p + 1) as i64,
                points: ROUNDS[1].points,
                feeder_1: Some(f1),
                feeder_2: Some(f2),
            });
        }
    }

    // Round 3 - Sweet 16 (games 49..=56)
    for r in 0..4 {
        for p in 0..2 {
            let gid = (48 + r * 2 + p + 1) as i64;
            let f1 = (32 + r * 4 + p * 2 + 1) as i64;
            let f2 = f1 + 1;
            games.push(GameDef {
                game_id: gid,
                round: 3,
                region: Some(REGIONS[r]),
                bracket_order: (r * 2 + p + 1) as i64,
                points: ROUNDS[2].points,
                feeder_1: Some(f1),
                feeder_2: Some(f2),
            });
        }
    }

    // Round 4 - Elite 8 (games 57..=60)
    for r in 0..4 {
        let gid = (56 + r + 1) as i64;
        let f1 = (48 + r * 2 + 1) as i64;
        let f2 = f1 + 1;
        games.push(GameDef {
            game_id: gid,
            round: 4,
            region: Some(REGIONS[r]),
            bracket_order: (r + 1) as i64,
            points: ROUNDS[3].points,
            feeder_1: Some(f1),
            feeder_2: Some(f2),
        });
    }

    // Round 5 - Final Four (games 61..=62): East vs West, Midwest vs South
    games.push(GameDef {
        game_id: 61,
        round: 5,
        region: None,
        bracket_order: 1,
        points: ROUNDS[4].points,
        feeder_1: Some(57),
        feeder_2: Some(60),
    });
    games.push(GameDef {
        game_id: 62,
        round: 5,
        region: None,
        bracket_order: 2,
        points: ROUNDS[4].points,
        feeder_1: Some(58),
        feeder_2: Some(59),
    });

    // Round 6 - Championship (game 63)
    games.push(GameDef {
        game_id: 63,
        round: 6,
        region: None,
        bracket_order: 1,
        points: ROUNDS[5].points,
        feeder_1: Some(61),
        feeder_2: Some(62),
    });

    games
}

fn matchup_for_r1(game_id: i64) -> (i64, i64) {
    let idx = (game_id - 1) as usize;
    let region_idx = idx / 8;
    let pair_idx = idx % 8;
    let (s1, s2) = R1_PAIRINGS[pair_idx];
    (team_id(region_idx, s1), team_id(region_idx, s2))
}

fn seed_win_prob(t1: i64, t2: i64, sharpness: f64) -> f64 {
    let s1 = seed_of(t1) as f64;
    let s2 = seed_of(t2) as f64;
    let diff = s2 - s1; // positive if t1 is the better (lower) seed
    1.0 / (1.0 + (-sharpness * diff).exp())
}

fn completed_timestamp(game_id: i64) -> String {
    if game_id <= 16 {
        let h = 12 + (game_id - 1) / 2;
        let m = if game_id % 2 == 1 { 15 } else { 45 };
        format!("2026-03-19T{h:02}:{m:02}:00Z")
    } else if game_id <= 32 {
        let offset = game_id - 17;
        let h = 12 + offset / 2;
        let m = if offset % 2 == 1 { 10 } else { 40 };
        format!("2026-03-20T{h:02}:{m:02}:00Z")
    } else if game_id <= 40 {
        let offset = game_id - 33;
        let h = 13 + offset;
        format!("2026-03-21T{h:02}:20:00Z")
    } else if game_id <= 48 {
        let offset = game_id - 41;
        let h = 13 + offset;
        format!("2026-03-22T{h:02}:30:00Z")
    } else if game_id <= 56 {
        let offset = game_id - 49;
        let h = 18 + (offset % 4);
        let day = if offset < 4 { 26 } else { 27 };
        format!("2026-03-{day:02}T{h:02}:15:00Z")
    } else if game_id <= 60 {
        let offset = game_id - 57;
        let h = 18 + (offset % 2) * 3;
        let day = if offset < 2 { 28 } else { 29 };
        format!("2026-03-{day:02}T{h:02}:05:00Z")
    } else if game_id <= 62 {
        let h = if game_id == 61 { 18 } else { 21 };
        format!("2026-04-04T{h:02}:00:00Z")
    } else {
        "2026-04-06T21:20:00Z".to_string()
    }
}

pub fn init_mock_database(conn: &Connection) -> Result<(), Error> {
    apply_schema(conn)?;

    conn.exec_batch("PRAGMA foreign_keys = ON; BEGIN TRANSACTION;")?;

    let result = (|| -> Result<(), Error> {
        // Clear any existing data for idempotent mock seeding
        for table in [
            "look_ahead_output",
            "simulation_output",
            "simulation_meta",
            "winners",
            "selections",
            "players",
            "games",
            "teams",
        ] {
            conn.execute(&format!("DELETE FROM {table}"), &[])?;
        }

        // Insert 64 teams
        for (r, region_name) in REGIONS.iter().enumerate() {
            for (idx, t) in REGION_LISTS[r].iter().enumerate() {
                let seed = (idx + 1) as i64;
                let tid = team_id(r, seed);
                conn.execute(
                    "INSERT INTO teams (team_id, name, short_name, region, seed) VALUES (?, ?, ?, ?, ?)",
                    &[
                        Param::Int(tid),
                        Param::Text(t.name),
                        Param::Text(t.short),
                        Param::Text(region_name),
                        Param::Int(seed),
                    ],
                )?;
            }
        }

        // Insert 63 games
        let games = build_games();
        for g in &games {
            conn.execute(
                "INSERT INTO games (game_id, round, region, bracket_order, points, feeder_game_1, feeder_game_2)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
                &[
                    Param::Int(g.game_id),
                    Param::Int(g.round),
                    g.region.map_or(Param::Null, Param::Text),
                    Param::Int(g.bracket_order),
                    Param::Int(g.points),
                    g.feeder_1.map_or(Param::Null, Param::Int),
                    g.feeder_2.map_or(Param::Null, Param::Int),
                ],
            )?;
        }

        // Insert 10 players
        for p in &PLAYERS {
            conn.execute(
                "INSERT INTO players (player_id, name, slug, display_order) VALUES (?, ?, ?, ?)",
                &[
                    Param::Int(p.id),
                    Param::Text(p.name),
                    Param::Text(p.slug),
                    Param::Int(p.display_order),
                ],
            )?;
        }

        // Deterministic mid-tournament results: Round of 64 + Round of 32 complete (48 games).
        // Deliberately include realistic upsets (12-over-5, 11-over-6, 10-over-7, 9-over-8, etc.).
        let upset_games: &[i64] = &[
            2,  // East 9 Baylor over 8 Miss St
            3,  // East 12 Liberty over 5 Oregon
            10, // Midwest 9 Georgia over 8 Gonzaga
            13, // Midwest 11 Texas over 6 Illinois
            19, // South 12 UC San Diego over 5 Michigan
            23, // South 10 New Mexico over 7 Marquette
            29, // West 11 Drake over 6 Missouri
            31, // West 10 Arkansas over 7 Kansas
            // Round of 32 upsets:
            38, // Midwest 11 Texas over 3 Kentucky
            47, // West 11 Drake over 3 Texas Tech
            48, // West 10 Arkansas over 2 St. John's
        ];

        let mut actual_winners: HashMap<i64, i64> = HashMap::new();
        for g in &games {
            if g.round > 2 {
                continue;
            }
            let (t1, t2) = if g.round == 1 {
                matchup_for_r1(g.game_id)
            } else {
                (
                    actual_winners[&g.feeder_1.unwrap()],
                    actual_winners[&g.feeder_2.unwrap()],
                )
            };
            let (fav, dog) = if seed_of(t1) <= seed_of(t2) {
                (t1, t2)
            } else {
                (t2, t1)
            };
            let (winner, loser) = if upset_games.contains(&g.game_id) {
                (dog, fav)
            } else {
                (fav, dog)
            };
            actual_winners.insert(g.game_id, winner);
            let ts = completed_timestamp(g.game_id);
            conn.execute(
                "INSERT INTO winners (game_id, team_id, loser_team_id, completed_at) VALUES (?, ?, ?, ?)",
                &[
                    Param::Int(g.game_id),
                    Param::Int(winner),
                    Param::Int(loser),
                    Param::Text(&ts),
                ],
            )?;
        }

        // Generate coherent bracket selections for each player
        let mut rng = Rng(0x2026_0322_0042_CAFE);
        let mut player_picks: Vec<Vec<i64>> = vec![vec![0; 64]; PLAYERS.len()];

        for (pi, player) in PLAYERS.iter().enumerate() {
            for g in &games {
                let (t1, t2) = if g.round == 1 {
                    matchup_for_r1(g.game_id)
                } else {
                    (
                        player_picks[pi][g.feeder_1.unwrap() as usize],
                        player_picks[pi][g.feeder_2.unwrap() as usize],
                    )
                };
                let sharpness = 0.22 + (player.chalk_bias - 0.50) * 0.55;
                let p_t1 = seed_win_prob(t1, t2, sharpness);
                let pick = if rng.next_f64() < p_t1 { t1 } else { t2 };
                player_picks[pi][g.game_id as usize] = pick;

                conn.execute(
                    "INSERT INTO selections (player_id, game_id, team_id) VALUES (?, ?, ?)",
                    &[
                        Param::Int(player.id),
                        Param::Int(g.game_id),
                        Param::Int(pick),
                    ],
                )?;
            }
        }

        // Seed simulation_meta and coherent pre-computed simulation_output & look_ahead_output
        let generated_at = "2026-03-22T22:00:00Z";
        let iterations: usize = 10_000;
        conn.execute(
            "INSERT INTO simulation_meta (run_id, iterations, as_of_game_id, generated_at) VALUES (1, ?, 48, ?)",
            &[Param::Int(iterations as i64), Param::Text(generated_at)],
        )?;

        // Compute current points for each player from the 48 completed games
        let mut base_points = [0i64; PLAYERS.len()];
        for g in games.iter().take(48) {
            let w = actual_winners[&g.game_id];
            for pi in 0..PLAYERS.len() {
                if player_picks[pi][g.game_id as usize] == w {
                    base_points[pi] += g.points;
                }
            }
        }

        // Sweet 16 matchups (games 49..=56) are known because all 48 R1+R2 games are complete.
        let mut s16_matchups: Vec<(i64, i64, i64)> = Vec::new();
        for g in games.iter().filter(|g| g.round == 3) {
            s16_matchups.push((
                g.game_id,
                actual_winners[&g.feeder_1.unwrap()],
                actual_winners[&g.feeder_2.unwrap()],
            ));
        }

        // Run a fixed-seed roll-out purely to populate coherent static mock tables in SQLite.
        let mut sim_rng = Rng(0x2026_1224_9999_BEEF);
        let mut c_1st_out = [0usize; PLAYERS.len()];
        let mut c_t1_plus = [0usize; PLAYERS.len()];
        let mut c_2nd_plus = [0usize; PLAYERS.len()];
        let mut c_t2_plus = [0usize; PLAYERS.len()];
        let mut c_3rd_plus = [0usize; PLAYERS.len()];
        let mut c_t3_plus = [0usize; PLAYERS.len()];

        // Track conditional stats for each of the 16 Sweet 16 team wins
        let mut cond_games = [[0usize; 2]; 8];
        let mut cond_t1 = [[[0usize; PLAYERS.len()]; 2]; 8];
        let mut cond_top3 = [[[0usize; PLAYERS.len()]; 2]; 8];

        let mut sim_winner = [0i64; 64];
        for (gid, w) in &actual_winners {
            sim_winner[*gid as usize] = *w;
        }

        for _ in 0..iterations {
            let mut scores = base_points;
            for g in games.iter().filter(|g| g.round >= 3) {
                let t1 = sim_winner[g.feeder_1.unwrap() as usize];
                let t2 = sim_winner[g.feeder_2.unwrap() as usize];
                let p_t1 = seed_win_prob(t1, t2, 0.24);
                let w = if sim_rng.next_f64() < p_t1 { t1 } else { t2 };
                sim_winner[g.game_id as usize] = w;
                for pi in 0..PLAYERS.len() {
                    if player_picks[pi][g.game_id as usize] == w {
                        scores[pi] += g.points;
                    }
                }
            }

            // Compute finish rank boundaries
            let mut sorted = scores;
            sorted.sort_unstable_by(|a, b| b.cmp(a));
            let s1 = sorted[0];
            let s3 = sorted[2];
            let count_s1 = scores.iter().filter(|&&s| s == s1).count();

            let mut is_t1 = [false; PLAYERS.len()];
            let mut is_t3 = [false; PLAYERS.len()];
            for pi in 0..PLAYERS.len() {
                let sc = scores[pi];
                let strictly_above = scores.iter().filter(|&&x| x > sc).count();
                let strictly_above_plus_ties = scores.iter().filter(|&&x| x >= sc).count();
                if sc == s1 && count_s1 == 1 {
                    c_1st_out[pi] += 1;
                }
                if strictly_above == 0 {
                    c_t1_plus[pi] += 1;
                    is_t1[pi] = true;
                }
                if strictly_above <= 1 && (strictly_above == 0 || sc > s3) {
                    c_2nd_plus[pi] += 1;
                }
                if strictly_above <= 1 {
                    c_t2_plus[pi] += 1;
                }
                if strictly_above <= 2 && (strictly_above <= 1 || strictly_above_plus_ties <= 3) {
                    c_3rd_plus[pi] += 1;
                }
                if strictly_above <= 2 {
                    c_t3_plus[pi] += 1;
                    is_t3[pi] = true;
                }
            }

            for (mi, (gid, t1, _t2)) in s16_matchups.iter().enumerate() {
                let side = if sim_winner[*gid as usize] == *t1 { 0 } else { 1 };
                cond_games[mi][side] += 1;
                for pi in 0..PLAYERS.len() {
                    if is_t1[pi] {
                        cond_t1[mi][side][pi] += 1;
                    }
                    if is_t3[pi] {
                        cond_top3[mi][side][pi] += 1;
                    }
                }
            }
        }

        let inv = 100.0 / (iterations as f64);
        let mut baseline_t1 = [0.0f64; PLAYERS.len()];
        for (pi, player) in PLAYERS.iter().enumerate() {
            let p_1st = c_1st_out[pi] as f64 * inv;
            let p_t1 = c_t1_plus[pi] as f64 * inv;
            let p_2nd = c_2nd_plus[pi] as f64 * inv;
            let p_t2 = c_t2_plus[pi] as f64 * inv;
            let p_3rd = c_3rd_plus[pi] as f64 * inv;
            let p_t3 = c_t3_plus[pi] as f64 * inv;
            baseline_t1[pi] = p_t1;

            conn.execute(
                "INSERT INTO simulation_output (
                    player_id, pct_1st_outright, pct_tie_1st_or_better,
                    pct_2nd_or_better, pct_tie_2nd_or_better,
                    pct_3rd_or_better, pct_tie_3rd_or_better
                 ) VALUES (?, ?, ?, ?, ?, ?, ?)",
                &[
                    Param::Int(player.id),
                    Param::Float(round3(p_1st)),
                    Param::Float(round3(p_t1.max(p_1st))),
                    Param::Float(round3(p_2nd.max(p_t1))),
                    Param::Float(round3(p_t2.max(p_2nd).max(p_t1))),
                    Param::Float(round3(p_3rd.max(p_t2))),
                    Param::Float(round3(p_t3.max(p_3rd).max(p_t2))),
                ],
            )?;
        }

        // Insert look_ahead_output for each player across all 8 Sweet 16 games (16 candidate wins)
        for (pi, player) in PLAYERS.iter().enumerate() {
            let mut rows: Vec<(i64, i64, f64, f64, f64)> = Vec::with_capacity(16);
            for (mi, (gid, t1, t2)) in s16_matchups.iter().enumerate() {
                for (side, tid) in [(*t1), (*t2)].iter().enumerate() {
                    let denom = cond_games[mi][side].max(1) as f64;
                    let pct_1st_if = (cond_t1[mi][side][pi] as f64 * 100.0) / denom;
                    let pct_top3_if = (cond_top3[mi][side][pi] as f64 * 100.0) / denom;
                    let delta = pct_1st_if - baseline_t1[pi];
                    rows.push((*gid, *tid, delta, pct_1st_if, pct_top3_if));
                }
            }
            rows.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
            for (rank_idx, (gid, tid, delta, p1, p3)) in rows.into_iter().enumerate() {
                conn.execute(
                    "INSERT INTO look_ahead_output (
                        player_id, game_id, team_id,
                        win_delta_pct_1st, pct_1st_if_win, pct_top3_if_win, impact_rank
                     ) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    &[
                        Param::Int(player.id),
                        Param::Int(gid),
                        Param::Int(tid),
                        Param::Float(round3(delta)),
                        Param::Float(round3(p1)),
                        Param::Float(round3(p3)),
                        Param::Int((rank_idx + 1) as i64),
                    ],
                )?;
            }
        }

        Ok(())
    })();

    match result {
        Ok(()) => {
            conn.exec_batch("COMMIT;")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.exec_batch("ROLLBACK;");
            Err(e)
        }
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
