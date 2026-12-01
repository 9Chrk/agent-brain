//! Admission and settlement of provider calls across all connections to the queue.

use crate::{e, new_id, Queue};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::time::{SystemTime, UNIX_EPOCH};
use vk_types::{Usage, VkError, VkResult};

// The longest supported call timeout is 30 minutes. Leave room for cleanup and
// avoid holding the budget permanently if the calling process exits abruptly.
const RESERVATION_TTL_SECS: i64 = 3600;

pub struct BudgetEstimate<'a> {
    pub provider: &'a str,
    pub tokens: u64,
    pub cost: f64,
    pub cloud: bool,
}

#[derive(Default)]
pub struct BudgetUsage {
    pub provider_day_tokens: u64,
    pub provider_month_cost: f64,
    pub cloud_month_cost: f64,
}

pub(super) fn insert_usage_tx(conn: &Connection, usage: &Usage, cloud: bool) -> VkResult<()> {
    conn.execute(
        "INSERT INTO usage(provider,model,input_tokens,output_tokens,cached_tokens,cost,measured,job_id,at,latency_ms,cloud) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            usage.provider,
            usage.model,
            usage.input_tokens as i64,
            usage.output_tokens as i64,
            usage.cached_tokens as i64,
            usage.cost_estimate,
            usage.measured as i64,
            usage.job_id,
            usage.at,
            usage.latency_ms as i64,
            cloud as i64,
        ],
    )
    .map_err(e)?;
    Ok(())
}

pub(super) fn insert_usage(conn: &Connection, usage: &Usage) -> VkResult<()> {
    insert_usage_tx(conn, usage, usage.cost_estimate > 0.0)
}

impl Queue {
    /// Enregistre une entrée d'usage en conservant explicitement le drapeau `cloud`
    /// afin que la dépense mensuelle cloud survive aux renommages/suppressions de fournisseurs.
    pub fn insert_usage_with_cloud(&self, u: &Usage, cloud: bool) -> VkResult<()> {
        insert_usage_tx(&self.c(), u, cloud)
    }

    pub fn reserve_budget<T>(
        &self,
        estimate: BudgetEstimate<'_>,
        day: &str,
        month: &str,
        cloud_providers: &[&str],
        admit: impl FnOnce(BudgetUsage) -> VkResult<T>,
    ) -> VkResult<(String, T)> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
        let mut conn = self.c();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        tx.execute("DELETE FROM usage_reservations WHERE expires_at <= ?1", [now]).map_err(e)?;

        let (active_tokens, active_cost): (u64, f64) = tx
            .query_row(
                "SELECT COALESCE(SUM(tokens), 0), COALESCE(SUM(cost), 0) FROM usage_reservations WHERE provider = ?1",
                [estimate.provider],
                |row| Ok((row.get::<_, i64>(0)? as u64, row.get(1)?)),
            )
            .map_err(e)?;
        let day_tokens = tx
            .query_row(
                "SELECT COALESCE(SUM(input_tokens + output_tokens), 0) FROM usage WHERE provider = ?1 AND substr(at, 1, 10) = ?2",
                params![estimate.provider, day],
                |row| row.get::<_, i64>(0),
            )
            .map_err(e)? as u64;
        let provider_month_cost: f64 = tx
            .query_row(
                "SELECT COALESCE(SUM(cost), 0) FROM usage WHERE provider = ?1 AND substr(at, 1, 7) = ?2",
                params![estimate.provider, month],
                |row| row.get(0),
            )
            .map_err(e)?;
        let mut cloud_month_cost = 0.0;
        if estimate.cloud {
            cloud_month_cost =
                tx.query_row("SELECT COALESCE(SUM(cost), 0) FROM usage_reservations WHERE cloud = 1", [], |row| row.get(0)).map_err(e)?;
            let providers_json = serde_json::to_string(cloud_providers).map_err(|err| VkError::Other(err.to_string()))?;
            cloud_month_cost += tx
                .query_row(
                    "SELECT COALESCE(SUM(cost), 0) FROM usage \
                     WHERE substr(at, 1, 7) = ?1 AND (cloud = 1 OR provider IN (SELECT value FROM json_each(?2)))",
                    params![month, providers_json],
                    |row| row.get::<_, f64>(0),
                )
                .map_err(e)?;
        }

