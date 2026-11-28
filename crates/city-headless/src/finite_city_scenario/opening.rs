//! The finite repair opening with the original open-road Town allocation.
use super::{advance, apply, err};
use mycity_core::{
    boot::{Command as BootCommand, Facility},
    construction::{EngineCommand as Construction, GateDecision, OPERATION_PREFIX},
    housing::{genesis_lease_offer_sha256, GenesisLeaseOffer},
    service_delivery_authority::{Command as Delivery, Motion},
    timeline::{Command as Timeline, PayrollSpec},
    transaction::{Action, Caller, Resource},
    units::GameTime,
};
use mycity_storage::Store;
use serde::Deserialize;
use std::path::Path;

// The household, project, plant, and repair-site facts come from #159's
// retained repair_input(). Town and its spatial inputs come from the original
// #21 on-time refill scenario with open roads. Police keeps its own graph.
const OPENING: &[u8] = include_bytes!("../../../../fixtures/finite-city-scenario-opening.json");
const SPATIAL: &[u8] = include_bytes!("../../../../fixtures/finite-city-scenario-spatial.json");
const TRANSPORT: &[u8] = include_bytes!("../../../../fixtures/finite-city-scenario-transport.json");
const HEIGHTMAP: &[u8] = include_bytes!("../../../../fixtures/terrain/m0-flat16.png");
pub(super) const COMMISSION: u64 = 61_200;
const PROJECT: u64 = 7;
const OPENING_OPERATIONS: u64 = 10_000_000;
const CONSTRUCTION_EFFECTS: u64 = OPERATION_PREFIX | (PROJECT << 32);

// Read the selectors for the opening commands from their admitted sources.
// Store authenticates the complete opening, including these offers and specs.
#[derive(Deserialize)]
struct OpeningCommands {
    housing: HousingOffers,
    payroll_members: PayrollBindings,
}

#[derive(Deserialize)]
struct HousingOffers {
    lease_offers: [GenesisLeaseOffer; 1],
}

#[derive(Deserialize)]
struct PayrollBindings {
    bindings: [PayrollBinding; 1],
}

#[derive(Deserialize)]
struct PayrollBinding {
    spec: PayrollSpec,
}

pub(super) fn create(world: &Path, rules: &str) -> Result<Store, String> {
    let mut store = if world.try_exists().map_err(err)? {
        Store::open(world, rules)
            .map_err(|e| format!("open finite city at {}: {e:?}", world.display()))?
    } else {
        let resources = [
            (1001, 1),
            (1002, 1),
            (1003, 1),
            (2101, 1),
            (2102, 1),
            (3101, 1),
            (3102, 1),
            (80, 1),
            (81, 0),
            (82, 10),
            (1592, 4),
        ]
        .into_iter()
        .map(|(id, capacity)| Resource::new(id, capacity))
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
        Store::create_spatial_with_transport_allocation_profile(
            world,
            OPENING,
            resources,
            rules,
            (SPATIAL, HEIGHTMAP),
            TRANSPORT,
        )
        .map_err(|e| {
            format!(
                "create finite city at {}: {e:?}; preserve the directory and reopen it to resolve publication",
                world.display()
            )
        })?
    };
    if let Some(maintenance) = store.engine().map_err(err)?.maintenance_summary() {
        if maintenance.project == PROJECT
            && maintenance.commission_operation == CONSTRUCTION_EFFECTS | 4
            && maintenance.commissioned_at == COMMISSION
        {
            return Ok(store);
        }
        return Err("finite city has a different project commissioning receipt".into());
    }

    let commands: OpeningCommands = serde_json::from_slice(OPENING).map_err(err)?;
    let [offer] = commands.housing.lease_offers;
    let [PayrollBinding { spec }] = commands.payroll_members.bindings;
    let enable = Action::Timeline {
        command: Timeline::Enable,
    };
    let lease = Action::HousingLease {
        offer_id: offer.offer_id,
        offer_sha256: genesis_lease_offer_sha256(offer),
    };
    let payroll = Action::Timeline {
        command: Timeline::AddPayroll { spec },
    };
    let opening_actions = [
        (Caller::System, enable),
        (Caller::Account(offer.tenant_account), lease),
        (Caller::System, payroll),
        (
            Caller::Account(7),
            Action::Construction {
                command: Construction::File,
            },
        ),
        (
            Caller::Account(2),
            Action::Construction {
                command: Construction::DecideGate {
                    gate_id: 1,
                    decision: GateDecision::Accepted,
                    evidence_id: 11,
                },
            },
        ),
        (
            Caller::Account(1),
            Action::Construction {
                command: Construction::DecideGate {
                    gate_id: 2,
                    decision: GateDecision::Accepted,
                    evidence_id: 12,
                },
            },
        ),
        (
            Caller::Account(7),
            Action::Construction {
                command: Construction::Prepare,
            },
        ),
    ];
    for (offset, (caller, action)) in opening_actions.into_iter().enumerate() {
        apply(
            &mut store,
            OPENING_OPERATIONS + offset as u64,
            caller,
            action,
        )?;
    }
    apply(
        &mut store,
        CONSTRUCTION_EFFECTS | 1,
        Caller::Account(7),
        Action::Construction {
            command: Construction::Start,
        },
    )?;

    for (offset, facility, target) in [(7, Facility::Pump, 60), (8, Facility::Generator, 120)] {
        apply(
            &mut store,
            OPENING_OPERATIONS + offset,
            Caller::System,
            Action::Boot {
                command: BootCommand::Start {
                    facility,
                    reverse_request: false,
                },
            },
        )?;
        advance(&mut store, target)?;
    }
    advance(&mut store, 28_800)?;
    apply(
        &mut store,
        OPENING_OPERATIONS + 9,
        Caller::Account(3),
        Action::ServiceDelivery {
            command: Delivery::Accept {
                household: 7,
                crew: 1,
            },
        },
    )?;
    advance(&mut store, 33_900)?;
    let finished_delivery = store
        .engine()
        .map_err(err)?
        .service_needs_summary()
        .and_then(|needs| needs.delivery)
        .is_some_and(|delivery| {
            delivery.trips.iter().any(|trip| {
                trip.household == 7 && trip.crew == 1 && trip.motion == Motion::Finished
            })
        });
    if !finished_delivery {
        return Err("finite city police delivery did not finish".into());
    }

    advance(&mut store, COMMISSION)?;
    for (effect, actor, command) in [
        (
            2,
            4,
            Construction::Work {
                at: GameTime::new(COMMISSION as i64).map_err(err)?,
                elapsed_seconds: COMMISSION as u32,
                worker_seconds: 28_800,
            },
        ),
        (3, 4, Construction::SubmitInspection),
        (
            4,
            1,
            Construction::AcceptInspection {
                inspector: 1,
                accepted: true,
            },
        ),
    ] {
        apply(
            &mut store,
            CONSTRUCTION_EFFECTS | effect,
            Caller::Account(actor),
            Action::Construction { command },
        )?;
    }
    Ok(store)
}
