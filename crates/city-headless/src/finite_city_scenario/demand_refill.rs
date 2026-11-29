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

const ORDER: u64 = 115_054_001;
const DELIVERY: u64 = ORDER + 1;
const RESERVE: u64 = ORDER + 2;
const OCCUPY: u64 = ORDER + 3;
const HIRE: u64 = ORDER + 4;
const RELEASE: u64 = ORDER + 6;
const SELL: u64 = MARKET_BASE + 94;
const TAX_DAY: u64 = MARKET_BASE + 95;

pub(super) fn run(path: &Path, cmd: &str) -> Result<Value, String> {
    let mut s = Store::open(path, RULES).map_err(err)?;
    if !committed(&mut s, MARKET_BASE + 93)? {
        return Err("finish day 93 before using the sales feedback".into());
    }
    let signal = s
        .receipt(MARKET_BASE + 92)
        .map_err(err)?
        .ok_or("missing day 92 sales receipt")?;
    let sale = signal
        .outcome
        .map_err(err)?
        .town
        .ok_or("missing market result")?;
    if sale.day != 92
        || sale.operation_id != signal.operation_id
        || !matches!(
            signal.actions[0],
            Some(Action::TownTransportSettle {
                service_day: 92,
                ..
            })
        )
    {
        return Err("the feedback must come from the day 92 market settlement".into());
    }
    let output = sale.unmet_market_demand;
    match cmd {
        "status" => {}
        "order" => {
            if output != Quantity::ZERO && !committed(&mut s, ORDER)? {
                let q = s
                    .engine()
                    .map_err(err)?
                    .production_supply_quantity_quote(1, 1, output)
                    .map_err(err)?;
                apply(
                    &mut s,
                    ORDER,
                    OWNER,
                    Action::ProductionSupply {
                        command: q.order_command().map_err(err)?,
                    },
                )?;
            }
        }
        "receive" => {
            if !committed(&mut s, ORDER)? {
                return Err("place the refill order first".into());
            }
            apply(
                &mut s,
                DELIVERY,
                Caller::Account(4),
                Action::ProductionSupply {
                    command: Supply::Deliver { order: ORDER },
                },
            )?;
        }
        "equip" => {
            if !committed(&mut s, DELIVERY)? {
                return Err("receive the production inputs first".into());
            }
            let lease = apply(
                &mut s,
                RESERVE,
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
                OCCUPY,
                OWNER,
                Action::OccupyCapacity { token: lease },
            )?;
        }
        "hire" => {
            if !committed(&mut s, OCCUPY)? {
                return Err("occupy the production equipment first".into());
            }
            let lease = token(&mut s, RESERVE)?;
            apply(
                &mut s,
                HIRE,
                SYSTEM,
                Action::Timeline {
                    command: Timeline::RenewEquippedPayroll {
                        position: 21,
                        id: 26,
                        ends_at: 94 * DAY,
                        token: lease,
                    },
                },
            )?;
        }
        "start" | "work-midpoint" => {
            if !committed(&mut s, HIRE)? {
                return Err("hire the production worker first".into());
            }
            let hour = if cmd == "start" { 9 } else { 13 };
            advance(&mut s, 93 * DAY + hour * 3600)?;
        }
        "sell" => {
            if output != Quantity::ZERO && !committed(&mut s, HIRE)? {
                return Err("staff the refill run before settlement".into());
            }
            if !committed(&mut s, SELL)? {
                close_day(&mut s, 94, SELL)?;
            }
        }
        "release" => {
            if !committed(&mut s, SELL)? {
                return Err("settle the production shift first".into());
            }
            let lease = token(&mut s, RESERVE)?;
            apply(
                &mut s,
                RELEASE,
                OWNER,
                Action::ReleaseCapacity { token: lease },
            )?;
        }
        "close-95" => {
            if !committed(&mut s, SELL)? {
                return Err("settle day 94 first".into());
            }
            if !committed(&mut s, TAX_DAY)? {
                close_day(&mut s, 95, TAX_DAY)?;
            }
        }
        _ => return Err(format!("unknown demand-refill step {cmd}")),
    }
    let mut result = shift_status(
        &mut s,
        cmd,
        &[
            ORDER, DELIVERY, RESERVE, OCCUPY, HIRE, RELEASE, SELL, TAX_DAY,
        ],
        26,
        93,
    )?;
    result["signal"] = json!(signal);
    Ok(result)
}
