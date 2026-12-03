// Copyright (C) 2026 Money Machine contributors; LGPL-3.0-only.
//! Receipts for native order events synchronously applied by a hosted runtime.

use std::{cell::RefCell, rc::Rc};

use indexmap::IndexSet;
use nautilus_common::cache::Cache;
use nautilus_model::identifiers::ClientOrderId;

use crate::execution::manager::ExecutionManager;

/// Records native acknowledgements without dispatching the event a second time.
#[derive(Clone, Debug)]
pub struct HostedOrderReceipts {
    cache: Rc<RefCell<Cache>>,
    pending: Rc<RefCell<IndexSet<ClientOrderId>>>,
}

impl HostedOrderReceipts {
    pub(super) fn new(cache: Rc<RefCell<Cache>>) -> Self {
        Self {
            cache,
            pending: Rc::new(RefCell::new(IndexSet::new())),
        }
    }

    /// Records a submission acknowledgement only if it exists in the node's native cache.
    pub fn record_applied_order(&self, id: ClientOrderId) {
        let cache = self.cache.borrow();
        if let Some(order) = cache.order_ref(&id)
            && !ExecutionManager::submission_is_unacknowledged(&order)
        {
            self.pending.borrow_mut().insert(id);
        }
    }

    pub(super) fn flush(&self, manager: &mut ExecutionManager) {
        for id in self.pending.borrow_mut().drain(..) {
            manager.confirm_hosted_submission(&id);
        }
    }
}
