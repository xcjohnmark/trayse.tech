//! `trayse-resolver` command line.
//!
//!   trayse-resolver read primary <football-data match id>
//!   trayse-resolver read secondary <API-Football fixture id>
//!   trayse-resolver match <football-data competition code> <YYYY-MM-DD>
//!   trayse-resolver arweave-put <file> <content type>
//!   trayse-resolver db-migrate <migrations/NNNN_name.sql>
//!   trayse-resolver check-post <registration.json>
//!   trayse-resolver resolve <registration.json> [--once]
//!   trayse-resolver escalations
//!   trayse-resolver decide <resolution> outcome:<i>|void:<code> <reviewer> <reasoning> [document ...]
//!
//! Keys come from FOOTBALL_DATA_API_KEY and API_FOOTBALL_KEY (environment or
//! `.env.local`) and are never printed.
use std::process::ExitCode;

use trayse_resolver::matching::{find_secondary, secondary_league, Match};
use trayse_resolver::providers::api_football::ApiFootball;
use trayse_resolver::providers::football_data::FootballData;
use trayse_resolver::providers::FixtureSource;
use trayse_resolver::{chain, config, worker};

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

/// The Arweave upload key (`EVIDENCE_KEYPAIR`, default
/// `~/.config/solana/trayse/evidence.json`): never the resolver key.
fn evidence_key_path() -> String {
    config::var("EVIDENCE_KEYPAIR").unwrap_or_else(|| {
        format!(
            "{}/.config/solana/trayse/evidence.json",
            std::env::var("HOME").unwrap_or_default()
        )
    })
}

fn db() -> Result<trayse_resolver::db::Db, String> {
    trayse_resolver::db::Db::new(&config::require("DATABASE_URL")?)
}

/// Devnet RPC: RPC_URL, else Helius with HELIUS_API_KEY, else the public
/// endpoint (as `packages/clients/scripts/network.ts`).
fn rpc() -> chain::Rpc {
    let url = config::var("RPC_URL").unwrap_or_else(|| match config::var("HELIUS_API_KEY") {
        Some(k) => format!("https://devnet.helius-rpc.com/?api-key={k}"),
        None => "https://api.devnet.solana.com".into(),
    });
    chain::Rpc { url }
}

/// The resolver key's address, asked of the signing service.
fn signer_pubkey() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = std::process::Command::new(exe.with_file_name("trayse-signer"))
        .arg("--pubkey")
        .output()
        .map_err(|e| format!("trayse-signer: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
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
        ["arweave-put", file, content_type] => {
            let data = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            let key = trayse_resolver::arweave::load_key(&evidence_key_path())?;
            let hash = trayse_resolver::providers::hex(&trayse_commit::sha256(&data));
            let item = trayse_resolver::arweave::data_item(
                &key,
                &[
                    ("Content-Type", content_type),
                    ("App-Name", "Trayse"),
                    ("SHA-256", &hash),
                ],
                &data,
            );
            let receipt = trayse_resolver::arweave::upload(&item)?;
            println!(
                "{}",
                serde_json::json!({ "id": receipt.id, "sha256": hash, "bytes": item.bytes.len(),
                    "url": format!("{}/{}", trayse_resolver::arweave::GATEWAY, receipt.id),
                    "receipt": receipt })
            );
        }
        ["db-migrate", file] => {
            let sql = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let n = db()?.migrate(&sql)?;
            println!("{file}: {n} statements applied");
        }
        ["check-post", file] => {
            // Simulates this registration's post_outcome now, with a dummy
            // evidence hash and no signature: checks the account list and
            // arguments against the deployed program without posting.
            let reg = worker::load(std::path::Path::new(file))?;
            let rpc = rpc();
            let msg = chain::post_outcome_message(
                &chain::pubkey(&signer_pubkey()?)?,
                &chain::pubkey(&reg.devnet.resolution)?,
                &reg.template_id,
                reg.template_version,
                trayse_resolver::evidence::PostedResult::Outcome { index: 0 },
                [1; 32],
                rpc.latest_blockhash()?,
            )?;
            let sim = rpc.simulate(&chain::transaction(&msg, &[0; 64]))?;
            println!("{}", serde_json::to_string_pretty(&sim).map_err(|e| e.to_string())?);
        }
        ["resolve", file, rest @ ..] => {
            let once = rest.contains(&"--once");
            let reg = worker::load(std::path::Path::new(file))?;
            let (rpc, db) = (rpc(), db()?);
            let (p, s) = (primary()?, secondary()?);
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let w = worker::Worker {
                rpc: &rpc,
                db: &db,
                primary: &p,
                secondary: &s,
                signer: exe.with_file_name("trayse-signer"),
                resolver: signer_pubkey()?,
                evidence_key: evidence_key_path(),
                evidence_dir: std::path::Path::new(file)
                    .parent()
                    .unwrap_or(std::path::Path::new("."))
                    .join("evidence"),
            };
            loop {
                let pass = w.step(&reg, now())?;
                println!("{} {pass:?}", now());
                match pass {
                    worker::Pass::Due(due, _) if !once => {
                        let secs = (due - now()).clamp(1, 3_600) as u64;
                        std::thread::sleep(std::time::Duration::from_secs(secs));
                    }
                    _ => break,
                }
            }
        }
        ["escalations"] => {
            for row in db()?.escalations()? {
                println!("{row}");
            }
        }
        ["decide", resolution, result, reviewer, reasoning, docs @ ..] => {
            let result = match result.split_once(':') {
                Some(("outcome", n)) => trayse_resolver::evidence::PostedResult::Outcome {
                    index: n.parse().map_err(|_| "bad outcome index")?,
                },
                Some(("void", n)) => trayse_resolver::evidence::PostedResult::Void {
                    reason: n.parse().map_err(|_| "bad void reason")?,
                },
                _ => return Err("result is outcome:<index> or void:<reason>".into()),
            };
            db()?.decide(
                resolution,
                &trayse_resolver::evidence::ManualDecision {
                    reviewer: reviewer.to_string(),
                    decided_at: now(),
                    result,
                    reasoning: reasoning.to_string(),
                    documents: docs.iter().map(|d| d.to_string()).collect(),
                },
            )?;
            println!("decision recorded for {resolution}");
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
                "usage: trayse-resolver read primary|secondary <id> | match <code> <date> | pairs <date> | prepare <template@version> <fixture> [line] | arweave-put <file> <content type> | db-migrate <file> | check-post <registration> | resolve <registration> [--once] | escalations | decide <resolution> <result> <reviewer> <reasoning> [docs]".into(),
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
