use super::*;

pub(super) fn retained_cache_orders(
    cache: &nautilus_common::cache::Cache,
    references: &BTreeSet<ClientOrderId>,
) -> BTreeSet<ClientOrderId> {
    let mut keep = references.clone();
    keep.extend(
        cache
            .orders_open(None, None, None, None, None)
            .into_iter()
            .map(|order| order.client_order_id()),
    );
    for position in cache.positions_open(None, None, None, None, None) {
        keep.extend(position.client_order_ids());
    }
    loop {
        let before = keep.len();
        let ids: Vec<_> = keep.iter().copied().collect();
        for id in ids {
            if let Some(order) = cache.order(&id) {
                keep.extend(order.linked_order_ids().into_iter().flatten().copied());
                keep.extend(order.parent_order_id());
            }
        }
        if keep.len() == before {
            break;
        }
    }
    keep
}
