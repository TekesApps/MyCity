//! Operate the same city through two production and maintenance cycles.
mod commute;
mod demand_refill;
mod market;
mod next_production;
mod opening;
mod renewal;
mod second_service;
mod third_service;
mod shared_equipment;
mod water;
use mycity_core::{
    boot::{Command as Boot, Facility},
    facility_authority::Command as Work,
    timeline::{Command as Timeline, DAY},
    transaction::{Action, Caller, Envelope, JournalRecord, Receipt},
    venue_runtime::Command as Venue,
};
use mycity_storage::Store;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fmt::Debug, path::Path};

const RULES: &str = "finite-city-refill-maintenance-v1";
const DUE: u64 = 30 * DAY + opening::COMMISSION;
const PARTIAL: u64 = DUE + 2161;
const REENTRY: u64 = PARTIAL + 601;
const FINISH: u64 = REENTRY + 1799;
const SYSTEM: Caller = Caller::System;
const OWNER: Caller = Caller::Account(7);
const WORKER: Caller = Caller::Account(2);

// Identifiers name actual business operations in this scenario's dedicated Store.
// Distinct day-one settlement receipts record the operator's mutually exclusive choice.
const EARLY_DAY_ONE: u64 = 21_010_001;
const LATE_DAY_ONE: u64 = 21_020_001;
const MARKET_BASE: u64 = 21_030_000;
const GENERATE: u64 = 21_040_001;
const SUSPEND: u64 = 21_050_001;
const FIRST_ACCEPT: u64 = 21_050_002;
const FIRST_ENTER: u64 = 21_050_003;
const BEGIN: u64 = 21_050_004;
const STOP: u64 = 21_050_005;
const PART_PAY: u64 = 21_050_006;
const FIRST_EXIT: u64 = 21_050_007;
const SECOND_ACCEPT: u64 = 21_060_001;
const SECOND_ENTER: u64 = 21_060_002;
const RESUME: u64 = 21_060_003;
const SECOND_EXIT: u64 = 21_060_004;
const RESTORE: u64 = 21_060_005;
const FINAL_PAY: u64 = 21_060_006;
const RESERVE: u64 = 21_060_007;
const OCCUPY: u64 = 21_060_008;
const RELEASE: u64 = 21_060_009;
const CLOCK_BASE: u64 = 22_000_000;
const CONTRACT: u64 = 22;

fn err(e: impl Debug) -> String {
    format!("{e:?}")
}

fn submit(
    s: &mut Store,
    operation: u64,
    revision: u64,
    caller: Caller,
    action: Action,
) -> Result<Receipt, String> {
    let (scope, _) = s.engine().map_err(err)?.world().scope_revision();
    let env = Envelope {
        world: scope.world(),
        branch: scope.branch(),
        operation_id: operation,
        expected_revision: revision,
        actions: vec![action],
    };
    s.execute(caller, env)
        .map_err(err)?
        .model
        .map_err(|e| format!("operation {operation}: {e:?}"))
}

fn apply(s: &mut Store, operation: u64, caller: Caller, action: Action) -> Result<Receipt, String> {
    let old = s.receipt(operation).map_err(err)?;
    let revision = match old {
        Some(record) => record.expected_revision,
        None => s.engine().map_err(err)?.world().scope_revision().1,
    };
    submit(s, operation, revision, caller, action)
}

fn advance(s: &mut Store, target: u64) -> Result<(), String> {
    loop {
        let engine = s.engine().map_err(err)?;
        let p = engine.timeline().ok_or("missing timeline")?.progress;
        if p.last_complete >= target {
            return Ok(());
        }
        let (_, revision) = engine.world().scope_revision();
        let op = CLOCK_BASE + s.committed_sequence();
        let next = p.target.unwrap_or(target);
        // Store funds a partial boundary at its original page width.
        let limit = s.continuation_status().map_err(err)?.map_or(256, |page| page.page_limit);
        submit(
            s,
            op,
            revision,
            SYSTEM,
            Action::Timeline {
                command: Timeline::Advance {
                    target: next,
                    limit,
                },
            },
        )?;
    }
}

fn close_day(s: &mut Store, day: u64, operation: u64) -> Result<(), String> {
    advance(s, day * DAY)?;
    // Store deduplicates the previous day's original road proof before issuing a new one.
    s.settle_town_market(operation)
        .map_err(err)?
        .model
        .map_err(|e| format!("day {day}: {e:?}"))?;
    Ok(())
}

