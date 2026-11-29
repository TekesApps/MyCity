//! Two further workdays using the registered position and the original D61 Town stocks.
use super::{
    advance, apply, close_day, committed, err, water, Action, Store, Timeline, DAY, MARKET_BASE,
    SYSTEM,
};
use mycity_core::boot::Phase;
use serde_json::{json, Value};

pub(super) const COMMANDS: [&str; 6] = [
    "market-status",
    "market-hire-restored",
    "market-hire-short",
    "market-shift",
    "market-close-62",
    "market-close-63",
];
const RESTORED: u64 = 115_040_001;
pub(super) const SHORT_CLOCK: u64 = 115_040_003;
const SHORT: u64 = 115_040_002;

pub(super) fn execute(s: &mut Store, command: &str) -> Result<Value, String> {
    if !committed(s, MARKET_BASE + 61)? {
        return Err("settle day 61 first".into());
    }
    let restored = committed(s, RESTORED)?;
    let short = committed(s, SHORT)?;
    let held_short = committed(s, SHORT_CLOCK)?;
    match command {
        "market-hire-restored" | "market-hire-short" => {
            let use_restored = command == "market-hire-restored";
            if (use_restored && held_short) || (!use_restored && restored) {
                return Err("the other D61 market choice is already recorded".into());
            }
            if !restored && !short {
                if water::shortage(s)?.is_none() {
                    return Err("record the pump shortage first".into());
                }
                let generated = committed(s, water::GENERATE)?;
                let restarted = committed(s, water::RESTART)?;
                let view = s.engine().map_err(err)?.world().view();
                let b = view.boot.ok_or("missing D61 Boot plant")?;
                if use_restored != generated
                    || use_restored != restarted
                    || b.jobs[0].phase != Phase::Idle
                    || b.jobs[1].phase != Phase::Idle
                    || (!held_short && b.time != b.jobs[0].due)
                    || b.time / DAY != 61
                {
                    return Err("hire at the selected pump stop or completed repump".into());
                }
                if !use_restored {
                    let target = b.jobs[0].due + 2 * mycity_core::boot::SECONDS;
                    // Keeping the plant off consumes the same wall of simulated time as
                    // generation and repumping. Its first clock page durably selects the control.
                    apply(
                        s,
                        SHORT_CLOCK,
                        SYSTEM,
                        Action::Timeline {
                            command: Timeline::Advance { target, limit: 256 },
                        },
                    )?;
                    advance(s, target)?;
                }
            }
            apply(
                s,
                if use_restored { RESTORED } else { SHORT },
                SYSTEM,
                Action::Timeline {
                    command: Timeline::RenewPayroll {
                        position: 21,
                        id: 24,
                        ends_at: 63 * DAY,
                    },
                },
            )?;
        }
        "market-status" => {}
        "market-shift" | "market-close-62" | "market-close-63" => {
            if !(restored || short) {
                return Err("hire the registered D61 group first".into());
            }
            match command {
                "market-shift" => advance(s, 61 * DAY + 12 * 3600)?,
                "market-close-62" => close_day(s, 62, MARKET_BASE + 62)?,
                _ => {
                    if !committed(s, MARKET_BASE + 62)? {
                        return Err("settle day 62 first".into());
                    }
                    close_day(s, 63, MARKET_BASE + 63)?;
                }
            }
        }
        _ => return Err(format!("unknown market command {command}")),
    }
    if command != "market-status" && s.checkpoint_status().map_err(err)?.wal_bytes != 0 {
        s.checkpoint().map_err(err)?;
    }
    let mut operations = Vec::new();
    for op in [
        RESTORED,
        SHORT_CLOCK,
        SHORT,
        MARKET_BASE + 62,
        MARKET_BASE + 63,
    ] {
        if let Some(r) = s.receipt(op).map_err(err)? {
            operations.push(r);
        }
    }
    let engine = s.engine().map_err(err)?;
    let view = engine.world().view();
    let timeline = engine.timeline().ok_or("missing timeline")?;
    let town = view.town.ok_or("missing Town")?.state;
    let plant = view.boot.ok_or("missing Boot plant")?;
    let taxes: Vec<_> = timeline
        .claims
        .iter()
        .filter_map(|c| {
            let src = timeline.tax_source_for_claim(c)?;
            (src.period >= 62).then_some((c, src))
        })
        .collect();
    let h = engine
        .housing_paid_wage_window(7)
        .ok_or("missing registered household 7")?;
    let wage_window = json!({"status":format!("{:?}", h.status), "household_id":h.household_id,
        "account":h.account, "start_day":h.start_day, "end_day":h.end_day,
        "actual_paid_wages":h.actual_paid_wages, "active_contracts":h.active_contracts,
        "qualifying_contracts":h.qualifying_contracts});
    Ok(json!({
        "operations":operations, "clock": timeline.progress, "payroll":timeline.payroll.iter().find(|p|p.spec.id==24),
        "members":engine.member_activity_summary(), "housing":view.housing, "household_wages":wage_window, "accounts":view.accounts,
        "stocks":view.stocks,"town":town, "tax_claims":taxes,"capital":engine.asset_capital_summary(),
        "jobs":plant.jobs,"plant_fees":plant.fees,"exports":plant.exports,"exported_basis":plant.exported_basis,"sequence":s.committed_sequence()
    }))
}
