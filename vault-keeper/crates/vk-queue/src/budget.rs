//! Admission and settlement of provider calls across all connections to the queue.

use crate::{e, new_id, Queue};
use rusqlite::{params, Connection, TransactionBehavior};
use std::time::{SystemTime, UNIX_EPOCH};
use vk_types::{Usage, VkResult};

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

pub(super) fn insert_usage(conn: &Connection, usage: &Usage) -> VkResult<()> {
    conn.execute(
        "INSERT INTO usage(provider,model,input_tokens,output_tokens,cached_tokens,cost,measured,job_id,at,latency_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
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
        ],
    )
    .map_err(e)?;
    Ok(())
}

impl Queue {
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
        let mut monthly_cost =
            tx.prepare_cached("SELECT COALESCE(SUM(cost), 0) FROM usage WHERE provider = ?1 AND substr(at, 1, 7) = ?2").map_err(e)?;
        let provider_month_cost: f64 = monthly_cost.query_row(params![estimate.provider, month], |row| row.get(0)).map_err(e)?;
        let mut cloud_month_cost = 0.0;
        if estimate.cloud {
            cloud_month_cost =
                tx.query_row("SELECT COALESCE(SUM(cost), 0) FROM usage_reservations WHERE cloud = 1", [], |row| row.get(0)).map_err(e)?;
            for provider in cloud_providers {
                cloud_month_cost += monthly_cost.query_row(params![provider, month], |row| row.get::<_, f64>(0)).map_err(e)?;
            }
        }
        drop(monthly_cost);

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
        let mut conn = self.c();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        tx.execute("DELETE FROM usage_reservations WHERE id = ?1", [id]).map_err(e)?;
        if let Some(usage) = usage {
            insert_usage(&tx, usage)?;
        }
        tx.commit().map_err(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use vk_types::VkError;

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
}
