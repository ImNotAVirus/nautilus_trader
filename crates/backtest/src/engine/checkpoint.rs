// Copyright (C) 2026 Money Machine contributors; LGPL-3.0-only.
//! Checkpoint of an isolated ongoing theoretical simulation, never broker state.
use super::*;
use crate::exchange::checkpoint::ExchangeCheckpoint;
use nautilus_model::{
    accounts::AccountAny,
    data::{QuoteTick, TradeTick},
    enums::OmsType,
    identifiers::{ClientId, ClientOrderId, PositionId},
    orders::{Order, OrderAny},
    position::Position,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
mod compaction;
mod retention;
use retention::retained_cache_orders;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationCheckpoint {
    timestamp: UnixNanos,
    venues: IndexMap<Venue, ExchangeCheckpoint>,
    accounts: Vec<AccountAny>,
    positions: Vec<(Position, OmsType)>,
    orders: Vec<(OrderAny, Option<PositionId>, Option<ClientId>)>,
    quotes: Vec<QuoteTick>,
    trades: Vec<TradeTick>,
    has_book_processed: AHashSet<InstrumentId>,
}

impl BacktestEngine {
    fn require_cache_boundary(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (self.iteration > 0 || self.restored_simulation.is_some())
                && self.data_len == 0
                && !self.force_stop
                && self.funding_error.is_none()
                && self.liquidation_error.is_none()
                && data_cmd_queue_is_empty()
                && trading_cmd_queue_is_empty()
                && self
                    .exec_clients
                    .iter()
                    .all(BacktestExecutionClient::queued_events_are_empty)
                && actor::callback_failure().is_none(),
            "SIMULATION_CHECKPOINT_NOT_QUIESCENT"
        );
        Ok(())
    }
    /// Save quiescent native state. Retain active orders/positions and the
    /// caller's outstanding lifecycle references, not all closed trade history.
    ///
    /// # Errors
    /// Rejects pending input, stopped/unstarted simulations and unsupported venues.
    pub fn checkpoint_simulation(
        &self,
        references: &BTreeSet<ClientOrderId>,
    ) -> anyhow::Result<SimulationCheckpoint> {
        self.require_cache_boundary()?;
        let venues = self
            .venues
            .iter()
            .map(|(id, venue)| venue.borrow().checkpoint().map(|state| (*id, state)))
            .collect::<anyhow::Result<_>>()?;
        let cache = self.kernel.cache.borrow();
        let positions: Vec<_> = cache
            .positions_open(None, None, None, None, None)
            .into_iter()
            .map(|position| {
                cache
                    .oms_type(&position.id)
                    .map(|oms| (position.cloned(), oms))
                    .ok_or_else(|| anyhow::anyhow!("SIMULATION_CHECKPOINT_POSITION_OMS_MISSING"))
            })
            .collect::<anyhow::Result<_>>()?;
        let retain = retained_cache_orders(&cache, references);
        let orders = retain
            .into_iter()
            .filter_map(|id| {
                cache.order(&id).map(|order| {
                    (
                        order.cloned(),
                        cache.position_id(&id).copied(),
                        cache.client_id(&id).copied(),
                    )
                })
            })
            .collect();
        let instruments: BTreeSet<_> = cache.instrument_ids(None).into_iter().copied().collect();
        Ok(SimulationCheckpoint {
            // Restoration has already populated the cache and exchanges.
            // Before the first new run, last_ns has not advanced: retain the
            // actual restored market cut rather than exporting time zero.
            timestamp: if self.iteration == 0 {
                self.restored_simulation
                    .expect("validated restored simulation")
            } else {
                self.last_ns
            },
            venues,
            accounts: cache.accounts_all_owned(),
            positions,
            orders,
            quotes: instruments
                .iter()
                .filter_map(|id| cache.quote(id).copied())
                .collect(),
            trades: instruments
                .iter()
                .filter_map(|id| cache.trade(id).copied())
                .collect(),
            has_book_processed: self.has_book_processed.clone(),
        })
    }

    /// Restore only into a fresh equivalently configured isolated simulation.
    /// The caller must drop this instance if restoration returns an error.
    ///
    /// # Errors
    /// Rejects existing activity, different venue bindings and invalid cache state.
    pub fn restore_simulation(&mut self, state: SimulationCheckpoint) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.iteration == 0
                && self.data_len == 0
                && self.restored_simulation.is_none()
                && self.venues.keys().eq(state.venues.keys()),
            "SIMULATION_CHECKPOINT_RESTORE_BINDING"
        );
        {
            let mut cache = self.kernel.cache.borrow_mut();
            anyhow::ensure!(
                cache.orders(None, None, None, None, None).is_empty()
                    && cache.positions(None, None, None, None, None).is_empty()
                    && cache.accounts_all_owned().is_empty(),
                "SIMULATION_CHECKPOINT_CACHE_NOT_EMPTY"
            );
            for account in state.accounts {
                cache.add_account(account)?;
            }
            for (order, position, client) in state.orders {
                cache.add_order(order, position, client, false)?;
            }
            for (position, oms) in state.positions {
                cache.add_position(&position, oms)?;
            }
            for quote in state.quotes {
                cache.add_quote(quote)?;
            }
            for trade in state.trades {
                cache.add_trade(trade)?;
            }
        }
        for (id, venue) in state.venues {
            self.venues
                .get(&id)
                .expect("validated venue")
                .borrow_mut()
                .restore_checkpoint(venue)?;
        }
        self.has_book_processed = state.has_book_processed;
        self.restored_simulation = Some(state.timestamp);
        // Restore component time without advancing timers or dispatching events.
        Self::set_all_clocks_time(&self.collect_all_clocks(), state.timestamp);
        Ok(())
    }
}
