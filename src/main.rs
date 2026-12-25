mod mock;
mod model;
mod render;
mod schema;
mod sqlite;

use std::path::PathBuf;
use std::process::ExitCode;

use crate::model::TournamentData;
use crate::render::generate_all_reports;
use crate::schema::validate_database;
use crate::sqlite::{Connection, Error};

struct CliArgs {
    db: PathBuf,
    out: Option<PathBuf>,
    init_mock: bool,
}

fn print_usage() {
    eprintln!(
        "Usage:
  rusty-hoops --db <path/to/pool.db> --out <path/to/output_dir>
  rusty-hoops --db <path/to/pool.db> --init-mock [--out <path/to/output_dir>]

Options:
  --db <path>     Path to the SQLite database file
  --out <dir>     Output directory for generated static HTML/CSS reports
  --init-mock     Create/reset schema and seed realistic mid-tournament mock data
  -h, --help      Show this help message"
    );
}

fn parse_args<I, S>(args: I) -> Result<Option<CliArgs>, Error>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut db: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut init_mock = false;

    let mut iter = args.into_iter().map(Into::into);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--db" => {
                let val = iter
                    .next()
                    .ok_or_else(|| Error::new("Missing value for --db"))?;
                db = Some(PathBuf::from(val));
            }
            "--out" => {
                let val = iter
                    .next()
                    .ok_or_else(|| Error::new("Missing value for --out"))?;
                out = Some(PathBuf::from(val));
            }
            "--init-mock" => {
                init_mock = true;
            }
            "-h" | "--help" => {
                return Ok(None);
            }
            other => {
                return Err(Error::new(format!("Unknown argument: {other}")));
            }
        }
    }

    let db = db.ok_or_else(|| Error::new("Missing required argument: --db <path>"))?;
    if !init_mock && out.is_none() {
        return Err(Error::new(
            "Provide --out <dir> to generate reports, or --init-mock to seed the database",
        ));
    }

    Ok(Some(CliArgs { db, out, init_mock }))
}

