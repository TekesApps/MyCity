//! Operate the next inspection shift from either previously settled finite city.
use super::{
    advance, apply, close_day, committed, err, labor, venue, Action, Caller, Store, Venue, Work,
    CONTRACT, DAY, MARKET_BASE, OWNER, RULES, SYSTEM, WORKER,
};
use mycity_core::{
    commute::{Authority, Command},
    course_completion::GroupResult,
    member_qualification::MemberRange,
};
use mycity_storage::spatial_transport_updates::VerifiedAllocationAsset;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

const DUE: u64 = 90 * DAY + super::opening::COMMISSION;
const SUSPEND: u64 = 115_051_001;
const SHIFT: u64 = 115_051_002;
const ACCEPT: u64 = 115_051_003;
const EARLY: u64 = 115_051_004;
const LATE: u64 = 115_051_005;
const ENTER: u64 = 115_051_006;
const WORK: u64 = 115_051_007;
const EXIT: u64 = 115_051_008;
pub(super) const PAY: u64 = 115_051_009;
const ENTER_NOW: u64 = 115_051_010;
const MISSED: u64 = 115_051_011;
const CANCEL: u64 = 115_051_012;

pub(super) fn clock(s: &Store) -> Result<u64, String> {
    Ok(s.engine()
        .map_err(err)?
        .timeline()
        .ok_or("missing timeline")?
        .progress
        .last_complete)
}
fn token(s: &mut Store) -> Result<u64, String> {
    s.receipt(ACCEPT)
        .map_err(err)?
        .ok_or("reserve the shift first")?
        .outcome
        .map_err(err)?
        .created_tokens[0]
        .map(|t| t.number)
        .ok_or("missing reservation".into())
}

fn schedule(s: &mut Store) -> Result<(), String> {
    if committed(s, ACCEPT)? {
        return Ok(());
    }
    let day = s
        .engine()
        .map_err(err)?
        .world()
        .view()
        .town
        .ok_or("missing Town")?
        .state
        .settled_day;
    if day > 90 {
        return Err("third inspection window has passed".into());
    }
    for d in day + 1..=90 {
        close_day(s, d, MARKET_BASE + d)?;
    }
    advance(s, DUE)?;
    labor(
        s,
        SUSPEND,
        OWNER,
        Work::Suspend {
            contract_id: CONTRACT,
        },
    )?;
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
    Ok(())
}

fn depart(s: &mut Store, late: bool) -> Result<(), String> {
    if !committed(s, ACCEPT)? {
        return Err("schedule and reserve the shift first".into());
    }
    let op = if late { LATE } else { EARLY };
    if committed(s, if late { EARLY } else { LATE })? {
        return Err("other departure already recorded".into());
    }
    if committed(s, op)? {
        return Ok(());
    }
    let (starts, seconds) = s
        .engine()
        .map_err(err)?
        .inspection_commute_plan(op)
        .map_err(err)?;
    let at = starts + if late { 120 } else { 0 } - seconds;
    if clock(s)? > at {
        return Err("departure time has passed".into());
    }
    advance(s, at)?;
    apply(
        s,
        op,
        WORKER,
        Action::Commute {
            command: Command::Depart { shift: SHIFT },
        },
    )?;
    Ok(())
}

