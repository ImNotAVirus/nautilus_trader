//! Exact source-owned cache eviction at a quiescent, committed market cut.
use super::*;
use nautilus_model::identifiers::StrategyId;

impl BacktestEngine {
    pub fn compact_source_history(
        &mut self,
        references: &BTreeSet<ClientOrderId>,
        sources: &BTreeSet<StrategyId>,
    ) -> anyhow::Result<(usize, usize, usize)> {
        // The same native rules preserve active inventory, linked parents and
        // contingent orders. Never substitute a time-based purge of all caches.
        self.require_cache_boundary()?;
        let cache = self.kernel.cache.borrow();
        let keep = retained_cache_orders(&cache, references);
        let orders = cache
            .orders_closed(None, None, None, None, None)
            .into_iter()
            .filter(|order| {
                sources.contains(&order.strategy_id()) && !keep.contains(&order.client_order_id())
            })
            .map(|order| order.client_order_id())
            .collect();
        let positions: Vec<_> = cache
            .positions_closed(None, None, None, None, None)
            .into_iter()
            .filter(|position| sources.contains(&position.strategy_id))
            .map(|position| position.id)
            .collect();
        drop(cache);
        let mut cache = self.kernel.cache.borrow_mut();
        let (orders, lists) = cache.purge_closed_order_set(&orders);
        let count = positions.len();
        for id in positions {
            cache.purge_position(id, false)?;
        }
        Ok((orders, lists, count))
    }
}