fn refill(s: &mut Store, late: bool) -> Result<(), String> {
    let first = if late { LATE_DAY_ONE } else { EARLY_DAY_ONE };
    close_day(s, 1, first)?;
    close_day(s, 2, MARKET_BASE + 2)?;
    let start = if late { 3 * DAY - 30 } else { 2 * DAY };
    advance(s, start)?;
    apply(
        s,
        GENERATE,
        SYSTEM,
        Action::Boot {
            command: Boot::Start {
                facility: Facility::Generator,
                reverse_request: true,
            },
        },
    )?;
    if late {
        close_day(s, 3, MARKET_BASE + 3)?;
    }
    advance(s, start + 60)?;
    if !late {
        close_day(s, 3, MARKET_BASE + 3)?;
    }
    close_day(s, 4, MARKET_BASE + 4)
}

fn labor(s: &mut Store, op: u64, who: Caller, command: Work) -> Result<Receipt, String> {
    apply(s, op, who, Action::FacilityWork { command })
}

fn venue(s: &mut Store, op: u64, who: Caller, id: u64, command: Venue) -> Result<Receipt, String> {
    apply(
        s,
        op,
        who,
        Action::Venue {
            use_id: id,
            command,
        },
    )
}

fn enter(s: &mut Store, id: u64, accept: u64, arrival: u64, at: u64) -> Result<u64, String> {
    let receipt = venue(s, accept, OWNER, id, Venue::Accept)?;
    let token = receipt.created_tokens[0]
        .ok_or("missing reserved venue token")?
        .number;
    venue(
        s,
        arrival,
        SYSTEM,
        id,
        Venue::Enter {
            event_id: arrival,
            token_number: token,
            occurred_at: at,
        },
    )?;
    Ok(token)
}

