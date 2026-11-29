//! The second due service on the already commissioned asset.
use super::{
    advance, apply, close_day, enter, err, labor, venue, Action, Caller, Store, Venue, Work,
    CONTRACT, DAY, MARKET_BASE, OWNER, SYSTEM, WORKER,
};
use mycity_core::{course_completion::GroupResult, member_qualification::MemberRange};

pub(super) const DUE: u64 = 60 * DAY + super::opening::COMMISSION;
pub(super) const PARTIAL: u64 = DUE + 2161;
pub(super) const SUSPEND: u64 = 21_080_001;
pub(super) const CREW: u64 = 21_080_002;
const ACCEPT: u64 = 21_080_003;
pub(super) const ENTER: u64 = 21_080_004;
pub(super) const ORDER: u64 = 21_080_005;
pub(super) const RECEIVE: u64 = 21_080_006;
pub(super) const START: u64 = 21_080_007;
const EXIT: u64 = 21_080_008;
const PAY: u64 = 21_080_009;
const RESTORE: u64 = 21_080_010;
const RESERVE: u64 = 21_080_011;
const OCCUPY: u64 = 21_080_012;
pub(super) const RELEASE: u64 = 21_080_013;
pub(super) const NO_CREW: u64 = 21_080_014;
pub(super) const NO_MATERIAL: u64 = 21_080_015;

pub(super) fn outage(s: &mut Store) -> Result<(), String> {
    let settled = s
        .engine()
        .map_err(err)?
        .world()
        .view()
        .town
        .ok_or("missing town")?
        .state
        .settled_day;
    for day in settled + 1..=60 {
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
    Ok(())
}
pub(super) fn crew(s: &mut Store) -> Result<(), String> {
    labor(
        s,
        CREW,
        SYSTEM,
        Work::ConfirmElectricalCrew {
            contract_id: CONTRACT,
            members: MemberRange { start: 0, end: 4 },
            result: GroupResult::Pass,
        },
    )?;
    enter(s, CREW, ACCEPT, ENTER, DUE)?;
    Ok(())
}
pub(super) fn order(s: &mut Store) -> Result<(), String> {
    let quote = s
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
            quote_sha256: quote.sha256().map_err(err)?,
        },
    )?;
    Ok(())
}
pub(super) fn receive(s: &mut Store) -> Result<(), String> {
    labor(
        s,
        RECEIVE,
        Caller::Account(4),
        Work::ReceiveServiceMaterial {
            contract_id: CONTRACT,
            order_operation: ORDER,
        },
    )?;
    Ok(())
}
pub(super) fn start(s: &mut Store, p: &super::Progress) -> Result<(), String> {
    // A rejected ticket remains replayable. New authority or delivery starts a new request.
    let op = if p.phase < super::Phase::Staffed {
        NO_CREW
    } else if p.short {
        NO_MATERIAL
    } else {
        START
    };
    labor(
        s,
        op,
        SYSTEM,
        Work::Resume {
            contract_id: CONTRACT,
            use_id: CREW,
        },
    )?;
    advance(s, PARTIAL)?;
    Ok(())
}
pub(super) fn finish(s: &mut Store) -> Result<(), String> {
    let end = DUE + 3960;
    advance(s, end)?;
    let token = s
        .receipt(ACCEPT)
        .map_err(err)?
        .ok_or("missing venue acceptance")?
        .outcome
        .map_err(err)?
        .created_tokens[0]
        .ok_or("missing venue reservation")?;
    venue(
        s,
        EXIT,
        SYSTEM,
        CREW,
        Venue::SafeExit {
            event_id: EXIT,
            token_number: token.number,
            occurred_at: end,
        },
    )?;
    labor(
        s,
        PAY,
        OWNER,
        Work::Pay {
            contract_id: CONTRACT,
            cents: 8800,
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
    let token = apply(
        s,
        RESERVE,
        WORKER,
        Action::ReserveCapacity {
            resource: 81,
            units: 2,
        },
    )?
    .created_tokens[0]
        .ok_or("missing restored equipment")?;
    apply(s, OCCUPY, WORKER, Action::OccupyCapacity { token })?;
    apply(s, RELEASE, WORKER, Action::ReleaseCapacity { token })?;
    Ok(())
}
