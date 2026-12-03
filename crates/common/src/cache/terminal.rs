//! Local 0.62 integration: a real late fill changes economics, not the
//! exchange's already-confirmed cancellation/expiration of the remainder.
use nautilus_model::{
    events::OrderEventAny,
    orders::{Order, OrderAny},
};

pub fn has_final_order_report(order: &OrderAny) -> bool {
    order.events().into_iter().any(|event| {
        matches!(
            event,
            OrderEventAny::Canceled(_) | OrderEventAny::Expired(_)
        )
    })
}

/// Preserve every native event and quantity. Do not synthesize another cancel
/// merely because Nautilus derives PARTIALLY_FILLED from a late execution.
pub fn is_terminal_order(order: &OrderAny) -> bool {
    order.is_closed() || has_final_order_report(order)
}
