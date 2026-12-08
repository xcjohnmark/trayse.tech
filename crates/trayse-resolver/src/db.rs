//! The escalation queue and reviewer decisions in Neon PostgreSQL (phase
//! 3.4.6), over Neon's HTTP SQL endpoint (`POST https://<host>/sql`, the
//! connection string in the `Neon-Connection-String` header), so the
//! worker needs no Postgres driver. One statement per request.
//!
//! Tables: `migrations/0001_resolver.sql`.

use std::time::Duration;

use serde_json::{json, Value};

use crate::evidence::{ManualDecision, PostedResult};
use crate::job::{Job, JobState};
use crate::modules::Decision;

pub struct Db {
    url: String,
    endpoint: String,
}

impl Db {
    /// From a `postgresql://user:pass@host/db?...` connection string.
    pub fn new(connection: &str) -> Result<Self, String> {
        let rest = connection
            .split_once("://")
            .map(|(_, r)| r)
            .ok_or("DATABASE_URL is not a URL")?;
        let host = rest
            .rsplit_once('@')
            .map(|(_, h)| h)
            .unwrap_or(rest)
            .split(['/', ':', '?'])
            .next()
            .filter(|h| !h.is_empty())
            .ok_or("DATABASE_URL has no host")?;
        Ok(Self {
            url: connection.to_string(),
            endpoint: format!("https://{host}/sql"),
        })
    }

    /// Runs one statement; returns its rows as JSON objects.
    pub fn query(&self, sql: &str, params: Vec<Value>) -> Result<Vec<Value>, String> {
        let resp = ureq::post(&self.endpoint)
            .timeout(Duration::from_secs(30))
            .set("Neon-Connection-String", &self.url)
            .send_json(json!({ "query": sql, "params": params }))
            .map_err(|e| match e {
                // The body carries Postgres's message; never the URL.
                ureq::Error::Status(code, r) => {
                    format!("database {code}: {}", r.into_string().unwrap_or_default())
                }
                ureq::Error::Transport(t) => format!("database transport: {}", t.kind()),
            })?;
        let v: Value = resp.into_json().map_err(|e| e.to_string())?;
        Ok(v["rows"].as_array().cloned().unwrap_or_default())
    }

    /// Applies a migration file statement by statement (statements end
    /// with `;` at the end of a line; comments are dropped).
    pub fn migrate(&self, sql: &str) -> Result<usize, String> {
        let mut n = 0;
        let mut stmt = String::new();
        for line in sql.lines() {
            let code = line.split("--").next().unwrap_or_default();
            stmt.push_str(code);
            stmt.push('\n');
            if code.trim_end().ends_with(';') {
                self.query(stmt.trim(), vec![])?;
                stmt.clear();
                n += 1;
            }
        }
        Ok(n)
    }

    pub fn load_job(&self, resolution: &str) -> Result<Option<Job>, String> {
        let rows = self.query(
            "select job from resolution_jobs where resolution = $1",
            vec![json!(resolution)],
        )?;
        rows.first()
            .map(|r| serde_json::from_value(r["job"].clone()).map_err(|e| e.to_string()))
            .transpose()
    }

    /// Writes the job and its queue columns.
    pub fn save_job(&self, job: &Job, cluster: &str) -> Result<(), String> {
        let (status, due, reason, detail) = match &job.state {
            JobState::Waiting { due, .. } => ("waiting", Some(*due), None, Value::Null),
            JobState::Decided {
                decision: Decision::Escalate { why },
            } => {
                let v = serde_json::to_value(why).map_err(|e| e.to_string())?;
                let kind = v["kind"].as_str().map(String::from);
                ("escalated", None, kind, v)
            }
            JobState::Decided { .. } => ("decided", None, None, Value::Null),
        };
        self.query(
            "insert into resolution_jobs (resolution, market, cluster, template_id, template_version, \
             status, due_at, attempts, escalation_reason, escalation_detail, job) \
             values ($1, $2, $3, $4, $5, $6, to_timestamp($7::bigint), $8, $9, $10::jsonb, $11::jsonb) \
             on conflict (resolution) do update set status = excluded.status, due_at = excluded.due_at, \
             attempts = excluded.attempts, escalation_reason = excluded.escalation_reason, \
             escalation_detail = excluded.escalation_detail, job = excluded.job, updated_at = now() \
             where resolution_jobs.status not in ('posted', 'closed')",
            vec![
                json!(job.resolution),
                json!(job.market),
                json!(cluster),
                json!(job.template_id),
                json!(job.template_version),
                json!(status),
                json!(due),
                json!(job.attempts),
                json!(reason),
                json!(detail.to_string()),
                json!(serde_json::to_string(job).map_err(|e| e.to_string())?),
            ],
        )?;
        Ok(())
    }