        let decision = admit(BudgetUsage {
            provider_day_tokens: day_tokens.saturating_add(active_tokens),
            provider_month_cost: provider_month_cost + active_cost,
            cloud_month_cost,
        })?;
        let id = new_id(estimate.provider);
        tx.execute(
            "INSERT INTO usage_reservations(id,provider,cloud,tokens,cost,expires_at) VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                id,
                estimate.provider,
                estimate.cloud,
                estimate.tokens.min(i64::MAX as u64) as i64,
                estimate.cost,
                now + RESERVATION_TTL_SECS
            ],
        )
        .map_err(e)?;
        tx.commit().map_err(e)?;
        Ok((id, decision))
    }

    pub fn settle_budget(&self, id: &str, usage: Option<&Usage>) -> VkResult<()> {
        self.settle_budget_inner(id, usage, None)
    }

    pub fn settle_budget_with_cloud(&self, id: &str, usage: Option<&Usage>, cloud: bool) -> VkResult<()> {
        self.settle_budget_inner(id, usage, Some(cloud))
    }

    fn settle_budget_inner(&self, id: &str, usage: Option<&Usage>, cloud_override: Option<bool>) -> VkResult<()> {
        let mut conn = self.c();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let res_cloud: Option<bool> = tx
            .query_row("SELECT cloud FROM usage_reservations WHERE id = ?1", [id], |row| Ok(row.get::<_, i64>(0)? != 0))
            .optional()
            .map_err(e)?;
        tx.execute("DELETE FROM usage_reservations WHERE id = ?1", [id]).map_err(e)?;
        if let Some(usage) = usage {
            let cloud = cloud_override.or(res_cloud).unwrap_or(usage.cost_estimate > 0.0);
            insert_usage_tx(&tx, usage, cloud)?;
            if let Some(ref jid) = usage.job_id {
                let job_exists: bool =
                    tx.query_row("SELECT EXISTS(SELECT 1 FROM jobs WHERE id = ?1)", [jid], |row| row.get(0)).map_err(e)?;
                if job_exists {
                    let prev: Option<Vec<u8>> = tx
                        .query_row("SELECT value FROM artifacts WHERE job_id = ?1 AND key = 'usage'", [jid], |row| row.get(0))
                        .optional()
                        .map_err(e)?;
                    let mut all: Vec<Usage> = match prev {
                        Some(bytes) => serde_json::from_slice(&bytes).map_err(|err| VkError::Other(err.to_string()))?,
                        None => Vec::new(),
                    };
                    all.push(usage.clone());
                    let encoded = serde_json::to_vec(&all).map_err(|err| VkError::Other(err.to_string()))?;
                    tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,'usage',?2)", params![jid, encoded])
                        .map_err(e)?;
                }
            }
        }
        tx.commit().map_err(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use vk_types::{JobKind, SourceKind, SourceRef, VkError};

    #[test]
    fn concurrent_connections_share_reservations_and_settled_usage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.db");
        let left = Queue::open(&path).unwrap();
        let right = Queue::open(&path).unwrap();
        let barrier = Barrier::new(2);
        let reserve = |queue: &Queue| {
            queue.reserve_budget(
                BudgetEstimate { provider: "api", tokens: 70, cost: 0.7, cloud: true },
                "2026-11-29",
                "2026-11",
                &["api"],
                |usage| {
                    if usage.provider_day_tokens + 70 > 100 || usage.cloud_month_cost + 0.7 > 1.0 {
                        Err(VkError::Budget("budget reached".into()))
                    } else {
                        Ok(())
                    }
                },
            )
        };

        let (a, b) = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                reserve(&left)
            });
            barrier.wait();
            let b = reserve(&right);
            (a.join().unwrap(), b)
        });
        let reservation = match (a, b) {
            (Ok((id, ())), Err(VkError::Budget(_))) | (Err(VkError::Budget(_)), Ok((id, ()))) => id,
            other => panic!("unexpected reservation results: {other:?}"),
        };
        let usage = Usage {
            provider: "api".into(),
            model: "test".into(),
            input_tokens: 55,
            output_tokens: 5,
            cached_tokens: 0,
            cost_estimate: 0.6,
            measured: true,
            job_id: None,
            at: "2026-11-29T01:00:00+00:00".into(),
            latency_ms: 10,
        };
        left.settle_budget(&reservation, Some(&usage)).unwrap();
        assert!(matches!(reserve(&right), Err(VkError::Budget(_))));
    }

    #[test]
    fn cloud_spend_persists_after_provider_removed_and_updates_job_artifact() {
        let q = Queue::open_in_memory().unwrap();
        let (job, _) = q
            .enqueue(
                JobKind::Ingest,
                SourceRef { origin: SourceKind::Drop, path: None, name: "a.md".into(), sha256: "s1".into() },
                "default",
                Some("main"),
                0,
                10,
            )
            .unwrap();

        // Reserve & settle cloud spend on provider A with job_id
        let (res_id, ()) = q
            .reserve_budget(
                BudgetEstimate { provider: "provider_a", tokens: 50, cost: 0.8, cloud: true },
                "2026-11-29",
                "2026-11",
                &["provider_a"],
                |_| Ok(()),
            )
            .unwrap();
        let usage = Usage {
            provider: "provider_a".into(),
            model: "m1".into(),
            input_tokens: 40,
            output_tokens: 10,
            cached_tokens: 0,
            cost_estimate: 0.8,
            measured: true,
            job_id: Some(job.id.clone()),
            at: "2026-11-29T10:00:00+00:00".into(),
            latency_ms: 15,
        };
        q.settle_budget(&res_id, Some(&usage)).unwrap();

        // Job usage artifact was atomically written by settle_budget
        let artifact: Vec<Usage> = q.get_json(&job.id, "usage").unwrap().unwrap();
        assert_eq!(artifact.len(), 1);
        assert_eq!(artifact[0].provider, "provider_a");
        assert!((artifact[0].cost_estimate - 0.8).abs() < 1e-9);

        // Now provider_a is removed from cloud_providers; only provider_b remains.
        // provider_a's spend MUST still count toward cloud_month_cost!
        let mut observed_cloud = 0.0;
        let err = q.reserve_budget(
            BudgetEstimate { provider: "provider_b", tokens: 50, cost: 0.5, cloud: true },
            "2026-11-29",
            "2026-11",
            &["provider_b"],
            |u| {
                observed_cloud = u.cloud_month_cost;
                if u.cloud_month_cost + 0.5 > 1.0 {
                    Err(VkError::Budget("cloud cap exceeded".into()))
                } else {
                    Ok(())
                }
            },
        );
        assert!(matches!(err, Err(VkError::Budget(_))));
        assert!((observed_cloud - 0.8).abs() < 1e-9);
    }
}
