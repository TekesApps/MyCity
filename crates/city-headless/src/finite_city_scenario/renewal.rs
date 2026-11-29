//! Renew a registered job group and refill the existing generator after the first month.
use super::{advance, apply, close_day, Boot, Facility, Store, Timeline, DAY, MARKET_BASE, SYSTEM};
use mycity_core::transaction::Action;

pub(super) const ON_TIME: u64 = 21_070_001;
pub(super) const LATE: u64 = 21_070_002;
const LATE_HIRE: u64 = 21_070_003;
pub(super) const THIRD_BATCH: u64 = 21_070_004;
const END_DAY: u64 = 37;

pub(super) fn start(s: &mut Store, late: bool) -> Result<(), String> {
    let hire_op = if late {
        // The first real clock request records the decision before its multi-page advance.
        apply(
            s,
            LATE,
            SYSTEM,
            Action::Timeline {
                command: Timeline::Advance {
                    target: 32 * DAY,
                    limit: 256,
                },
            },
        )?;
        close_day(s, 32, MARKET_BASE + 32)?;
        LATE_HIRE
    } else {
        ON_TIME
    };
    apply(
        s,
        hire_op,
        SYSTEM,
        Action::Timeline {
            command: Timeline::RenewPayroll {
                position: 21,
                id: 23,
                ends_at: END_DAY * DAY,
            },
        },
    )?;
    if late {
        for day in 33..36 {
            close_day(s, day, MARKET_BASE + day)?;
        }
        advance(s, 36 * DAY - 30)?;
    }
    apply(
        s,
        THIRD_BATCH,
        SYSTEM,
        Action::Boot {
            command: Boot::Start {
                facility: Facility::Generator,
                reverse_request: true,
            },
        },
    )?;
    Ok(())
}

pub(super) fn finish(s: &mut Store, late: bool) -> Result<(), String> {
    let due = if late { 36 * DAY + 30 } else { 31 * DAY + 60 };
    if late {
        close_day(s, 36, MARKET_BASE + 36)?;
    }
    advance(s, due)?;
    let first = if late { 37 } else { 32 };
    for day in first..=END_DAY {
        close_day(s, day, MARKET_BASE + day)?;
    }
    Ok(())
}
