// Copyright (C) 2026 Money Machine contributors.
// Licensed under LGPL-3.0-only.
//! Quiescent native state for the deterministic futures L1 simulation host.
//! Cache, clocks, strategies and fill-model state are owned by the host; this
//! transfer must never be used as broker reconciliation or as a live order.
use super::*;
use nautilus_model::data::OrderBookDeltas;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchingCheckpoint {
    instrument: InstrumentAny,
    raw_id: u32,
    oms_type: OmsType,
    account_type: AccountType,
    config: OrderMatchingEngineConfig,
    core: OrderMatchingCore,
    book: OrderBookDeltas,
    book_update_count: u64,
    market_status: MarketStatus,
    target_bid: Option<Price>,
    target_ask: Option<Price>,
    target_last: Option<Price>,
    fill_at_market: bool,
    account_ids: IndexMap<TraderId, AccountId>,
    pending_fills: IndexMap<TradeId, PendingFill>,
    post_match_order_ids: IndexSet<ClientOrderId>,
    ids: [usize; 3],
    last_trade_size: Option<Quantity>,
    l1_trade_size: Option<QuantityRaw>,
    trade_consumption: QuantityRaw,
    prev_bid_price_raw: PriceRaw,
    prev_ask_price_raw: PriceRaw,
    tob_initialized: bool,
    last_quote_bid: Option<Price>,
    last_quote_ask: Option<Price>,
    bid_touch: TouchObservation,
    ask_touch: TouchObservation,
    trailing_reopen_prices: ReopenPrices,
    precision_mismatch_streak: u32,
    expiration_processed: bool,
}

impl OrderMatchingEngine {
    fn checkpoint_supported(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(self.instrument, InstrumentAny::FuturesContract(_))
                && self.book_type == BookType::L1_MBP
                && !self.config.bar_execution
                && !self.config.trade_execution
                && !self.config.queue_position
                && !self.config.liquidity_consumption
                && !self.config.use_random_ids,
            "SIMULATION_CHECKPOINT_MATCHING_MODE_UNSUPPORTED"
        );
        anyhow::ensure!(
            self.last_bar_bid.is_none()
                && self.last_bar_ask.is_none()
                && self.execution_bar_types.is_empty()
                && self.execution_bar_deltas.is_empty()
                && self.bid_consumption.is_empty()
                && self.ask_consumption.is_empty()
                && self.queue_pending.is_empty()
                && self.queue_ahead_orders.is_empty()
                && self.queue_ahead_total.is_empty()
                && self.queue_excess.is_empty()
                && self.instrument_close.is_none()
                && self.pending_resolution.is_none()
                && !self.option_settlement_failed
                && self.option_settlement_warning.is_none()
                && !self.queue_snapshot_in_progress,
            "SIMULATION_CHECKPOINT_UNSUPPORTED_MATCHING_STATE"
        );
        Ok(())
    }

    /// Export the private L1 matching state without re-emitting order events.
    ///
    /// # Errors
    /// Rejects modes/state not covered by this local futures checkpoint contract.
    pub fn checkpoint(&self) -> anyhow::Result<MatchingCheckpoint> {
        self.checkpoint_supported()?;
        Ok(MatchingCheckpoint {
            instrument: self.instrument.clone(),
            raw_id: self.raw_id,
            oms_type: self.oms_type,
            account_type: self.account_type,
            config: self.config.clone(),
            core: self.core.clone(),
            book: self.book.to_deltas(self.book.ts_last, self.book.ts_last),
            book_update_count: self.book.update_count,
            market_status: self.market_status,
            target_bid: self.target_bid,
            target_ask: self.target_ask,
            target_last: self.target_last,
            fill_at_market: self.fill_at_market,
            account_ids: self.account_ids.clone(),
            pending_fills: self.pending_fills.clone(),
            post_match_order_ids: self.post_match_order_ids.clone(),
            ids: self.ids_generator.checkpoint_counts(),
            last_trade_size: self.last_trade_size,
            l1_trade_size: self.l1_trade_size,
            trade_consumption: self.trade_consumption,
            prev_bid_price_raw: self.prev_bid_price_raw,
            prev_ask_price_raw: self.prev_ask_price_raw,
            tob_initialized: self.tob_initialized,
            last_quote_bid: self.last_quote_bid,
            last_quote_ask: self.last_quote_ask,
            bid_touch: self.bid_touch.clone(),
            ask_touch: self.ask_touch.clone(),
            trailing_reopen_prices: self.trailing_reopen_prices.clone(),
            precision_mismatch_streak: self.precision_mismatch_streak,
            expiration_processed: self.expiration_processed,
        })
    }

    /// Restore a checkpoint into an equivalently configured fresh matching engine.
    /// No accepts, fills, cancels or cache writes are generated by restoration.
    ///
    /// # Errors
    /// Rejects mismatched bindings and malformed book data before changing state.
    pub fn restore_checkpoint(&mut self, state: MatchingCheckpoint) -> anyhow::Result<()> {
        self.checkpoint_supported()?;
        anyhow::ensure!(
            self.instrument == state.instrument
                && self.raw_id == state.raw_id
                && self.oms_type == state.oms_type
                && self.account_type == state.account_type
                && self.config == state.config
                && state.core.instrument_id == self.instrument.id()
                && state.core.price_increment == self.instrument.price_increment()
                && state.book.instrument_id == self.instrument.id(),
            "SIMULATION_CHECKPOINT_MATCHING_BINDING_MISMATCH"
        );
        let mut book = OrderBook::new(self.instrument.id(), self.book_type);
        book.apply_deltas(&state.book)?;
        book.update_count = state.book_update_count;
        self.core = state.core;
        self.book = book;
        self.market_status = state.market_status;
        self.target_bid = state.target_bid;
        self.target_ask = state.target_ask;
        self.target_last = state.target_last;
        self.fill_at_market = state.fill_at_market;
        self.account_ids = state.account_ids;
        self.pending_fills = state.pending_fills;
        self.post_match_order_ids = state.post_match_order_ids;
        self.ids_generator.restore_checkpoint_counts(state.ids);
        self.last_trade_size = state.last_trade_size;
        self.l1_trade_size = state.l1_trade_size;
        self.trade_consumption = state.trade_consumption;
        self.prev_bid_price_raw = state.prev_bid_price_raw;
        self.prev_ask_price_raw = state.prev_ask_price_raw;
        self.tob_initialized = state.tob_initialized;
        self.last_quote_bid = state.last_quote_bid;
        self.last_quote_ask = state.last_quote_ask;
        self.bid_touch = state.bid_touch;
        self.ask_touch = state.ask_touch;
        self.trailing_reopen_prices = state.trailing_reopen_prices;
        self.precision_mismatch_streak = state.precision_mismatch_streak;
        self.expiration_processed = state.expiration_processed;
        Ok(())
    }
}