fn run(args: CliArgs) -> Result<(), Error> {
    if args.init_mock {
        if let Some(parent) = args.db.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    Error::new(format!(
                        "Failed to create database directory '{}': {e}",
                        parent.display()
                    ))
                })?;
            }
        }
        let conn = Connection::open_create(&args.db)?;
        mock::init_mock_database(&conn)?;
        println!("Initialized mock SQLite database at {}", args.db.display());
    }

    if let Some(out_dir) = args.out {
        let conn = Connection::open_readonly(&args.db)?;
        validate_database(&conn)?;
        let data = TournamentData::load(&conn)?;
        generate_all_reports(&data, &out_dir).map_err(|e| {
            Error::new(format!(
                "Failed to write reports to '{}': {e}",
                out_dir.display()
            ))
        })?;
        println!(
            "Generated reports in {} ({} players, {} / 63 games completed)",
            out_dir.display(),
            data.standings.len(),
            data.completed_games()
        );
    }

    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(args) {
        Ok(Some(cli)) => match run(cli) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Error: {e}");
                ExitCode::FAILURE
            }
        },
        Ok(None) => {
            print_usage();
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {e}\n");
            print_usage();
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "rusty_hoops_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn mock_mid_tournament_reports_and_determinism() {
        let dir = unique_temp_dir("mid");
        let db = dir.join("pool.db");
        let out1 = dir.join("out1");
        let out2 = dir.join("out2");

        run(CliArgs {
            db: db.clone(),
            out: Some(out1.clone()),
            init_mock: true,
        })
        .unwrap();
        run(CliArgs {
            db: db.clone(),
            out: Some(out2.clone()),
            init_mock: false,
        })
        .unwrap();

        let files = ["index.html", "scoresheet.html", "simulations.html", "styles.css", "mobile.css"];
        for f in files {
            let a = fs::read(out1.join(f)).unwrap();
            let b = fs::read(out2.join(f)).unwrap();
            assert_eq!(a, b, "Output file {f} was not byte-identical across runs");
        }

        let standings = fs::read_to_string(out1.join("index.html")).unwrap();
        assert!(standings.contains("mobile.css"));
        assert!(standings.contains("Recent Winners"));
        assert!(standings.contains("48 / 63 games completed"));
        assert!(standings.contains("Best Finish"));

        let sheet = fs::read_to_string(out1.join("scoresheet.html")).unwrap();
        assert!(sheet.contains("Round of 64"));
        assert!(sheet.contains("Round of 32"));
        assert!(sheet.contains("Sweet 16"));
        assert!(sheet.contains("Elite 8"));
        assert!(sheet.contains("Final Four"));
        assert!(sheet.contains("Championship"));
        assert!(sheet.contains("class=\"winner\""));
        assert!(sheet.contains("class=\"eliminated\""));
        assert!(sheet.contains("class=\"pending\""));
        assert!(sheet.contains("class=\"team-live\""));
        assert!(sheet.contains("class=\"team-eliminated\""));
        assert!(sheet.contains(">Winner<"));
        assert!(sheet.contains("scoring-table"));

        let css = fs::read_to_string(out1.join("styles.css")).unwrap();
        assert!(css.contains("#ffd54f"));
        assert!(css.contains("border: none"));

        let sims = fs::read_to_string(out1.join("simulations.html")).unwrap();
        assert!(sims.contains("10,000 simulations"));
        assert!(sims.contains("Tie 1st+"));
        assert!(sims.contains("Tie 2nd+"));
        assert!(sims.contains("Tie 3rd+"));
        assert!(sims.contains("look_ahead/alice-chen.html"));

        // Verify 3-decimal percentage formatting appears in simulations.html
        let has_3dec_pct = sims
            .split('%')
            .take(sims.matches('%').count())
            .any(|seg| {
                let tail: String = seg.chars().rev().take(6).collect::<String>().chars().rev().collect();
                tail.contains('.')
                    && tail.split('.').nth(1).map(|d| d.len() == 3 && d.chars().all(|c| c.is_ascii_digit())).unwrap_or(false)
            });
        assert!(has_3dec_pct, "Expected 3-decimal-place percentages in simulations.html");

        let look_ahead = fs::read_to_string(out1.join("look_ahead/alice-chen.html")).unwrap();
        assert!(look_ahead.contains("Rooting Interest Matrix"));
        assert!(look_ahead.contains("../simulations.html"));
        assert!(look_ahead.contains("../index.html"));
        assert_eq!(look_ahead, fs::read_to_string(out2.join("look_ahead/alice-chen.html")).unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pre_tournament_and_completed_edge_cases() {
        let dir = unique_temp_dir("edges");
        let db = dir.join("pool.db");
        let out_pre = dir.join("pre");
        let out_done = dir.join("done");

        // Pre-tournament: 0 winners
        {
            let conn = Connection::open_create(&db).unwrap();
            mock::init_mock_database(&conn).unwrap();
            conn.exec_batch("DELETE FROM look_ahead_output; DELETE FROM simulation_output; DELETE FROM simulation_meta; DELETE FROM winners;").unwrap();
        }
        run(CliArgs {
            db: db.clone(),
            out: Some(out_pre.clone()),
            init_mock: false,
        })
        .unwrap();

        let standings_pre = fs::read_to_string(out_pre.join("index.html")).unwrap();
        assert!(standings_pre.contains("No games completed yet."));
        assert!(standings_pre.contains("155"));

        let sheet_pre = fs::read_to_string(out_pre.join("scoresheet.html")).unwrap();
        assert!(!sheet_pre.contains("class=\"eliminated\""));
        assert!(!sheet_pre.contains("class=\"team-eliminated\""));

        // Completed tournament: fill remaining 15 games (49..=63)
        {
            let conn = Connection::open_create(&db).unwrap();
            mock::init_mock_database(&conn).unwrap();
            let mut winners: std::collections::HashMap<i64, i64> = conn
                .query_map("SELECT game_id, team_id FROM winners", &[], |r| {
                    Ok((r.get_i64(0), r.get_i64(1)))
                })
                .unwrap()
                .into_iter()
                .collect();
            let remaining = conn
                .query_map(
                    "SELECT game_id, feeder_game_1, feeder_game_2 FROM games WHERE round >= 3 ORDER BY game_id ASC",
                    &[],
                    |r| Ok((r.get_i64(0), r.get_i64(1), r.get_i64(2))),
                )
                .unwrap();
            for (gid, f1, f2) in remaining {
                let w = winners[&f1];
                let l = winners[&f2];
                winners.insert(gid, w);
                conn.execute(
                    "INSERT INTO winners (game_id, team_id, loser_team_id, completed_at) VALUES (?, ?, ?, '2026-04-06T22:00:00Z')",
                    &[sqlite::Param::Int(gid), sqlite::Param::Int(w), sqlite::Param::Int(l)],
                )
                .unwrap();
            }
        }
        run(CliArgs {
            db: db.clone(),
            out: Some(out_done.clone()),
            init_mock: false,
        })
        .unwrap();

        let sheet_done = fs::read_to_string(out_done.join("scoresheet.html")).unwrap();
        assert!(!sheet_done.contains("class=\"pending\""));
        assert!(sheet_done.contains("63 / 63 games completed"));

        let la_done = fs::read_to_string(out_done.join("look_ahead/alice-chen.html")).unwrap();
        assert!(la_done.contains("Tournament complete"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn html_escaping_and_validation_errors() {
        let dir = unique_temp_dir("escape");
        let db = dir.join("pool.db");
        let out = dir.join("out");

        {
            let conn = Connection::open_create(&db).unwrap();
            mock::init_mock_database(&conn).unwrap();
            conn.execute(
                "UPDATE players SET name = ? WHERE player_id = 1",
                &[sqlite::Param::Text("<script>alert(\"x&y\")</script>")],
            )
            .unwrap();
        }
        run(CliArgs {
            db: db.clone(),
            out: Some(out.clone()),
            init_mock: false,
        })
        .unwrap();

        let standings = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(!standings.contains("<script>alert"));
        assert!(standings.contains("&lt;script&gt;alert(&quot;x&amp;y&quot;)&lt;/script&gt;"));

        // Missing table must fail validation
        let bad_db = dir.join("bad.db");
        {
            let conn = Connection::open_create(&bad_db).unwrap();
            conn.exec_batch("CREATE TABLE only_one (id INTEGER);").unwrap();
        }
        let err = run(CliArgs {
            db: bad_db,
            out: Some(dir.join("bad_out")),
            init_mock: false,
        })
        .unwrap_err();
        assert!(err.to_string().contains("Missing required table"));

        let _ = fs::remove_dir_all(&dir);
    }
}