fn run_step(s: &mut Store, cmd: &str) -> Result<(), String> {
    match cmd {
        "schedule" => return schedule(s),
        "depart-on-time" | "depart-late" => return depart(s, cmd == "depart-late"),
        "enter-now" => {
            let t = token(s)?;
            venue(
                s,
                ENTER_NOW,
                SYSTEM,
                SHIFT,
                Venue::Enter {
                    event_id: ENTER_NOW,
                    token_number: t,
                    occurred_at: clock(s)?,
                },
            )?;
            return Ok(());
        }
        _ => {}
    }
    let trip = s
        .engine()
        .map_err(err)?
        .commute()
        .and_then(|s| s.trip)
        .ok_or("depart first")?;
    match cmd {
        "midpoint" => advance(s, trip.departure.at + trip.route.seconds / 2)?,
        "enter" => {
            let t = token(s)?;
            if trip.arrival.is_none() {
                advance(s, trip.earliest_arrival.max(trip.starts))?;
                venue(
                    s,
                    ENTER,
                    SYSTEM,
                    SHIFT,
                    Venue::Enter {
                        event_id: ENTER,
                        token_number: t,
                        occurred_at: clock(s)?,
                    },
                )?;
            }
            labor(
                s,
                WORK,
                SYSTEM,
                Work::Resume {
                    contract_id: CONTRACT,
                    use_id: SHIFT,
                },
            )?;
        }
        "miss-shift" => {
            if trip.arrival.is_some() {
                return Err("already arrived for this shift".into());
            }
            advance(s, trip.ends)?;
            apply(
                s,
                MISSED,
                WORKER,
                Action::Commute {
                    command: Command::EndMissedTrip { shift: SHIFT },
                },
            )?;
            venue(s, CANCEL, OWNER, SHIFT, Venue::CancelReserved)?;
        }
        "work-midpoint" => {
            if !committed(s, WORK)? {
                return Err("enter the inspection first".into());
            }
            advance(s, trip.arrival.ok_or("missing arrival")?.at + 120)?;
        }
        "finish" => {
            if committed(s, PAY)? {
                return Ok(());
            }
            if !committed(s, WORK)? {
                return Err("enter the inspection first".into());
            }
            advance(s, trip.ends)?;
            let t = token(s)?;
            venue(
                s,
                EXIT,
                SYSTEM,
                SHIFT,
                Venue::SafeExit {
                    event_id: EXIT,
                    token_number: t,
                    occurred_at: trip.ends,
                },
            )?;
            let f = s
                .engine()
                .map_err(err)?
                .world()
                .view()
                .facility_work
                .ok_or("missing work")?;
            let r = f
                .records
                .iter()
                .flatten()
                .find(|r| r.id == CONTRACT)
                .ok_or("missing contract")?;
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
        _ => return Err(format!("unknown commute step {cmd}")),
    }
    Ok(())
}

pub(super) fn verify_graph(s: &Store, path: &Path) -> Result<(), String> {
    let engine = s.engine().map_err(err)?;
    let view = engine.world().view();
    let town = view.town.ok_or("missing Town")?;
    VerifiedAllocationAsset::read_immutable(
        path,
        town.profile.transport_allocation_sha256,
        view.scope.world(),
        view.scope.branch(),
        town.profile.id,
    )
    .map_err(err)?;
    Ok(())
}

pub(super) fn run(path: &Path, args: &[String]) -> Result<Value, String> {
    let mut s = Store::open(path, RULES).map_err(err)?;
    if !committed(&mut s, MARKET_BASE + 61)? {
        return Err("settle day 61 first".into());
    }
    verify_graph(&s, path)?;
    match args {
        [cmd] if cmd == "status" => {}
        [cmd, role, account, door, op] if cmd == "register" => {
            let (authority, asset) = match role.as_str() {
                "gate" => (Authority::HomeGate, mycity_core::commute::UNIT),
                "home" => (Authority::Residence, mycity_core::commute::UNIT),
                "site" => (Authority::Workplace, mycity_core::commute::VENUE),
                _ => return Err("use gate, home, or site".into()),
            };
            apply(
                &mut s, op.parse().map_err(err)?, Caller::Account(account.parse().map_err(err)?),
                Action::Commute { command: Command::Register {
                    authority, asset, entrance: door.parse().map_err(err)?,
                }},
            )?;
        }
        [cmd] => run_step(&mut s, cmd)?,
        _ => return Err("commute status | register ROLE ACCOUNT ENTRANCE OPERATION | schedule | depart-on-time | depart-late | midpoint | enter | work-midpoint | finish | miss-shift".into()),
    }
    if args[0] != "status" && s.checkpoint_status().map_err(err)?.wal_bytes != 0 {
        s.checkpoint().map_err(err)?;
    }
    let e = s.engine().map_err(err)?;
    let v = e.world().view();
    let f = v.facility_work.ok_or("missing facility")?;
    Ok(
        json!({"state":e.commute(),"clock":clock(&s)?,"labor":f.records.iter().flatten().find(|r|r.id==CONTRACT),
        "resource":e.resources().iter().find(|r|r.id==1592),"members":e.member_activity_summary(),"maintenance":e.maintenance_summary(),
        "accounts":v.accounts.iter().map(|a|(a.id,a)).collect::<BTreeMap<_,_>>(),"sequence":s.committed_sequence(),
        "state_hash":s.state_hash().map_err(err)?}),
    )
}
