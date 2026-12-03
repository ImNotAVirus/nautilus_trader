//! Scalar order reads for actors that do not need an owned order snapshot.
use super::CacheApi;
use nautilus_model::{enums::OrderStatus, identifiers::ClientOrderId, orders::Order};

impl CacheApi<'_> {
    /// Returns the current order status, or `None` when the order is absent.
    /// No order snapshot or event history is copied, and no borrow escapes.
    ///
    /// # Panics
    ///
    /// Panics if the cache or the selected order is already mutably borrowed.
    #[must_use]
    pub fn order_status(&self, client_order_id: &ClientOrderId) -> Option<OrderStatus> {
        let cache = self.cache();
        cache.order_ref(client_order_id).map(|order| order.status())
    }
}
