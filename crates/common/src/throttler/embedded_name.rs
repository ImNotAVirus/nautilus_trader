use std::cell::RefCell;

use ustr::Ustr;

#[derive(Default)]
struct Slots {
    free: Vec<(usize, Ustr)>,
    next: usize,
}

thread_local! {
    static SLOTS: RefCell<Slots> = RefCell::new(Slots::default());
}

/// An embedded throttler's private namespace. The name space grows only with
/// the peak number of simultaneous throttlers, not with restored simulations.
#[derive(Debug)]
pub(super) struct EmbeddedName {
    index: usize,
    pub(super) actor_id: Ustr,
}

impl EmbeddedName {
    pub(super) fn acquire() -> Self {
        SLOTS.with_borrow_mut(|slots| {
            let (index, actor_id) = slots.free.pop().unwrap_or_else(|| {
                let index = slots.next;
                slots.next += 1;
                (
                    index,
                    Ustr::from(&format!("NAUTILUS_EMBEDDED_THROTTLER_{index}")),
                )
            });
            Self { index, actor_id }
        })
    }
}

impl Drop for EmbeddedName {
    fn drop(&mut self) {
        // On thread shutdown there is no subsequent acquisition to service.
        let _ = SLOTS.try_with(|slots| slots.borrow_mut().free.push((self.index, self.actor_id)));
    }
}
