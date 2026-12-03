// Copyright (C) 2026 Money Machine contributors; LGPL-3.0-only.
//! Private venue state transfer, only between equivalent quiescent simulations.
use super::*;
use nautilus_execution::matching_engine::checkpoint::MatchingCheckpoint;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeCheckpoint {
    venue: Venue,
    last_raw_id: u32,
    matching: IndexMap<InstrumentId, MatchingCheckpoint>,
}

impl SimulatedExchange {
    fn checkpoint_supported(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.message_queue.is_empty()
                && self.inflight_queue.is_empty()
                && self.inflight_counter.is_empty(),
            "SIMULATION_CHECKPOINT_COMMANDS_PENDING"
        );
        anyhow::ensure!(
            self.frozen_account
                && self.latency_model.is_none()
                && self.modules.is_empty()
                && self.pending_funding_rates.is_empty()
                && self.funding_settlements.is_empty()
                && self.settlement_prices.is_empty()
                && !self.liquidation_enabled,
            "SIMULATION_CHECKPOINT_VENUE_MODE_UNSUPPORTED"
        );
        Ok(())
    }
    /// Export this venue without any command or event dispatch.
    ///
    /// # Errors
    /// Rejects pending work and simulation modes outside the checkpoint contract.
    pub fn checkpoint(&self) -> anyhow::Result<ExchangeCheckpoint> {
        self.checkpoint_supported()?;
        Ok(ExchangeCheckpoint {
            venue: self.id,
            last_raw_id: self.last_raw_id,
            matching: self
                .matching_engines
                .iter()
                .map(|(id, engine)| engine.checkpoint().map(|state| (*id, state)))
                .collect::<anyhow::Result<_>>()?,
        })
    }
    /// Restore into a fresh equivalent venue. The host restores the shared cache
    /// separately before allowing any new market data to enter the simulation.
    ///
    /// # Errors
    /// Rejects different venue/instrument bindings or unsupported pending work.
    pub fn restore_checkpoint(&mut self, state: ExchangeCheckpoint) -> anyhow::Result<()> {
        self.checkpoint_supported()?;
        anyhow::ensure!(
            self.id == state.venue
                && self.last_raw_id == state.last_raw_id
                && self.matching_engines.len() == state.matching.len()
                && self.matching_engines.keys().eq(state.matching.keys()),
            "SIMULATION_CHECKPOINT_VENUE_BINDING_MISMATCH"
        );
        for (id, matching) in state.matching {
            self.matching_engines
                .get_mut(&id)
                .expect("validated instrument")
                .restore_checkpoint(matching)?;
        }
        Ok(())
    }
}
