// Copyright (C) 2026 Money Machine contributors; LGPL-3.0-only.
//! Ownership of process signals and thread-local node state.

use std::{cell::Cell, rc::Rc, sync::Mutex};

use super::NodeRunMode;

#[derive(Default)]
struct ProcessNodes {
    owned: bool,
    hosted: usize,
}

static PROCESS_NODES: Mutex<ProcessNodes> = Mutex::new(ProcessNodes {
    owned: false,
    hosted: 0,
});

thread_local! {
    static THREAD_HAS_HOSTED_NODE: Cell<bool> = const { Cell::new(false) };
}

#[derive(Debug)]
pub(crate) struct ProcessOwner {
    pub(crate) mode: NodeRunMode,
}

impl ProcessOwner {
    pub(crate) fn acquire(mode: NodeRunMode) -> anyhow::Result<Rc<Self>> {
        let mut nodes = PROCESS_NODES.lock().expect("live node ownership lock");
        match mode {
            NodeRunMode::Owned => {
                anyhow::ensure!(
                    !nodes.owned && nodes.hosted == 0,
                    "A LiveNode already exists or is being built in this process. Drop it before building another LiveNode"
                );
                nodes.owned = true;
            }
            NodeRunMode::Hosted => {
                anyhow::ensure!(!nodes.owned, "LIVE_NODE_PROCESS_OWNED");
                anyhow::ensure!(
                    !THREAD_HAS_HOSTED_NODE.with(Cell::get),
                    "LIVE_NODE_HOSTED_THREAD_OWNED"
                );
                THREAD_HAS_HOSTED_NODE.with(|owned| owned.set(true));
                nodes.hosted += 1;
            }
        }
        Ok(Rc::new(Self { mode }))
    }
}

impl Drop for ProcessOwner {
    fn drop(&mut self) {
        let mut nodes = PROCESS_NODES.lock().expect("live node ownership lock");
        match self.mode {
            NodeRunMode::Owned => nodes.owned = false,
            NodeRunMode::Hosted => {
                THREAD_HAS_HOSTED_NODE.with(|owned| owned.set(false));
                nodes.hosted -= 1;
            }
        }
    }
}
