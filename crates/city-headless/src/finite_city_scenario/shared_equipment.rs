//! Two existing accounts use the repaired operating capacity on their own tokens.
use super::{err, Action, Caller, Envelope, Store};
use mycity_core::transaction::{CapacityToken, TxError};
use serde_json::{json, Value};

const BASE: u64 = 21_090_001;
pub(super) const COMMANDS: [&str; 8] = [
    "equipment-owner-reserve",
    "equipment-owner-enter",
    "equipment-check-capacity",
    "equipment-check-authority",
    "equipment-worker-reserve",
    "equipment-worker-enter",
    "equipment-owner-exit",
    "equipment-worker-exit",
];

fn denial(step: usize) -> Option<TxError> {
    match step {
        2 => Some(TxError::Capacity),
        3 => Some(TxError::Unauthorized),
        _ => None,
    }
}

fn token(s: &mut Store, reserve_step: usize) -> Result<CapacityToken, String> {
    s.receipt(BASE + reserve_step as u64)
        .map_err(err)?
        .ok_or("missing equipment reservation")?
        .outcome
        .map_err(err)?
        .created_tokens[0]
        .ok_or("equipment reservation has no token".into())
}

pub(super) fn run(s: &mut Store, cmd: &str) -> Result<Value, String> {
    let closed = s
        .receipt(super::MARKET_BASE + 61)
        .map_err(err)?
        .ok_or("close day 61 before sharing the equipment")?;
    closed.outcome.map_err(err)?;
    let engine = s.engine().map_err(err)?;
    let project = engine
        .world()
        .construction_project()
        .ok_or("missing equipment project")?;
    let maintenance = engine
        .maintenance_summary()
        .ok_or("missing maintenance history")?;
    if project.id != 7
        || project.operating_resource != 81
        || project.operating_units != 2
        || !project.operating_published
        || maintenance.project != project.id
        || maintenance.services_completed != 2
        || maintenance.suspended
        || maintenance.due != Some(false)
    {
        return Err("expected the original commissioned and twice-serviced equipment".into());
    }
    // Resolve the second participant from their actual post-repair use of this pool.
    let history = s
        .receipt(super::second_service::RELEASE)
        .map_err(err)?
        .ok_or("missing original second-service use")?;
    history.outcome.map_err(err)?;
    let worker = history.actor;
    if worker == 0 || worker == project.owner {
        return Err("second-service ticket has no independent account user".into());
    }
    let resource = project.operating_resource;
    if cmd != "equipment-status" {
        let step = COMMANDS
            .iter()
            .position(|&name| name == cmd)
            .ok_or("unknown equipment command")?;
        let operation_id = BASE + step as u64;
        // Diagnostic refusals are optional. Each real operation requires only the
        // reservation or use that grants its business authority.
        let prerequisite = match step {
            0 => None,
            1 => Some(0),
            2..=4 => Some(1),
            5 => Some(4),
            6 | 7 => Some(5),
            _ => unreachable!(),
        };
        if let Some(previous) = prerequisite {
            if !super::committed(s, BASE + previous as u64)? {
                return Err(format!("run {} first", COMMANDS[previous]));
            }
        }
        let (actor, action) = match step {
            0 => (
                project.owner,
                Action::ReserveCapacity { resource, units: 1 },
            ),
            1 => (
                project.owner,
                Action::OccupyCapacity {
                    token: token(s, 0)?,
                },
            ),
            2 => (worker, Action::ReserveCapacity { resource, units: 2 }),
            3 => (
                worker,
                Action::OccupyCapacity {
                    token: token(s, 0)?,
                },
            ),
            4 => (worker, Action::ReserveCapacity { resource, units: 1 }),
            5 => (
                worker,
                Action::OccupyCapacity {
                    token: token(s, 4)?,
                },
            ),
            6 => (
                project.owner,
                Action::ReleaseCapacity {
                    token: token(s, 0)?,
                },
            ),
            7 => (
                worker,
                Action::ReleaseCapacity {
                    token: token(s, 4)?,
                },
            ),
            _ => unreachable!(),
        };
        let old = s.receipt(operation_id).map_err(err)?;
        let (scope, revision) = s.engine().map_err(err)?.world().scope_revision();
        let result = s
            .execute(
                Caller::Account(actor),
                Envelope {
                    world: scope.world(),
                    branch: scope.branch(),
                    operation_id,
                    expected_revision: old.map_or(revision, |r| r.expected_revision),
                    actions: vec![action],
                },
            )
            .map_err(err)?
            .model;
        if result.err() != denial(step) {
            return Err(format!(
                "{cmd}: expected {:?}, got {result:?}",
                denial(step)
            ));
        }
        if old.is_none() || s.checkpoint_status().map_err(err)?.wal_bytes != 0 {
            s.checkpoint().map_err(err)?;
        }
    }
    let mut tickets = Vec::new();
    for i in 0..COMMANDS.len() {
        if let Some(ticket) = s.receipt(BASE + i as u64).map_err(err)? {
            tickets.push(ticket);
        }
    }
    let engine = s.engine().map_err(err)?;
    let pool = engine
        .resources()
        .iter()
        .find(|r| r.id == resource)
        .ok_or("missing equipment pool")?;
    let view = engine.world().view();
    Ok(json!({
        "project": project.id, "owner_account": project.owner, "prior_user_account": worker,
        "prior_use_operation": history.operation_id, "resource": pool, "tickets": tickets,
        "accounts": view.accounts, "stocks": view.stocks, "capital": engine.asset_capital_summary(),
        "maintenance": maintenance, "sequence": s.committed_sequence(), "state_hash": s.state_hash().map_err(err)?,
    }))
}
