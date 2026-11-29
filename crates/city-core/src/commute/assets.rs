//! Resolve the current housing member range and venue permit.
use crate::{
    assembly::World, housing::HousingUnit, member_qualification::MemberRange,
    venue_capacity::VenuePolicy,
};

/// Select the current residence and prove that the whole scheduled range belongs to its household.
/// Ranges use the housing registration order, the same convention as validate_population.
pub(crate) fn residence(
    world: &World,
    unit_id: u32,
    household_id: u32,
    members: MemberRange,
) -> Option<(HousingUnit, u32)> {
    let housing = world.housing.as_deref()?;
    let unit = *housing
        .state
        .units()
        .iter()
        .find(|unit| unit.unit_id == unit_id && unit.household_id == household_id)?;
    let mut start = 0u64;
    for household in housing.opening.households.iter() {
        let end = start + u64::from(household.people);
        if household.household_id == household_id {
            return (start <= members.start && members.start < members.end && members.end <= end)
                .then_some((unit, household.account));
        }
        start = end;
    }
    None
}

/// Current venue ownership and permit, for the venue referred to by the actual scheduled use.
pub(crate) fn venue_policy(world: &World, venue_id: u64) -> Option<VenuePolicy> {
    world
        .venue
        .as_deref()?
        .policies
        .iter()
        .find(|policy| policy.venue_id == venue_id && policy.open && !policy.revoked)
        .copied()
}
