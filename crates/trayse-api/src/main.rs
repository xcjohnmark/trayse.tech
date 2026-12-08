//! `trayse-api`: serves the protocol API.
//!
//!   BIND               address (default 127.0.0.1:8787)
//!   TEMPLATES_DIR      default ./templates
//!   DATABASE_URL       Neon (credentials, evidence, disclosures)
//!   RPC_URL / HELIUS_API_KEY   devnet RPC, as the resolver
//!   FOOTBALL_DATA_API_KEY, API_FOOTBALL_KEY
//!   REGISTRAR_KEYPAIR  default ~/.config/solana/trayse/registrar.json; if
//!                      absent, approvals are quoted but never signed
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trayse_api::ports::{NeonStore, ProviderFixtures, RpcChain};
use trayse_resolver::config;
use trayse_resolver::providers::api_football::ApiFootball;
use trayse_resolver::providers::football_data::FootballData;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn random_salt() -> [u8; 32] {
    let mut salt = [0u8; 32];
    std::io::Read::read_exact(
        &mut std::fs::File::open("/dev/urandom").expect("/dev/urandom"),
        &mut salt,
    )
    .expect("random bytes");
    salt
}

fn main() -> Result<(), String> {
    let templates = config::var("TEMPLATES_DIR").unwrap_or_else(|| "templates".into());
    let catalog = trayse_api::catalog::load(std::path::Path::new(&templates))?;
    let rpc_url = config::var("RPC_URL").unwrap_or_else(|| match config::var("HELIUS_API_KEY") {
        Some(k) => format!("https://devnet.helius-rpc.com/?api-key={k}"),
        None => "https://api.devnet.solana.com".into(),
    });
    let registrar_path = config::var("REGISTRAR_KEYPAIR").unwrap_or_else(|| {
        format!(
            "{}/.config/solana/trayse/registrar.json",
            std::env::var("HOME").unwrap_or_default()
        )
    });
    let registrar = trayse_resolver::arweave::load_key(&registrar_path).ok();
    let state = Arc::new(trayse_api::Inner {
        catalog,
        chain: Arc::new(RpcChain {
            rpc: trayse_resolver::chain::Rpc { url: rpc_url },
        }),
        fixtures: Arc::new(ProviderFixtures {
            primary: FootballData {
                token: config::require("FOOTBALL_DATA_API_KEY")?,
            },
            secondary: ApiFootball {
                key: config::require("API_FOOTBALL_KEY")?,
            },
        }),
        store: Arc::new(NeonStore {
            db: trayse_resolver::db::Db::new(&config::require("DATABASE_URL")?)?,
        }),
        registrar,
        clock: Arc::new(now),
        salt: Arc::new(random_salt),
        options_cache: Mutex::new(HashMap::new()),
    });
    let bind = config::var("BIND").unwrap_or_else(|| "127.0.0.1:8787".into());
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(&bind)
            .await
            .map_err(|e| format!("{bind}: {e}"))?;
        eprintln!(
            "trayse-api on http://{bind}/protocol/v1 (registrar key: {})",
            if state.registrar.is_some() {
                "loaded"
            } else {
                "absent"
            }
        );
        axum::serve(listener, trayse_api::router(state))
            .await
            .map_err(|e| e.to_string())
    })
}
