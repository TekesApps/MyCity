//! The registered household's trip to its dated electrical maintenance shifts on the finite WALK graph.
mod assets;
mod route;

use crate::{
    assembly::World,
    facility_authority as facility, member_activity as members,
    transaction::{Action, Caller, JournalRecord, TxError},
    venue_runtime::Command as Venue,
};
use route::WalkRoute;
use serde::{Deserialize, Serialize};

pub const UNIT: u64 = 71;
pub const VENUE: u64 = 1591;
pub const HOME_GATE: u32 = 11;
pub const WORK_GATE: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    HomeGate,
    Residence,
    Workplace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Register {
        authority: Authority,
        asset: u64,
        entrance: u32,
    },
    Depart {
        shift: u64,
    },
    EndMissedTrip {
        shift: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub operation: u64,
    pub at: u64,
    pub actor: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    pub shift: u64,
    pub starts: u64,
    pub ends: u64,
    pub departure: Stamp,
    pub earliest_arrival: u64,
    pub activity: u64,
    pub route: WalkRoute,
    pub arrival: Option<Stamp>,
    pub missed: Option<Stamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub profile_sha256: [u8; 32],
    pub unit: u64,
    pub lease: u32,
    pub household: u32,
    pub venue: u64,
    pub home_entrance: u32,
    pub work_entrance: u32,
    pub permit_version: u64,
    pub signatures: [Option<Stamp>; 3],
    pub trip: Option<Trip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub followup_trip: Option<Trip>,
}

impl Authority {
    fn registration(self) -> Command {
        let (asset, entrance) = if self == Self::Workplace {
            (VENUE, WORK_GATE)
        } else {
            (UNIT, HOME_GATE)
        };
        Command::Register {
            authority: self,
            asset,
            entrance,
        }
    }
}

fn authority(index: usize) -> Authority {
    [
        Authority::HomeGate,
        Authority::Residence,
        Authority::Workplace,
    ][index]
}

fn terms(world: &World) -> Result<crate::facility_work::Contract, TxError> {
    world
        .facility_work
        .as_deref()
        .and_then(|f| {
            f.state.opening().contracts.iter().flatten().find(|c| {
                c.venue_use_id == VENUE
                    && c.role == crate::facility_work::Role::ElectricalMaintenance
            })
        })
        .copied()
        .ok_or(TxError::InvalidOperation)
}

fn binding(world: &World, op: u64) -> Result<(State, [u32; 3], WalkRoute), TxError> {
    let c = terms(world)?;
    let (unit, occupant) =
        assets::residence(world, UNIT as u32, 7, c.members).ok_or(TxError::InvalidOperation)?;
    let venue = assets::venue_policy(world, VENUE).ok_or(TxError::Unauthorized)?;
    let route = route::walk(world, HOME_GATE, WORK_GATE, op, c.members)?;
    if unit.lease_id == 0
        || occupant != c.employee_account
        || venue.operator != c.employer_account
        || venue.owner != route.destination_owner
    {
        return Err(TxError::Unauthorized);
    }
    Ok((
        State {
            profile_sha256: route.profile_sha256,
            unit: UNIT,
            lease: unit.lease_id,
            household: unit.household_id,
            venue: VENUE,
            home_entrance: HOME_GATE,
            work_entrance: WORK_GATE,
            permit_version: venue.permit_version,
            signatures: [None; 3],
            trip: None,
            followup_trip: None,
        },
        [route.origin_owner, unit.owner_account, venue.owner],
        route,
    ))
}

fn duties(f: &facility::Runtime) -> [Option<crate::maintenance_authority::ServiceShift>; 2] {
    f.maintenance
        .as_deref()
        .and_then(|m| m.repair.as_deref())
        .map_or([None; 2], |r| [r.inspection_shift, r.followup_shift])
}

pub(crate) fn requires_arrival(world: &World, shift: u64) -> bool {
    world.facility_work.as_deref().is_some_and(|f| {
        duties(f)
            .into_iter()
            .flatten()
            .any(|d| d.operation == shift)
    })
}

