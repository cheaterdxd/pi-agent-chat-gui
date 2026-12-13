//! Serialized in-flight accounting shared across both mailboxes, deferred events and writers.
//! These limits bound retained records, not parsed JSON overhead or process RSS.
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

#[derive(Clone, Default)]
pub(crate) struct TransportBudget(Arc<Mutex<Usage>>);
#[derive(Default)]
struct Usage {
    bytes: [usize; 2],
    records: [usize; 2],
}
#[derive(Clone, Default)]
pub(super) struct ConnectionBudget {
    global: TransportBudget,
    local: Arc<Mutex<Usage>>,
}
pub(super) struct Charge {
    budget: ConnectionBudget,
    lane: usize,
    bytes: usize,
}
pub(super) struct Charged<T> {
    pub value: T,
    pub charge: Option<Charge>,
    pub received_at: Instant,
}
impl TransportBudget {
    #[cfg(test)]
    pub(crate) fn usage(&self) -> ([usize; 2], [usize; 2]) {
        let usage = self.0.lock().unwrap();
        (usage.bytes, usage.records)
    }
    pub(super) fn connection(&self) -> ConnectionBudget {
        ConnectionBudget {
            global: self.clone(),
            local: Arc::default(),
        }
    }
}
impl ConnectionBudget {
    fn reserve(&self, lane: usize, bytes: usize) -> Result<Charge, String> {
        let mut global = self.global.0.lock().unwrap();
        let mut local = self.local.lock().unwrap();
        let local_bytes = [16 * 1024 * 1024, 8 * 1024 * 1024][lane];
        let global_bytes = [32 * 1024 * 1024, 16 * 1024 * 1024][lane];
        let local_records = [2048, 64][lane];
        let global_records = [4096, 128][lane];
        if local.bytes[lane].saturating_add(bytes) > local_bytes
            || local.records[lane] >= local_records
            || global.bytes[lane].saturating_add(bytes) > global_bytes
            || global.records[lane] >= global_records
        {
            return Err(if lane == 0 {
                "RPC output exceeded the shared transport budget (16 MiB / 2048 records per connection, 32 MiB / 4096 records app-wide). Connection stopped; completion is unconfirmed. Reopen the PI conversation for authoritative history."
            } else {
                "PI input budget is full (8 MiB per connection, 16 MiB app-wide). Nothing was sent; your draft is preserved."
            }.into());
        }
        global.bytes[lane] += bytes;
        global.records[lane] += 1;
        local.bytes[lane] += bytes;
        local.records[lane] += 1;
        Ok(Charge {
            budget: self.clone(),
            lane,
            bytes,
        })
    }
    pub fn inbound<T>(&self, value: T, bytes: usize) -> Result<Charged<T>, String> {
        Ok(Charged {
            value,
            charge: Some(self.reserve(0, bytes)?),
            received_at: Instant::now(),
        })
    }
    pub fn outbound<T>(&self, value: T, bytes: usize) -> Result<Charged<T>, String> {
        Ok(Charged {
            value,
            charge: Some(self.reserve(1, bytes)?),
            received_at: Instant::now(),
        })
    }
}
impl Drop for Charge {
    fn drop(&mut self) {
        let mut global = self.budget.global.0.lock().unwrap();
        let mut local = self.budget.local.lock().unwrap();
        global.bytes[self.lane] -= self.bytes;
        global.records[self.lane] -= 1;
        local.bytes[self.lane] -= self.bytes;
        local.records[self.lane] -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transferred_records_remain_charged_and_release_on_every_drop() {
        let global = TransportBudget::default();
        let a = global.connection();
        let b = global.connection();
        let c = global.connection();
        let a1 = a.inbound(1, 16 * 1024 * 1024).unwrap();
        assert!(a.inbound(2, 1).is_err());
        let b1 = b.inbound(3, 16 * 1024 * 1024).unwrap();
        assert!(c.inbound(4, 1).is_err());
        let moved = a1;
        assert!(a.inbound(5, 1).is_err());
        drop(moved);
        assert!(a.inbound(6, 1).is_ok());
        drop(b1);
        assert_eq!(global.0.lock().unwrap().bytes, [0, 0]);
        let first = a.outbound((), 8 * 1024 * 1024).unwrap();
        assert!(a.outbound((), 1).is_err());
        let second = b.outbound((), 8 * 1024 * 1024).unwrap();
        assert!(c.outbound((), 1).is_err());
        drop((first, second));
        assert_eq!(global.0.lock().unwrap().records, [0, 0]);
    }
}
