//! `trayse-resolver` command line.
//!
//!   trayse-resolver read primary <football-data match id>
//!   trayse-resolver read secondary <API-Football fixture id>
//!   trayse-resolver match <football-data competition code> <YYYY-MM-DD>
//!
//! Keys come from FOOTBALL_DATA_API_KEY and API_FOOTBALL_KEY (environment or
//! `.env.local`) and are never printed.
use std::process::ExitCode;

use trayse_resolver::config;
use trayse_resolver::matching::{find_secondary, secondary_league, Match};
use trayse_resolver::providers::api_football::ApiFootball;
use trayse_resolver::providers::football_data::FootballData;
use trayse_resolver::providers::FixtureSource;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn primary() -> Result<FootballData, String> {
    Ok(FootballData {
        token: config::require("FOOTBALL_DATA_API_KEY")?,
    })
}

fn secondary() -> Result<ApiFootball, String> {
    Ok(ApiFootball {
        key: config::require("API_FOOTBALL_KEY")?,
    })
}

fn run(args: &[String]) -> Result<(), String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["read", "primary", id] => {
            let r = primary()?.read(id, now()).map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
            );
        }
        ["read", "secondary", id] => {
            let r = secondary()?.read(id, now()).map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?
            );
        }
        ["prepare", template, fixture, rest @ ..] => {
            // Market parameters for a football fixture (devnet admission).
            let (id, version) = template.split_once('@').ok_or("template is id@version")?;
            let version: u16 = version.parse().map_err(|_| "bad version")?;
            let line = rest.first().copied();
            let t = now();
            let fd = primary()?;
            let first = fd.read(fixture, t).map_err(|e| e.to_string())?;
            let kickoff = first.provider_kickoff.ok_or("no kick-off")?;
            if kickoff <= t {
                return Err("the match has already kicked off".into());
            }
            let date = trayse_resolver::providers::utc_date(kickoff);
            let all = fd.all_on(&date, t).map_err(|e| e.to_string())?;
            let code = all
                .iter()
                .find(|(_, r)| r.fixture_id == *fixture)
                .map(|(c, _)| c.clone())
                .ok_or("fixture not in the date listing")?;
            let league = secondary_league(&code)
                .ok_or(format!("{code} is not covered by both providers"))?;
            let cands = secondary()?
                .fixtures_on(league, &date, t)
                .map_err(|e| e.to_string())?;
            let sid = match find_secondary(&first, kickoff, &cands) {
                Match::Found(id) => id,
                other => return Err(format!("secondary fixture: {other:?}")),
            };
            let secondary_report = cands
                .into_iter()
                .find(|c| c.fixture_id == sid)
                .expect("found");
            let spec_path = format!("templates/{id}/{version}.json");
            let spec = std::fs::read(&spec_path).map_err(|e| format!("{spec_path}: {e}"))?;
            let mut salt = [0u8; 32];
            std::io::Read::read_exact(
                &mut std::fs::File::open("/dev/urandom").map_err(|e| format!("random: {e}"))?,
                &mut salt,
            )
            .map_err(|e| e.to_string())?;
            let p = trayse_resolver::admission::prepare(
                &spec,
                id,
                version,
                first,
                secondary_report,
                line,
                salt,
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?
            );
        }
        ["pairs", date] => {
            // Every match on `date` in a competition both cover, with its
            // secondary counterpart, status and regulation score at both.
            let p = primary()?.all_on(date, now()).map_err(|e| e.to_string())?;
            let s = secondary()?
                .all_on(date, now())
                .map_err(|e| e.to_string())?;
            for (code, m) in &p {
                let Some(league) = secondary_league(code) else {
                    continue;
                };
                let cands: Vec<_> = s
                    .iter()
                    .filter(|(l, _)| *l == league)
                    .map(|(_, r)| r.clone())
                    .collect();
                let k = m.provider_kickoff.unwrap_or_default();
                match find_secondary(m, k, &cands) {
                    Match::Found(id) => {
                        let c = cands
                            .iter()
                            .find(|c| c.fixture_id == id)
                            .expect("candidate");
                        println!(
                            "{code} {} {} v {} | {} {:?} {:?} | {} {} {:?} {:?} first={:?}",
                            m.fixture_id,
                            m.home_team,
                            m.away_team,
                            m.provider_status,
                            m.status,
                            m.regulation,
                            id,
                            c.provider_status,
                            c.status,
                            c.regulation,
                            c.actual_kickoff
                        );
                    }
                    other => println!(
                        "{code} {} {} v {} | {} -> {other:?}",
                        m.fixture_id, m.home_team, m.away_team, m.provider_status
                    ),
                }
            }
        }
        ["match", code, date] => {
            let league =
                secondary_league(code).ok_or(format!("{code} is not covered by both providers"))?;
            let p = primary()?
                .matches_on(code, date, now())
                .map_err(|e| e.to_string())?;
            let s = secondary()?
                .fixtures_on(league, date, now())
                .map_err(|e| e.to_string())?;
            println!(
                "{code} {date}: {} primary, {} secondary (league {league})",
                p.len(),
                s.len()
            );
            let mut unmatched = 0;
            for m in &p {
                let k = m.provider_kickoff.unwrap_or_default();
                let found = find_secondary(m, k, &s);
                let shown = match &found {
                    Match::Found(id) => {
                        let c = s.iter().find(|c| &c.fixture_id == id).expect("candidate");
                        format!("{id} {} v {}", c.home_team, c.away_team)
                    }
                    other => {
                        unmatched += 1;
                        format!("{other:?}")
                    }
                };
                println!(
                    "  {} {} v {} -> {shown}",
                    m.fixture_id, m.home_team, m.away_team
                );
            }
            if unmatched > 0 {
                return Err(format!("{unmatched} unmatched"));
            }
        }
        _ => {
            return Err(
                "usage: trayse-resolver read primary|secondary <id> | match <code> <date>".into(),
            )
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