    pub fn record_evidence(
        &self,
        resolution: &str,
        hash: &str,
        location: &str,
        public: bool,
        bytes: usize,
    ) -> Result<(), String> {
        self.query(
            "insert into evidence_bundles (hash, resolution, storage_location, public, bytes) \
             values ($1, $2, $3, $4, $5) on conflict (hash) do nothing",
            vec![
                json!(hash),
                json!(resolution),
                json!(location),
                json!(public),
                json!(bytes),
            ],
        )?;
        Ok(())
    }

    pub fn mark_posted(&self, resolution: &str, hash: &str, signature: &str) -> Result<(), String> {
        self.query(
            "update resolution_jobs set status = 'posted', evidence_hash = $2, post_signature = $3, \
             due_at = null, updated_at = now() where resolution = $1",
            vec![json!(resolution), json!(hash), json!(signature)],
        )?;
        Ok(())
    }

    /// The record is no longer Registered (posted by another worker or
    /// expired): nothing left to do.
    pub fn mark_closed(&self, resolution: &str) -> Result<(), String> {
        self.query(
            "update resolution_jobs set status = 'closed', due_at = null, updated_at = now() \
             where resolution = $1 and status <> 'posted'",
            vec![json!(resolution)],
        )?;
        Ok(())
    }

    /// Escalated jobs, oldest first (the reviewer queue).
    pub fn escalations(&self) -> Result<Vec<Value>, String> {
        self.query(
            "select j.resolution, j.market, j.template_id, j.template_version, j.escalation_reason, \
             j.escalation_detail, j.assigned_reviewer, j.updated_at, d.reviewer as decided_by \
             from resolution_jobs j left join reviewer_decisions d using (resolution) \
             where j.status = 'escalated' order by j.updated_at",
            vec![],
        )
    }

    /// Records a reviewer's decision on an escalated job.
    pub fn decide(&self, resolution: &str, d: &ManualDecision) -> Result<(), String> {
        let (kind, value) = match d.result {
            PostedResult::Outcome { index } => ("outcome", i64::from(index)),
            PostedResult::Void { reason } => ("void", i64::from(reason)),
        };
        let rows = self.query(
            "insert into reviewer_decisions (resolution, reviewer, decided_at, result_kind, \
             result_value, reasoning, documents) \
             select $1, $2, to_timestamp($3::bigint), $4, $5, $6, $7::jsonb \
             from resolution_jobs where resolution = $1 and status = 'escalated' \
             on conflict (resolution) do nothing returning resolution",
            vec![
                json!(resolution),
                json!(d.reviewer),
                json!(d.decided_at),
                json!(kind),
                json!(value),
                json!(d.reasoning),
                json!(serde_json::to_string(&d.documents).map_err(|e| e.to_string())?),
            ],
        )?;
        if rows.is_empty() {
            return Err(format!(
                "{resolution} is not an escalated job, or already has a decision"
            ));
        }
        Ok(())
    }

    pub fn decision(&self, resolution: &str) -> Result<Option<ManualDecision>, String> {
        let rows = self.query(
            "select reviewer, extract(epoch from decided_at)::bigint as decided_at, result_kind, \
             result_value, reasoning, documents from reviewer_decisions where resolution = $1",
            vec![json!(resolution)],
        )?;
        let Some(r) = rows.first() else {
            return Ok(None);
        };
        let value = r["result_value"].as_i64().ok_or("bad result_value")?;
        let result = match r["result_kind"].as_str() {
            Some("outcome") => PostedResult::Outcome {
                index: u8::try_from(value).map_err(|e| e.to_string())?,
            },
            Some("void") => PostedResult::Void {
                reason: u16::try_from(value).map_err(|e| e.to_string())?,
            },
            _ => return Err("bad result_kind".into()),
        };
        let decided_at = match &r["decided_at"] {
            Value::Number(n) => n.as_i64(),
            Value::String(s) => s.parse().ok(),
            _ => None,
        }
        .ok_or("bad decided_at")?;
        Ok(Some(ManualDecision {
            reviewer: r["reviewer"].as_str().unwrap_or_default().into(),
            decided_at,
            result,
            reasoning: r["reasoning"].as_str().unwrap_or_default().into(),
            documents: serde_json::from_value(r["documents"].clone()).unwrap_or_default(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::Db;

    #[test]
    fn endpoint_from_connection_string() {
        let db = Db::new(
            "postgresql://u:p@ep-x-pooler.c-9.eu-central-1.aws.neon.tech/neondb?sslmode=require",
        )
        .unwrap();
        assert_eq!(
            db.endpoint,
            "https://ep-x-pooler.c-9.eu-central-1.aws.neon.tech/sql"
        );
        assert!(Db::new("nonsense").is_err());
    }
}