pub(crate) fn prepare(
    world: &World,
    f: &mut facility::Runtime,
    ledger: &mut members::Ledger,
    cmd: Command,
    caller: Caller,
    op: u64,
    at: u64,
) -> Result<(), TxError> {
    let Caller::Account(actor) = caller else {
        return Err(TxError::Unauthorized);
    };
    let stamp = Stamp {
        actor,
        operation: op,
        at,
    };
    let (current, owners, route) = binding(world, op)?;
    let source = facility::member_source(f, ledger, op, at)?;
    let c = terms(world)?;
    let duties = duties(f);
    let s = f.commute.get_or_insert_with(|| Box::new(current.clone()));
    if (s.lease, s.permit_version, s.profile_sha256)
        != (
            current.lease,
            current.permit_version,
            current.profile_sha256,
        )
    {
        return Err(TxError::Unauthorized);
    }
    match cmd {
        Command::Register { authority, .. } => {
            let i = authority as usize;
            if authority.registration() != cmd || actor != owners[i] {
                return Err(TxError::Unauthorized);
            }
            if s.signatures[i].is_some()
                || (authority == Authority::Residence && s.signatures[0].is_none())
            {
                return Err(TxError::InvalidOperation);
            }
            s.signatures[i] = Some(stamp);
        }
        Command::Depart { shift } => {
            let (index, duty) = duties
                .into_iter()
                .enumerate()
                .find_map(|(index, duty)| duty.filter(|d| d.operation == shift).map(|d| (index, d)))
                .ok_or(TxError::InvalidOperation)?;
            if actor != c.employee_account || s.signatures.iter().any(Option::is_none) {
                return Err(TxError::Unauthorized);
            }
            let reserved = world.venue.as_deref().is_some_and(|v| {
                v.states.iter().any(|row| {
                    row.use_id == shift && row.status == crate::venue_capacity::UseStatus::Reserved
                })
            });
            if !reserved {
                return Err(TxError::Lease);
            }
            let slot = if index == 0 {
                &mut s.trip
            } else {
                &mut s.followup_trip
            };
            if slot.is_some() {
                return Err(TxError::InvalidOperation);
            }
            let earliest = at.checked_add(route.seconds).ok_or(TxError::Overflow)?;
            if earliest >= duty.ends {
                return Err(TxError::InvalidOperation);
            }
            let begin = ledger
                .prepare_begin(
                    source,
                    at,
                    shift,
                    members::Kind::Commute,
                    [Some(c.members), None],
                )
                .map_err(|_| TxError::InvalidOperation)?;
            *ledger = begin
                .into_next(ledger)
                .map_err(|_| TxError::InvalidOperation)?;
            *slot = Some(Trip {
                shift,
                starts: duty.starts,
                ends: duty.ends,
                departure: stamp,
                earliest_arrival: earliest,
                activity: source.ordinal,
                route,
                arrival: None,
                missed: None,
            });
        }
        Command::EndMissedTrip { shift } => {
            let t = s.trip_mut(shift).ok_or(TxError::InvalidOperation)?;
            if actor != c.employee_account || at < t.ends {
                return Err(TxError::Unauthorized);
            }
            finish(ledger, source, t)?;
            t.missed = Some(stamp);
        }
    }
    Ok(())
}

fn finish(ledger: &mut members::Ledger, source: members::Source, t: &Trip) -> Result<(), TxError> {
    if t.arrival.is_some() || t.missed.is_some() {
        return Err(TxError::InvalidOperation);
    }
    let end = ledger
        .prepare_settle(
            source,
            source.occurred_at,
            t.activity,
            t.shift,
            members::Kind::Commute,
            true,
        )
        .map_err(|_| TxError::InvalidOperation)?;
    *ledger = end
        .into_next(ledger)
        .map_err(|_| TxError::InvalidOperation)?;
    Ok(())
}

pub(crate) fn arrive(
    f: &mut facility::Runtime,
    l: &mut members::Ledger,
    shift: u64,
    op: u64,
    at: u64,
) -> Result<(), TxError> {
    let source = facility::member_source(f, l, op, at)?;
    let t = f
        .commute
        .as_deref_mut()
        .and_then(|s| s.trip_mut(shift))
        .ok_or(TxError::Unauthorized)?;
    if at < t.earliest_arrival || at < t.starts || at >= t.ends {
        return Err(TxError::Unauthorized);
    }
    finish(l, source, t)?;
    t.arrival = Some(Stamp {
        operation: op,
        at,
        actor: 0,
    });
    Ok(())
}

pub(crate) fn validate_members(s: Option<&State>, ledger: &members::Ledger) -> Result<(), TxError> {
    let mut rows = ledger
        .active()
        .iter()
        .filter(|a| a.kind == members::Kind::Commute);
    let trips = s
        .into_iter()
        .flat_map(|s| [s.trip, s.followup_trip])
        .flatten()
        .filter(|t| t.arrival.is_none() && t.missed.is_none());
    for t in trips {
        let a = rows.next().ok_or(TxError::InvalidOperation)?;
        if a.id != t.activity
            || a.owner != t.shift
            || a.start_operation_id != t.departure.operation
            || a.started != t.departure.at
            || a.members != [Some(t.route.members), None]
        {
            return Err(TxError::InvalidOperation);
        }
    }
    if rows.next().is_some() {
        return Err(TxError::InvalidOperation);
    }
    Ok(())
}

