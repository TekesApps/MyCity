//! A shift journey has its own reservation period. Its WALK result grants no
//! additional capacity in the Town market's repeat-fixed-daily allocation.
use crate::{
    assembly::World,
    member_qualification::MemberRange,
    transaction::TxError,
    transport::{OdDemand, Opening},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const PROFILE: &[u8] = include_bytes!("../../../../fixtures/finite-city-scenario-transport.json");
// city-map::traffic_adapter::WALK_MODE_MASK. Core does not depend on city-map.
const WALK: u8 = 1;

#[derive(Deserialize)]
struct FiniteProfile {
    world_id: u64,
    branch_id: u64,
    market_profile_id: u32,
    opening: Opening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WalkRoute {
    pub profile_sha256: [u8; 32],
    pub input_fingerprint: [u8; 32],
    pub origin: u32,
    pub destination: u32,
    pub origin_owner: u32,
    pub destination_owner: u32,
    pub members: MemberRange,
    pub edges: [u32; 2],
    pub capacity_people: u32,
    pub seconds: u64,
}

/// For the finite v1 graph without any spatial permission catalog or project epochs.
/// The host must select this path only for that unchanged graph. Each of its
/// two distinct WALK entrances has exactly one route to the other, via two edges.
pub(crate) fn walk(
    world: &World,
    origin: u32,
    destination: u32,
    operation: u64,
    members: MemberRange,
) -> Result<WalkRoute, TxError> {
    let town = world.town.as_ref().ok_or(TxError::InvalidOperation)?;
    let profile_sha256: [u8; 32] = Sha256::digest(PROFILE).into();
    if town.profile.transport_allocation_sha256 != profile_sha256 {
        return Err(TxError::InvalidOperation);
    }
    let profile: FiniteProfile =
        serde_json::from_slice(PROFILE).map_err(|_| TxError::InvalidOperation)?;
    let (scope, _) = world.scope_revision();
    if (scope.world(), scope.branch(), town.profile.id)
        != (
            profile.world_id,
            profile.branch_id,
            profile.market_profile_id,
        )
    {
        return Err(TxError::InvalidOperation);
    }

    let mut opening = profile.opening;
    let people = members
        .end
        .checked_sub(members.start)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(TxError::InvalidOperation)?;
    opening.demands = vec![OdDemand {
        source_id: operation,
        origin_entrance: origin,
        destination_entrance: destination,
        mode: WALK,
        people,
    }];
    let assignment = opening.assign().map_err(|_| TxError::InvalidOperation)?;
    let [path] = assignment.path_receipts.as_slice() else {
        return Err(TxError::InvalidOperation);
    };
    if path.people != people {
        return Err(TxError::InvalidOperation);
    }
    let edges: [u32; 2] = path
        .edge_ids
        .as_slice()
        .try_into()
        .map_err(|_| TxError::InvalidOperation)?;
    let mut capacity_people = u32::MAX;
    let mut seconds = 0u64;
    for edge in edges {
        let flow = assignment
            .edge_flows
            .iter()
            .find(|flow| flow.edge_id == edge)
            .ok_or(TxError::InvalidOperation)?;
        capacity_people = capacity_people.min(flow.capacity_people);
        seconds = seconds
            .checked_add(flow.cost_seconds)
            .ok_or(TxError::Overflow)?;
    }
    let owner = |id| {
        opening
            .entrances
            .iter()
            .find(|row| row.id == id)
            .map(|row| row.owner)
            .ok_or(TxError::InvalidOperation)
    };
    Ok(WalkRoute {
        profile_sha256,
        input_fingerprint: assignment.input_fingerprint,
        origin,
        destination,
        origin_owner: owner(origin)?,
        destination_owner: owner(destination)?,
        members,
        edges,
        capacity_people,
        seconds,
    })
}
