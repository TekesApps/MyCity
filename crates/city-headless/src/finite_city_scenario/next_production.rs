//! Run the first production shift using the restored equipment and settle its sales and tax.
use super::{
    advance, apply, close_day, committed, err, Action, Store, Timeline, DAY, MARKET_BASE, OWNER,
    RULES, SYSTEM,
};
use mycity_core::transaction::{production_supply::Command as Supply, Caller};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
const ORDER: u64 = 115_053_001;
const DELIVERY: u64 = ORDER + 1;
const RESERVE: u64 = ORDER + 2;
const OCCUPY: u64 = ORDER + 3;
const HIRE: u64 = ORDER + 4;
const MIDNIGHT: u64 = ORDER + 5;
const RELEASE: u64 = ORDER + 6;
const BARE: u64 = ORDER + 7;
const ONLY_RESERVED: u64 = ORDER + 8;
const EARLY_RELEASE: u64 = ORDER + 9;
const SHIFT_DAY: u64 = 91;
const END: u64 = (SHIFT_DAY + 1) * DAY;
fn step(s: &mut Store, cmd: &str) -> Result<(), String> {
    if cmd == "status" {
        return Ok(());
    }
    if cmd == "close-91" {
        if !committed(s, MARKET_BASE + SHIFT_DAY)? {
            close_day(s, SHIFT_DAY, MARKET_BASE + SHIFT_DAY)?;
        }
        return Ok(());
    }
    if !committed(s, MARKET_BASE + SHIFT_DAY)? {
        return Err("settle day 91 first".into());
    }
    match cmd {
        "order" => {
            if !committed(s, ORDER)? {
                let quote = s
                    .engine()
                    .map_err(err)?
                    .production_supply_quote(1, 1)
                    .map_err(err)?;
                apply(
                    s,
                    ORDER,
                    OWNER,
                    Action::ProductionSupply {
                        command: Supply::Order {
                            recipe: 1,
                            source: 1,
                            quote_sha256: quote.sha256().map_err(err)?,
                        },
                    },
                )?;
            }
        }
        "receive" => {
            if !committed(s, ORDER)? {
                return Err("place the production material order first".into());
            }
            apply(
                s,
                DELIVERY,
                Caller::Account(4),
                Action::ProductionSupply {
                    command: Supply::Deliver { order: ORDER },
                },
            )?;
        }
        "reserve-only" | "equip" => {
            let t = apply(
                s,
                RESERVE,
                OWNER,
                Action::ReserveCapacity {
                    resource: 81,
                    units: 2,
                },
            )?
            .created_tokens[0]
                .ok_or("missing equipment reservation")?;
            if cmd == "equip" {
                apply(s, OCCUPY, OWNER, Action::OccupyCapacity { token: t })?;
            }
        }
        "hire-bare" => {
            apply(
                s,
                BARE,
                SYSTEM,
                Action::Timeline {
                    command: Timeline::RenewPayroll {
                        position: 21,
                        id: 25,
                        ends_at: END,
                    },
                },
            )?;
        }
        "hire" => {
            let token = super::third_service::token(s, RESERVE)?;
            let op = if committed(s, OCCUPY)? {
                HIRE
            } else {
                ONLY_RESERVED
            };
            apply(
                s,
                op,
                SYSTEM,
                Action::Timeline {
                    command: Timeline::RenewEquippedPayroll {
                        position: 21,
                        id: 25,
                        ends_at: END,
                        token,
                    },
                },
            )?;
        }
        "start" | "work-midpoint" => {
            if !committed(s, HIRE)? {
                return Err("hire the equipped shift first".into());
            }
            let hour = if cmd == "start" { 9 } else { 13 };
            advance(s, SHIFT_DAY * DAY + hour * 3600)?;
        }
        "close-midpoint" => {
            if !committed(s, HIRE)? {
                return Err("hire the equipped shift first".into());
            }
            if !committed(s, MIDNIGHT)? {
                advance(s, END - 1)?;
                apply(
                    s,
                    MIDNIGHT,
                    SYSTEM,
                    Action::Timeline {
                        command: Timeline::Advance {
                            target: END,
                            limit: 2,
                        },
                    },
                )?;
            }
        }
        "sell" => {
            if !committed(s, HIRE)? {
                return Err("hire the equipped shift first".into());
            }
            if !committed(s, MARKET_BASE + 92)? {
                close_day(s, 92, MARKET_BASE + 92)?;
            }
        }
        "release" => {
            let t = super::third_service::token(s, RESERVE)?;
            let at = s
                .engine()
                .map_err(err)?
                .timeline()
                .ok_or("missing timeline")?
                .progress
                .last_complete;
            let op = if at < END { EARLY_RELEASE } else { RELEASE };
            apply(s, op, OWNER, Action::ReleaseCapacity { token: t })?;
        }
        "close-93" => {
            if !committed(s, MARKET_BASE + 92)? {
                return Err("settle the sales day first".into());
            }
            if !committed(s, MARKET_BASE + 93)? {
                close_day(s, 93, MARKET_BASE + 93)?;
            }
        }
        _ => return Err(format!("unknown next-production step {cmd}")),
    }
    Ok(())
}
pub(super) fn run(path: &Path, cmd: &str) -> Result<Value, String> {
    let mut s = Store::open(path, RULES).map_err(err)?;
    if !committed(&mut s, super::third_service::RELEASE)? {
        return Err("complete the third service and its equipment use first".into());
    }
    step(&mut s, cmd)?;
    shift_status(
        &mut s,
        cmd,
        &[
            ORDER,
            DELIVERY,
            RESERVE,
            OCCUPY,
            HIRE,
            MIDNIGHT,
            RELEASE,
            BARE,
            ONLY_RESERVED,
            EARLY_RELEASE,
            MARKET_BASE + 91,
            MARKET_BASE + 92,
            MARKET_BASE + 93,
        ],
        25,
        SHIFT_DAY,
    )
}
pub(super) fn shift_status(
    s: &mut Store,
    cmd: &str,
    operation_ids: &[u64],
    payroll_id: u32,
    since: u64,
) -> Result<Value, String> {
    if cmd != "status" && s.checkpoint_status().map_err(err)?.wal_bytes != 0 {
        s.checkpoint().map_err(err)?;
    }
    let mut operations = Vec::new();
    for &op in operation_ids {
        if let Some(row) = s.receipt(op).map_err(err)? {
            operations.push(row);
        }
    }
    let e = s.engine().map_err(err)?;
    let t = e.timeline().ok_or("missing timeline")?;
    let world = e.world().view();
    let market = world.town.ok_or("missing market")?;
    let taxes: Vec<_> = t
        .claims
        .iter()
        .filter_map(|claim| {
            let src = t.tax_source_for_claim(claim)?;
            (src.period >= since).then_some((claim, src))
        })
        .collect();
    let payroll = t.payroll.iter().find(|p| p.spec.id == payroll_id);
    let lease = e
        .leases()
        .iter()
        .flatten()
        .find(|l| l.resource == 81 && l.actor == 7);
    Ok(
        json!({"operations":operations,"clock":t.progress,"payroll":payroll,"members":e.member_activity_summary(),
        "accounts":world.accounts.iter().map(|a|(a.id,a)).collect::<BTreeMap<_,_>>(),
        "stocks":world.stocks.iter().map(|s|(s.id,s)).collect::<BTreeMap<_,_>>(),
        "town":market.state,"tax_claims":taxes,"capital":e.asset_capital_summary(),"purchase":e.production_supply_purchase(),
        "equipment":e.resources().iter().find(|r|r.id==81),"batch":{"equipment_lease":lease,"payroll":payroll.map(|p|p.spec.id)},
        "sequence":s.committed_sequence(),"state_hash":s.state_hash().map_err(err)?}),
    )
}
