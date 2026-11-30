//! Size the next purchase from a previous market receipt. New sales still clear at today's price.
use super::{
    advance, apply, close_day, committed, err, next_production::shift_status, third_service::token,
    Action, Store, Timeline, DAY, MARKET_BASE, OWNER, RULES, SYSTEM,
};
use mycity_core::{
    transaction::{production_supply::Command as Supply, Caller},
    units::Quantity,
};
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn run(path: &Path, steps: &[String]) -> Result<Value, String> {
    // The unqualified command remains the published day-93 operation.
    let (cmd, shift_day, order, payroll_id) = match steps {
        [cmd] => (cmd.as_str(), 93, 115_054_001, 26),
        [day, cmd] => match day.as_str() {
            "93" => (cmd.as_str(), 93, 115_054_001, 26),
            "95" => (cmd.as_str(), 95, 115_055_001, 27),
            _ => return Err("choose a refill opening day of 93 or 95".into()),
        },
        _ => return Err("usage: finite-city WORLD demand-refill [93|95] STEP".into()),
    };
    let signal_day = shift_day - 1;
    let sale_day = shift_day + 1;
    let tax_day = sale_day + 1;
    let delivery = order + 1;
    let reserve = order + 2;
    let occupy = order + 3;
    let hire = order + 4;
    let release = order + 6;
    let sell = MARKET_BASE + sale_day;
    let tax = MARKET_BASE + tax_day;
    let mut s = Store::open(path, RULES).map_err(err)?;
    if !committed(&mut s, MARKET_BASE + shift_day)? {
        return Err(format!(
            "finish day {shift_day} before using the sales feedback"
        ));
    }
    let signal = s
        .receipt(MARKET_BASE + signal_day)
        .map_err(err)?
        .ok_or("missing prior sales receipt")?;
    let sale = signal
        .outcome
        .map_err(err)?
        .town
        .ok_or("missing market result")?;
    if sale.day != signal_day
        || sale.operation_id != signal.operation_id
        || !matches!(
            signal.actions[0],
            Some(Action::TownTransportSettle {
                service_day,
                ..
            }) if service_day == signal_day
        )
    {
        return Err(format!(
            "the feedback must come from the day {signal_day} market settlement"
        ));
    }
    let output = sale.unmet_market_demand;
    match cmd {
        "status" => {}
        "order" => {
            if output != Quantity::ZERO && !committed(&mut s, order)? {
                let q = s
                    .engine()
                    .map_err(err)?
                    .production_supply_quantity_quote(1, 1, output)
                    .map_err(err)?;
                apply(
                    &mut s,
                    order,
                    OWNER,
                    Action::ProductionSupply {
                        command: q.order_command().map_err(err)?,
                    },
                )?;
            }
        }
        "receive" => {
            if !committed(&mut s, order)? {
                return Err("place the refill order first".into());
            }
            apply(
                &mut s,
                delivery,
                Caller::Account(4),
                Action::ProductionSupply {
                    command: Supply::Deliver { order },
                },
            )?;
        }
        "equip" => {
            if !committed(&mut s, delivery)? {
                return Err("receive the production inputs first".into());
            }
            let lease = apply(
                &mut s,
                reserve,
                OWNER,
                Action::ReserveCapacity {
                    resource: 81,
                    units: 2,
                },
            )?
            .created_tokens[0]
                .ok_or("missing equipment reservation")?;
            apply(
                &mut s,
                occupy,
                OWNER,
                Action::OccupyCapacity { token: lease },
            )?;
        }
        "hire" => {
            if !committed(&mut s, occupy)? {
                return Err("occupy the production equipment first".into());
            }
            let lease = token(&mut s, reserve)?;
            apply(
                &mut s,
                hire,
                SYSTEM,
                Action::Timeline {
                    command: Timeline::RenewEquippedPayroll {
                        position: 21,
                        id: payroll_id,
                        ends_at: sale_day * DAY,
                        token: lease,
                    },
                },
            )?;
        }
        "start" | "work-midpoint" => {
            if !committed(&mut s, hire)? {
                return Err("hire the production worker first".into());
            }
            let hour = if cmd == "start" { 9 } else { 13 };
            advance(&mut s, shift_day * DAY + hour * 3600)?;
        }
        "sell" => {
            if output != Quantity::ZERO && !committed(&mut s, hire)? {
                return Err("staff the refill run before settlement".into());
            }
            if !committed(&mut s, sell)? {
                close_day(&mut s, sale_day, sell)?;
            }
        }
        "release" => {
            if !committed(&mut s, sell)? {
                return Err("settle the production shift first".into());
            }
            let lease = token(&mut s, reserve)?;
            apply(
                &mut s,
                release,
                OWNER,
                Action::ReleaseCapacity { token: lease },
            )?;
        }
        step if step == "close" || step == format!("close-{tax_day}") => {
            if !committed(&mut s, sell)? {
                return Err(format!("settle day {sale_day} first"));
            }
            if !committed(&mut s, tax)? {
                close_day(&mut s, tax_day, tax)?;
            }
        }
        _ => return Err(format!("unknown demand-refill step {cmd}")),
    }
    let mut result = shift_status(
        &mut s,
        cmd,
        &[order, delivery, reserve, occupy, hire, release, sell, tax],
        payroll_id,
        shift_day,
    )?;
    result["signal"] = json!(signal);
    Ok(result)
}