impl State {
    fn trip_mut(&mut self, shift: u64) -> Option<&mut Trip> {
        [&mut self.trip, &mut self.followup_trip]
            .into_iter()
            .filter_map(Option::as_mut)
            .find(|t| t.shift == shift)
    }

    pub(crate) fn arrived_by(&self, op: u64) -> bool {
        [self.trip, self.followup_trip]
            .into_iter()
            .flatten()
            .any(|t| t.arrival.is_some_and(|a| a.operation == op))
    }

    pub(crate) fn stamps(&self) -> [Option<Stamp>; 9] {
        let t = self.trip;
        [
            self.signatures[0],
            self.signatures[1],
            self.signatures[2],
            t.map(|v| v.departure),
            t.and_then(|v| v.arrival),
            t.and_then(|v| v.missed),
            self.followup_trip.map(|v| v.departure),
            self.followup_trip.and_then(|v| v.arrival),
            self.followup_trip.and_then(|v| v.missed),
        ]
    }

    pub(crate) fn check_receipt(
        &self,
        world: &World,
        i: usize,
        r: &JournalRecord,
    ) -> Result<(), TxError> {
        let stamp = self.stamps()[i].ok_or(TxError::InvalidOperation)?;
        let trip = if i < 6 { self.trip } else { self.followup_trip };
        let (base, owners, path) = binding(
            world,
            trip.map_or(stamp.operation, |t| t.departure.operation),
        )?;
        let mut expected = base;
        expected.signatures = self.signatures;
        expected.trip = self.trip;
        expected.followup_trip = self.followup_trip;
        if *self != expected || stamp.actor != r.actor {
            return Err(TxError::InvalidOperation);
        }
        let action = r.actions[0];
        let accepted = if i < 3 {
            r.actor == owners[i]
                && action
                    == Some(Action::Commute {
                        command: authority(i).registration(),
                    })
        } else {
            let t = trip.ok_or(TxError::InvalidOperation)?;
            let f = world
                .facility_work
                .as_deref()
                .ok_or(TxError::InvalidOperation)?;
            let duty = duties(f)[usize::from(i >= 6)].ok_or(TxError::InvalidOperation)?;
            if t.route != path
                || self.signatures.iter().any(Option::is_none)
                || (t.shift, t.starts, t.ends) != (duty.operation, duty.starts, duty.ends)
                || t.departure.at.checked_add(path.seconds) != Some(t.earliest_arrival)
                || t.earliest_arrival >= t.ends
            {
                return Err(TxError::InvalidOperation);
            }
            match (i - 3) % 3 {
                0 => {
                    r.actor == terms(world)?.employee_account
                        && action
                            == Some(Action::Commute {
                                command: Command::Depart { shift: t.shift },
                            })
                }
                1 => {
                    stamp.at >= t.earliest_arrival
                        && stamp.at >= t.starts
                        && stamp.at < t.ends
                        && t.missed.is_none()
                        && matches!(action,Some(Action::Venue{use_id,command:Venue::Enter{occurred_at,..}})if use_id==t.shift && occurred_at==stamp.at)
                }
                _ => {
                    r.actor == terms(world)?.employee_account
                        && stamp.at >= t.ends
                        && t.arrival.is_none()
                        && action
                            == Some(Action::Commute {
                                command: Command::EndMissedTrip { shift: t.shift },
                            })
                }
            }
        };
        if accepted {
            Ok(())
        } else {
            Err(TxError::InvalidOperation)
        }
    }
}

pub(crate) fn plan(world: &World, shift: Option<u64>, op: u64) -> Result<(u64, u64), TxError> {
    let f = world
        .facility_work
        .as_deref()
        .ok_or(TxError::InvalidOperation)?;
    if !f
        .commute
        .as_deref()
        .is_some_and(|s| s.signatures.iter().all(Option::is_some))
    {
        return Err(TxError::Unauthorized);
    }
    let shifts = duties(f);
    let shift = match shift {
        Some(id) => shifts.into_iter().flatten().find(|s| s.operation == id),
        None => shifts[0],
    }
    .ok_or(TxError::InvalidOperation)?;
    let (_, _, route) = binding(world, op)?;
    Ok((shift.starts, route.seconds))
}