fn service_start(s: &mut Store) -> Result<(), String> {
    // A completed day remains authoritative when this command resumes from its WAL.
    let settled = s
        .engine()
        .map_err(err)?
        .world()
        .view()
        .town
        .ok_or("missing town")?
        .state
        .settled_day;
    for day in (settled + 1)..=30 {
        close_day(s, day, MARKET_BASE + day)?;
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
    let token = enter(s, 1591, FIRST_ACCEPT, FIRST_ENTER, DUE)?;
    labor(
        s,
        BEGIN,
        SYSTEM,
        Work::Begin {
            contract_id: CONTRACT,
        },
    )?;
    advance(s, PARTIAL)?;
    labor(
        s,
        STOP,
        WORKER,
        Work::Stop {
            contract_id: CONTRACT,
        },
    )?;
    labor(
        s,
        PART_PAY,
        OWNER,
        Work::Pay {
            contract_id: CONTRACT,
            cents: 1000,
        },
    )?;
    venue(
        s,
        FIRST_EXIT,
        SYSTEM,
        1591,
        Venue::SafeExit {
            event_id: FIRST_EXIT,
            token_number: token,
            occurred_at: PARTIAL,
        },
    )?;
    Ok(())
}

fn service_resume(s: &mut Store) -> Result<(), String> {
    advance(s, REENTRY)?;
    let token = enter(s, 1593, SECOND_ACCEPT, SECOND_ENTER, REENTRY)?;
    labor(
        s,
        RESUME,
        SYSTEM,
        Work::Resume {
            contract_id: CONTRACT,
            use_id: 1593,
        },
    )?;
    advance(s, FINISH)?;
    venue(
        s,
        SECOND_EXIT,
        SYSTEM,
        1593,
        Venue::SafeExit {
            event_id: SECOND_EXIT,
            token_number: token,
            occurred_at: FINISH,
        },
    )?;
    labor(
        s,
        RESTORE,
        OWNER,
        Work::Restore {
            contract_id: CONTRACT,
        },
    )?;
    labor(
        s,
        FINAL_PAY,
        OWNER,
        Work::Pay {
            contract_id: CONTRACT,
            cents: 7800,
        },
    )?;
    let reservation = apply(
        s,
        RESERVE,
        WORKER,
        Action::ReserveCapacity {
            resource: 81,
            units: 2,
        },
    )?;
    let token = reservation.created_tokens[0].ok_or("missing equipment reservation")?;
    apply(s, OCCUPY, WORKER, Action::OccupyCapacity { token })?;
    apply(s, RELEASE, WORKER, Action::ReleaseCapacity { token })?;
    Ok(())
}

fn committed(s: &mut Store, op: u64) -> Result<bool, String> {
    match s.receipt(op).map_err(err)? {
        Some(record) => record
            .outcome
            .map(|_| true)
            .map_err(|e| format!("operation {op}: {e:?}")),
        None => Ok(false),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Phase {
    Commissioned,
    Refilled,
    Paused,
    Restored,
    Settled,
    Refilling,
    Operated,
    Outage,
    Staffed,
    Servicing,
    BackInUse,
    CycleClosed,
}

struct Progress {
    phase: Phase,
    choice: Option<&'static str>,
    renewal: Option<&'static str>,
    ordered: bool,
    short: bool,
}

impl Progress {
    fn read(s: &mut Store) -> Result<Self, String> {
        let choice = if committed(s, EARLY_DAY_ONE)? {
            Some("on-time")
        } else if committed(s, LATE_DAY_ONE)? {
            Some("late")
        } else {
            None
        };
        let renewal = if committed(s, renewal::ON_TIME)? {
            Some("on-time")
        } else if committed(s, renewal::LATE)? {
            Some("late")
        } else {
            None
        };
        let ordered = committed(s, second_service::ORDER)?;
        let supplied = committed(s, second_service::RECEIVE)?;
        let raw = s
            .engine()
            .map_err(err)?
            .world()
            .view()
            .stocks
            .iter()
            .find(|r| r.id == 15)
            .ok_or("missing material")?
            .quantity
            .value();
        let at = s
            .engine()
            .map_err(err)?
            .timeline()
            .ok_or("missing timeline")?
            .progress
            .last_complete;
        let phase = if committed(s, MARKET_BASE + 61)? {
            Phase::CycleClosed
        } else if committed(s, second_service::RELEASE)? {
            Phase::BackInUse
        } else if at >= second_service::PARTIAL && committed(s, second_service::START)? {
            Phase::Servicing
        } else if committed(s, second_service::ENTER)? {
            Phase::Staffed
        } else if committed(s, second_service::SUSPEND)? {
            Phase::Outage
        } else if committed(s, MARKET_BASE + 37)? {
            Phase::Operated
        } else if committed(s, renewal::THIRD_BATCH)? {
            Phase::Refilling
        } else if committed(s, MARKET_BASE + 31)? {
            Phase::Settled
        } else if committed(s, RELEASE)? {
            Phase::Restored
        } else if committed(s, FIRST_EXIT)? {
            Phase::Paused
        } else if committed(s, MARKET_BASE + 4)? {
            Phase::Refilled
        } else {
            Phase::Commissioned
        };
        Ok(Self {
            phase,
            choice,
            renewal,
            ordered,
            short: !supplied && raw < 25,
        })
    }

    fn next(&self) -> &'static [&'static str] {
        match self.phase {
            Phase::Commissioned => match self.choice {
                Some("on-time") => &["refill-on-time"],
                Some("late") => &["refill-late"],
                _ => &["refill-on-time", "refill-late"],
            },
            Phase::Refilled => &["service-start"],
            Phase::Paused => &["service-resume"],
            Phase::Restored => &["settle"],
            Phase::Settled => match self.renewal {
                Some("late") => &["renew-late"],
                Some("on-time") => &["renew-on-time"],
                _ => &["renew-on-time", "renew-late"],
            },
            Phase::Refilling => &["operate"],
            Phase::Operated => &["second-outage"],
            Phase::Outage => &["second-crew", "second-start"],
            Phase::Staffed if self.short && self.ordered => &["second-receive", "second-start"],
            Phase::Staffed if self.short => &["second-order", "second-start"],
            Phase::Staffed => &["second-start"],
            Phase::Servicing => &["second-finish"],
            Phase::BackInUse => &["close-cycle"],
            Phase::CycleClosed => &[],
        }
    }
}

fn status(s: &mut Store, p: &Progress) -> Result<Value, String> {
    let day3: Option<JournalRecord> = s.receipt(MARKET_BASE + 3).map_err(err)?;
    let prior = day3.map(|r| r.outcome).transpose().map_err(err)?;
    let cycle_market = [32, 36, 37]
        .into_iter()
        .map(|day| {
            let record = s.receipt(MARKET_BASE + day).map_err(err)?;
            Ok((
                day,
                record
                    .map(|r| r.outcome)
                    .transpose()
                    .map_err(err)?
                    .and_then(|r| r.town),
            ))
        })
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let engine = s.engine().map_err(err)?;
    let view = engine.world().view();
    let town = view.town.ok_or("missing town")?.state;
    let boot = view.boot.ok_or("missing generator")?;
    let work = view.facility_work.ok_or("missing maintenance contract")?;
    let timeline = engine.timeline().ok_or("missing timeline")?;
    let accounts: BTreeMap<_, _> = view.accounts.iter().map(|a| (a.id, a)).collect();
    let stocks: BTreeMap<_, _> = view.stocks.iter().map(|x| (x.id, x)).collect();
    let resources: BTreeMap<_, _> = engine
        .resources()
        .iter()
        .filter(|r| matches!(r.id, 81 | 1592))
        .map(|r| (r.id, r))
        .collect();
    let name = match p.phase {
        Phase::Commissioned => "commissioned",
        Phase::Refilled => "refilled",
        Phase::Paused => "service-paused",
        Phase::Restored => "service-restored",
        Phase::Settled => "settled",
        Phase::Refilling => "cycle2-refilling",
        Phase::Operated => "cycle2-operated",
        Phase::Outage => "second-outage",
        Phase::Staffed => "second-staffed",
        Phase::Servicing => "second-servicing",
        Phase::BackInUse => "second-back-in-use",
        Phase::CycleClosed => "cycle-closed",
    };
    Ok(json!({
        "phase": name,
        "next_commands": p.next(),
        "refill": p.choice,
        "renewal": p.renewal,
        "cycle2_market": cycle_market,
        "material_purchase": engine.maintenance_material_purchase().map_err(err)?,
        "second_material_short": (p.phase==Phase::Staffed).then_some(p.short),
        "renewed_payroll": timeline.payroll.iter().find(|r|r.spec.id==23),
        "game_seconds": timeline.progress.last_complete,
        "world": view.scope.world(),
        "branch": view.scope.branch(),
        "sequence": s.committed_sequence(),
        "state_hash": s.state_hash().map_err(err)?,
        "town_day": town.settled_day,
        "last_sales": town.last_summary.actual_sales,
        "last_freight": town.last_summary.freight,
        "tax": town.tax_cursors.as_slice().first(),
        "capital": engine.asset_capital_summary(),
        "maintenance": engine.maintenance_summary(),
        "labor": work.records.iter().flatten().find(|r| r.id == CONTRACT),
        "stocks": stocks,
        "accounts": accounts,
        "resources": resources,
        "generator": boot.jobs[1],
        "boot_fees": boot.fees,
        "boot_exports": boot.exports,
        "boot_exported_basis": boot.exported_basis,
        "day3": prior.and_then(|receipt| receipt.town),
        "day3_operation": prior.map(|receipt| receipt.operation_id),
        "day3_proof": day3.and_then(|record| record.actions[0]),
        "road_proof": town.last_transport,
        "payroll": timeline.payroll.first(),
        "service": engine.service_needs_summary(),
        "housing": view.housing
    }))
}

pub(super) fn run(args: &[String]) -> Result<Value, String> {
    if let [_, _, path, group, cmd] = args {
        if group == "next-production" { return next_production::run(Path::new(path),cmd); }
        if group == "third-service" { return third_service::run(Path::new(path),cmd); }
    }
    if let [_, _, path, group, steps @ ..] = args {
        if group == "demand-refill" { return demand_refill::run(Path::new(path),steps); }
        if group == "commute" {
            return commute::run(Path::new(path), steps);
        }
    }
    let [_, _, path, command] = args else {
        return Err("usage: finite-city WORLD init|status|refill-on-time|refill-late|service-start|service-resume|settle|renew-on-time|renew-late|operate|second-outage|second-crew|second-order|second-receive|second-start|second-finish|close-cycle|run-on-time|run-late|equipment-status|water-status|market-status|commute STEP|third-service STEP|next-production STEP|demand-refill [93|95] STEP (see docs/jprod-day61-integration.md)".into());
    };
    let cmd = command.as_str();
    let path = Path::new(path);
    if cmd == "equipment-status" || shared_equipment::COMMANDS.contains(&cmd) {
        let mut city = Store::open(path, RULES).map_err(err)?;
        return shared_equipment::run(&mut city, cmd);
    }
    if market::COMMANDS.contains(&cmd) {
        let mut city = Store::open(path, RULES).map_err(err)?;
        return market::execute(&mut city, cmd);
    }
    if water::COMMANDS.contains(&cmd) {
        let mut city = Store::open(path, RULES).map_err(err)?;
        return water::execute(&mut city, cmd);
    }
    if !matches!(
        cmd,
        "init"
            | "status"
            | "refill-on-time"
            | "refill-late"
            | "service-start"
            | "service-resume"
            | "settle"
            | "renew-on-time"
            | "renew-late"
            | "operate"
            | "second-outage"
            | "second-crew"
            | "second-order"
            | "second-receive"
            | "second-start"
            | "second-finish"
            | "close-cycle"
            | "run-on-time"
            | "run-late"
    ) {
        return Err(format!("unknown command {cmd}"));
    }
    let continuous = matches!(cmd, "run-on-time" | "run-late");
    let mut s = if cmd == "init" || continuous {
        opening::create(path, RULES)?
    } else {
        Store::open(path, RULES).map_err(err)?
    };
    if s.engine().map_err(err)?.maintenance_summary().is_none() {
        return Err("initialization incomplete; repeat init".into());
    }
    if continuous {
        let late = cmd == "run-late";
        let selection = if late { "late" } else { "on-time" };
        loop {
            let p = Progress::read(&mut s)?;
            if [p.choice, p.renewal]
                .into_iter()
                .flatten()
                .any(|c| c != selection)
            {
                return Err(format!("saved choices conflict with {cmd}"));
            }
            let action = match p.phase {
                Phase::CycleClosed => return status(&mut s, &p),
                Phase::Commissioned if late => "refill-late",
                Phase::Settled if late => "renew-late",
                _ => p.next()[0],
            };
            execute_step(&mut s, &p, action)?;
        }
    }
    let p = Progress::read(&mut s)?;
    if matches!(cmd, "init" | "status") {
        return status(&mut s, &p);
    }
    execute_step(&mut s, &p, cmd)?;
    let p = Progress::read(&mut s)?;
    status(&mut s, &p)
}

fn execute_step(s: &mut Store, p: &Progress, cmd: &str) -> Result<(), String> {
    if (cmd == "refill-late" && p.choice == Some("on-time"))
        || (cmd == "refill-on-time" && p.choice == Some("late"))
    {
        return Err(format!(
            "refill already chosen: {}",
            p.choice.unwrap_or_default()
        ));
    }
    if (cmd == "renew-late" && p.renewal == Some("on-time"))
        || (cmd == "renew-on-time" && p.renewal == Some("late"))
    {
        return Err("second-cycle renewal already chosen".into());
    }
    let done = match cmd {
        "refill-on-time" | "refill-late" => p.phase >= Phase::Refilled,
        "service-start" => p.phase >= Phase::Paused,
        "service-resume" => p.phase >= Phase::Restored,
        "settle" => p.phase >= Phase::Settled,
        "renew-on-time" | "renew-late" => p.phase >= Phase::Refilling,
        "operate" => p.phase >= Phase::Operated,
        "second-outage" => p.phase >= Phase::Outage,
        "second-crew" => p.phase >= Phase::Staffed,
        "second-order" => p.ordered,
        "second-receive" => p.ordered && !p.short,
        "second-start" => p.phase >= Phase::Servicing,
        "second-finish" => p.phase >= Phase::BackInUse,
        "close-cycle" => p.phase >= Phase::CycleClosed,
        _ => false,
    };
    if done {
        return Ok(());
    }
    if !p.next().contains(&cmd) {
        return Err(format!(
            "out of order: {cmd}; available: {}",
            p.next().join(", ")
        ));
    }
    match cmd {
        "refill-on-time" | "refill-late" => refill(s, cmd == "refill-late")?,
        "service-start" => service_start(s)?,
        "service-resume" => service_resume(s)?,
        "renew-on-time" | "renew-late" => renewal::start(s, cmd == "renew-late")?,
        "operate" => renewal::finish(s, p.renewal == Some("late"))?,
        "second-outage" => second_service::outage(s)?,
        "second-crew" => second_service::crew(s)?,
        "second-order" => second_service::order(s)?,
        "second-receive" => second_service::receive(s)?,
        "second-start" => second_service::start(s, p)?,
        "second-finish" => second_service::finish(s)?,
        "close-cycle" => close_day(s, 61, MARKET_BASE + 61)?,
        "settle" => close_day(s, 31, MARKET_BASE + 31)?,
        _ => unreachable!(),
    }
    s.checkpoint().map_err(err)?;
    Ok(())
}
