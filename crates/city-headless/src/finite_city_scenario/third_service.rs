//! Resume the original asset's third service from the paid day-90 inspection.
use super::{
    advance, apply, committed, err, labor, venue, Action, Caller, Store, Venue, Work, CONTRACT,
    OWNER, RULES, SYSTEM, WORKER,
};
use mycity_core::{
    commute::{Command, Trip},
    course_completion::GroupResult,
    member_qualification::MemberRange,
    transaction::CapacityToken,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

const SHIFT: u64 = 115_052_001;
const ACCEPT: u64 = SHIFT + 1;
const DEPART: u64 = SHIFT + 2;
const ENTER: u64 = SHIFT + 3;
const INSPECT: u64 = SHIFT + 4;
const ORDER: u64 = SHIFT + 5;
const RECEIVE: u64 = SHIFT + 6;
const SERVICE: u64 = SHIFT + 7;
const EXIT: u64 = SHIFT + 8;
const PAY: u64 = SHIFT + 9;
const RESTORE: u64 = SHIFT + 10;
const RESERVE: u64 = SHIFT + 11;
const OCCUPY: u64 = SHIFT + 12;
pub(super) const RELEASE: u64 = SHIFT + 13;
const NO_MATERIAL: u64 = SHIFT + 14;
const EARLY_RESTORE: u64 = SHIFT + 15;
const DOWN: u64 = SHIFT + 16;

fn trip(s: &Store) -> Result<Trip, String> {
    s.engine()
        .map_err(err)?
        .commute()
        .and_then(|r| r.followup_trip)
        .ok_or("depart for this shift first".into())
}
pub(super) fn token(s: &mut Store, op: u64) -> Result<CapacityToken, String> {
    s.receipt(op)
        .map_err(err)?
        .ok_or("missing reservation")?
        .outcome
        .map_err(err)?
        .created_tokens[0]
        .ok_or("missing capacity token".into())
}
fn resume(s: &mut Store, op: u64) -> Result<(), String> {
    labor(
        s,
        op,
        SYSTEM,
        Work::Resume {
            contract_id: CONTRACT,
            use_id: SHIFT,
        },
    )?;
    Ok(())
}
fn step(s: &mut Store, cmd: &str) -> Result<(), String> {
    match cmd {
        "status" => {}
        "schedule" => {
            labor(
                s,
                SHIFT,
                SYSTEM,
                Work::ConfirmElectricalCrew {
                    contract_id: CONTRACT,
                    members: MemberRange { start: 0, end: 4 },
                    result: GroupResult::Pass,
                },
            )?;
            venue(s, ACCEPT, OWNER, SHIFT, Venue::Accept)?;
        }
        "depart" => {
            if !committed(s, ACCEPT)? {
                return Err("reserve the follow-up shift first".into());
            }
            if !committed(s, DEPART)? {
                let (starts, seconds) = s
                    .engine()
                    .map_err(err)?
                    .commute_plan(SHIFT, DEPART)
                    .map_err(err)?;
                let leave = starts.checked_sub(seconds).ok_or("route exceeds notice")?;
                if super::commute::clock(s)? > leave {
                    return Err("departure window has passed".into());
                }
                advance(s, leave)?;
                apply(
                    s,
                    DEPART,
                    WORKER,
                    Action::Commute {
                        command: Command::Depart { shift: SHIFT },
                    },
                )?;
            }
        }
        "road-midpoint" => {
            let t = trip(s)?;
            advance(s, t.departure.at + t.route.seconds / 2)?;
        }
        "enter" => {
            let t = trip(s)?;
            if t.arrival.is_none() {
                let at = t.earliest_arrival.max(t.starts);
                advance(s, at)?;
                let token_number = token(s, ACCEPT)?.number;
                venue(
                    s,
                    ENTER,
                    SYSTEM,
                    SHIFT,
                    Venue::Enter {
                        event_id: ENTER,
                        token_number,
                        occurred_at: at,
                    },
                )?;
            }
        }
        "complete-inspection" => {
            let t = trip(s)?;
            if t.arrival.is_none() {
                return Err("enter the follow-up shift first".into());
            }
            let m = s
                .engine()
                .map_err(err)?
                .maintenance_summary()
                .ok_or("missing asset")?;
            if m.inspections_completed < 3 {
                resume(s, INSPECT)?;
                advance(s, t.ends - 3600)?;
            }
        }
        "order" => {
            if !committed(s, ORDER)? {
                let q = s
                    .engine()
                    .map_err(err)?
                    .maintenance_material_quote(CONTRACT, 1)
                    .map_err(err)?;
                labor(
                    s,
                    ORDER,
                    OWNER,
                    Work::OrderServiceMaterial {
                        contract_id: CONTRACT,
                        source_stock: 1,
                        quote_sha256: q.sha256().map_err(err)?,
                    },
                )?;
            }
        }
        "receive" => {
            if !committed(s, ORDER)? {
                return Err("order the required lot first".into());
            }
            labor(
                s,
                RECEIVE,
                Caller::Account(4),
                Work::ReceiveServiceMaterial {
                    contract_id: CONTRACT,
                    order_operation: ORDER,
                },
            )?;
        }
        "work-midpoint" => {
            let t = trip(s)?;
            if t.arrival.is_none() {
                return Err("enter the follow-up shift first".into());
            }
            let e = s.engine().map_err(err)?;
            if e.maintenance_summary()
                .ok_or("missing asset")?
                .inspections_completed
                != 3
            {
                return Err("complete the inspection first".into());
            }
            if !committed(s, INSPECT)? && !committed(s, SERVICE)? {
                let stocked = s
                    .engine()
                    .map_err(err)?
                    .world()
                    .view()
                    .stocks
                    .iter()
                    .any(|v| v.id == 15 && v.quantity.value() >= 25);
                let supplied = committed(s, RECEIVE)?;
                resume(
                    s,
                    if stocked || supplied {
                        SERVICE
                    } else {
                        NO_MATERIAL
                    },
                )?;
            }
            advance(s, t.ends - 1800)?;
        }
        "finish" => {
            if committed(s, PAY)? {
                return Ok(());
            }
            if !committed(s, INSPECT)? && !committed(s, SERVICE)? {
                return Err("start the service first".into());
            }
            let t = trip(s)?;
            advance(s, t.ends)?;
            let token_number = token(s, ACCEPT)?.number;
            venue(
                s,
                EXIT,
                SYSTEM,
                SHIFT,
                Venue::SafeExit {
                    event_id: EXIT,
                    token_number,
                    occurred_at: t.ends,
                },
            )?;
            let f = s
                .engine()
                .map_err(err)?
                .world()
                .view()
                .facility_work
                .ok_or("missing maintenance contract")?;
            let r = f
                .records
                .iter()
                .flatten()
                .find(|r| r.id == CONTRACT)
                .ok_or("missing worker")?;
            labor(
                s,
                PAY,
                OWNER,
                Work::Pay {
                    contract_id: CONTRACT,
                    cents: r.earned_cents - r.paid_cents,
                },
            )?;
        }
        "restore" => {
            let op = if committed(s, PAY)? {
                RESTORE
            } else {
                EARLY_RESTORE
            };
            labor(
                s,
                op,
                OWNER,
                Work::Restore {
                    contract_id: CONTRACT,
                },
            )?;
        }
        "use" => {
            let op = if committed(s, RESTORE)? {
                RESERVE
            } else {
                DOWN
            };
            let t = apply(
                s,
                op,
                WORKER,
                Action::ReserveCapacity {
                    resource: 81,
                    units: 2,
                },
            )?
            .created_tokens[0]
                .ok_or("missing equipment token")?;
            apply(s, OCCUPY, WORKER, Action::OccupyCapacity { token: t })?;
        }
        "release" => {
            if !committed(s, OCCUPY)? {
                return Err("use the restored equipment first".into());
            }
            let t = token(s, RESERVE)?;
            apply(s, RELEASE, WORKER, Action::ReleaseCapacity { token: t })?;
        }
        _ => return Err(format!("unknown third-service step {cmd}")),
    }
    Ok(())
}
pub(super) fn run(path: &Path, cmd: &str) -> Result<Value, String> {
    let mut s = Store::open(path, RULES).map_err(err)?;
    if !committed(&mut s, super::commute::PAY)? {
        return Err("finish and pay the day-90 inspection first".into());
    }
    super::commute::verify_graph(&s, path)?;
    step(&mut s, cmd)?;
    if cmd != "status" && s.checkpoint_status().map_err(err)?.wal_bytes != 0 {
        s.checkpoint().map_err(err)?;
    }
    let e = s.engine().map_err(err)?;
    let v = e.world().view();
    let f = v.facility_work.ok_or("missing maintenance contract")?;
    Ok(
        json!({"clock":super::commute::clock(&s)?,"labor":f.records.iter().flatten().find(|r|r.id==CONTRACT),
        "members":e.member_activity_summary(),"maintenance":e.maintenance_summary(),"state":e.commute(),
        "resource":e.resources().iter().find(|r|r.id==1592),"equipment":e.resources().iter().find(|r|r.id==81),
        "capital":e.asset_capital_summary(),"purchase":e.maintenance_material_purchase().map_err(err)?,
        "stocks":v.stocks.iter().filter(|v|v.id==1||v.id==15).map(|v|(v.id,v)).collect::<BTreeMap<_,_>>(),
        "accounts":v.accounts.iter().map(|a|(a.id,a)).collect::<BTreeMap<_,_>>(),
        "sequence":s.committed_sequence(),"state_hash":s.state_hash().map_err(err)?}),
    )
}
