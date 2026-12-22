//! CPU, memory and network use for the widget on the terminal's idle screen. Read only.

use std::{sync::Mutex, time::Instant};

use serde::Serialize;
use windows_sys::Win32::{
    Foundation::FILETIME,
    NetworkManagement::{
        IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2},
        Ndis::IfOperStatusUp,
    },
    System::{
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

/// Counters that only grow, except the memory figures.
#[derive(Debug, Clone, Default)]
struct Sample {
    idle: u64,
    /// Kernel and user time together; the kernel's includes the idle time.
    busy: u64,
    received: u64,
    sent: u64,
    used: u64,
    total: u64,
    adapter: String,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Usage {
    cpu: u8,
    used: u64,
    total: u64,
    adapter: String,
    /// Bytes a second.
    down: u64,
    up: u64,
    /// Bytes since the first reading.
    received: u64,
    sent: u64,
}

fn between(first: &Sample, last: &Sample, now: &Sample, seconds: f64) -> Usage {
    let spent = now.busy.saturating_sub(last.busy);
    let idle = now.idle.saturating_sub(last.idle).min(spent);
    // An adapter that comes or goes makes the sum jump down; that is not traffic.
    let rate = |new: u64, old: u64| if seconds > 0.0 { (new.saturating_sub(old) as f64 / seconds) as u64 } else { 0 };
    Usage {
        cpu: if spent == 0 { 0 } else { ((spent - idle) * 100 / spent) as u8 },
        used: now.used,
        total: now.total,
        adapter: now.adapter.clone(),
        down: rate(now.received, last.received),
        up: rate(now.sent, last.sent),
        received: now.received.saturating_sub(first.received),
        sent: now.sent.saturating_sub(first.sent),
    }
}

fn ticks(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

/// Adds up the real adapters that are connected; the filters on top of them count the
/// same bytes again.
fn network(sample: &mut Sample) {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: on success the table holds `NumEntries` rows and is freed once, below.
    unsafe {
        if GetIfTable2(&mut table) != 0 {
            return;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let mut busiest = 0;
        for row in rows {
            let hardware = row.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            if !hardware || row.OperStatus != IfOperStatusUp {
                continue;
            }
            sample.received += row.InOctets;
            sample.sent += row.OutOctets;
            if row.InOctets >= busiest {
                busiest = row.InOctets;
                let length = row.Alias.iter().position(|&c| c == 0).unwrap_or(row.Alias.len());
                sample.adapter = String::from_utf16_lossy(&row.Alias[..length]);
            }
        }
        FreeMibTable(table.cast());
    }
}

fn sample() -> Sample {
    let mut sample = Sample::default();
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (zero, zero, zero);
    // SAFETY: every pointer is valid, and the structure says its own size.
    unsafe {
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
            sample.idle = ticks(idle);
            sample.busy = ticks(kernel) + ticks(user);
        }
        let mut memory: MEMORYSTATUSEX = std::mem::zeroed();
        memory.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut memory) != 0 {
            sample.total = memory.ullTotalPhys;
            sample.used = memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys);
        }
    }
    network(&mut sample);
    sample
}

/// The first reading and the one before this.
static PAST: Mutex<Option<(Sample, Sample, Instant)>> = Mutex::new(None);

pub fn usage() -> Usage {
    let now = sample();
    let mut past = PAST.lock().unwrap_or_else(|e| e.into_inner());
    let (first, last, at) = past.take().unwrap_or_else(|| (now.clone(), now.clone(), Instant::now()));
    let usage = between(&first, &last, &now, at.elapsed().as_secs_f64());
    *past = Some((first, now, Instant::now()));
    usage
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_come_from_the_difference_of_two_readings() {
        let first = Sample { received: 100, sent: 10, ..Sample::default() };
        let last = Sample { idle: 100, busy: 200, received: 1100, sent: 110, ..Sample::default() };
        let now = Sample { idle: 175, busy: 300, received: 5100, sent: 100, used: 4, total: 8, ..Sample::default() };
        let usage = between(&first, &last, &now, 2.0);
        assert_eq!((usage.cpu, usage.down, usage.up, usage.received, usage.sent), (25, 2000, 0, 5000, 90));
        assert_eq!(between(&now, &now, &now, 0.0).cpu, 0);
    }

    #[test]
    fn this_pc_can_be_read() {
        let now = sample();
        assert!(now.total > now.used && now.used > 0 && now.busy > now.idle);
    }
}
