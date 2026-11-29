//! D61 finite Boot cooling-water / electricity feedback on the city's original pools.
use super::{advance, apply, committed, err, Boot, Facility, Store, MARKET_BASE, SYSTEM};
use mycity_core::{
    boot::{Error as BootError, Job},
    transaction::{Action, Envelope, TxError},
};
use serde_json::{json, Value};

pub(super) const COMMANDS: [&str; 6] = [
    "water-status",
    "water-drain",
    "water-generate",
    "water-repump",
    "water-repump-fine",
    "water-finish",
];

const PUMPS: std::ops::RangeInclusive<u64> = 115_030_001..=115_030_004;
pub(super) const GENERATE: u64 = 115_030_005;
pub(super) const RESTART: u64 = 115_030_006;

fn start(facility: Facility) -> Action {
    Action::Boot {
        command: Boot::Start {
            facility,
            reverse_request: false,
        },
    }
}

fn jobs(s: &Store) -> Result<[Job; 2], String> {
    Ok(s.engine()
        .map_err(err)?
        .world()
        .view()
        .boot
        .ok_or("missing Boot provider")?
        .jobs)
}

fn pump_trial(s: &mut Store, op: u64) -> Result<Result<super::Receipt, TxError>, String> {
    let (scope, now) = s.engine().map_err(err)?.world().scope_revision();
    let revision = s
        .receipt(op)
        .map_err(err)?
        .map_or(now, |r| r.expected_revision);
    let env = Envelope {
        world: scope.world(),
        branch: scope.branch(),
        operation_id: op,
        expected_revision: revision,
        actions: vec![start(Facility::Pump)],
    };
    Ok(s.execute(SYSTEM, env).map_err(err)?.model)
}

pub(super) fn shortage(s: &mut Store) -> Result<Option<u64>, String> {
    for op in PUMPS {
        if s.receipt(op)
            .map_err(err)?
            .is_some_and(|r| r.outcome == Err(TxError::Boot(BootError::Input)))
        {
            return Ok(Some(op));
        }
    }
    Ok(None)
}

pub(super) fn execute(s: &mut Store, command: &str) -> Result<Value, String> {
    if !committed(s, MARKET_BASE + 61)? {
        return Err("water operations require the completed day 61 settlement".into());
    }
    match command {
        "water-drain" => {
            // Four requested pump runs represent 400 Wh of demand. Replay uses the original
            // envelope, including for the first refusal. A later trial proves its predecessor finished.
            for op in PUMPS {
                match pump_trial(s, op)? {
                    Ok(_) if op < *PUMPS.end() && s.receipt(op + 1).map_err(err)?.is_some() => {
                        continue
                    }
                    Ok(_) => {
                        let due = jobs(s)?[0].due;
                        advance(s, due)?;
                    }
                    Err(TxError::Boot(BootError::Input)) => break,
                    Err(e) => return Err(format!("pump admission {op}: {e:?}")),
                }
            }
        }
        "water-generate" => {
            if committed(s, super::market::SHORT_CLOCK)? {
                return Err("the market choice to keep the pump short is already recorded".into());
            }
            if shortage(s)?.is_none() {
                return Err(
                    "complete the pump demand and establish its input refusal first".into(),
                );
            }
            apply(s, GENERATE, SYSTEM, start(Facility::Generator))?;
            let due = jobs(s)?[1].due;
            advance(s, due - mycity_core::boot::SECONDS / 2)?;
        }
        "water-repump" | "water-repump-fine" => {
            if !committed(s, GENERATE)? {
                return Err("start the generator before retrying pump service".into());
            }
            let due = jobs(s)?[1].due;
            if command == "water-repump-fine" {
                let current = s
                    .engine()
                    .map_err(err)?
                    .timeline()
                    .ok_or("missing timeline")?
                    .progress
                    .last_complete;
                for second in current + 1..=due {
                    advance(s, second)?;
                }
            } else {
                advance(s, due)?;
            }
            apply(s, RESTART, SYSTEM, start(Facility::Pump))?;
        }
        "water-finish" => {
            if !committed(s, RESTART)? {
                return Err("start the recovered pump before finishing".into());
            }
            let due = jobs(s)?[0].due;
            advance(s, due)?;
        }
        "water-status" => {}
        _ => return Err(format!("unknown water command {command}")),
    }
    if command != "water-status" && s.checkpoint_status().map_err(err)?.wal_bytes != 0 {
        s.checkpoint().map_err(err)?;
    }
    let mut tickets = Vec::new();
    for op in *PUMPS.start()..=RESTART {
        if let Some(r) = s.receipt(op).map_err(err)? {
            tickets.push(json!(r));
        }
    }
    let engine = s.engine().map_err(err)?;
    let view = engine.world().view();
    let b = view.boot.ok_or("missing Boot provider")?;
    let stocks: Vec<_> = view
        .stocks
        .iter()
        .filter(|x| b.stocks.contains(&x.id))
        .collect();
    let accounts: Vec<_> = view
        .accounts
        .iter()
        .filter(|x| x.id == b.operator || x.id == b.contractor)
        .collect();
    let resources: Vec<_> = engine
        .resources()
        .iter()
        .filter(|x| b.resources.contains(&x.id))
        .collect();
    Ok(
        json!({"clock": b.time, "fees": b.fees, "fuel_used": b.fuel_used,
        "jobs": b.jobs, "stocks": stocks, "accounts": accounts, "resources": resources,
        "operations": tickets, "sequence": s.committed_sequence()}),
    )
}
