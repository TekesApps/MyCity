//! Read-only comparison of founding layouts in one shared arrival window.
use mycity_core::transport::{DemandOutcome, Entrance, Node, OdDemand, Opening, RoadEdge};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
struct Site {
    id: String,
    label: String,
    x: u8,
    y: u8,
}

#[derive(Deserialize, Serialize)]
struct Parcel {
    #[serde(flatten)]
    site: Site,
    river: bool,
}

#[derive(Deserialize)]
struct Road {
    from: String,
    to: String,
    free_flow_seconds: u32,
    capacity_people: u32,
}

#[derive(Deserialize)]
struct District {
    gate: Site,
    parcels: [Parcel; 4],
    roads: Vec<Road>,
    commuters: u32,
    crew: u32,
}

impl District {
    fn opening(&self) -> Result<Opening, String> {
        // The gate is the outside crew's arrival point at the edge of this district.
        let sites: Vec<_> = std::iter::once(&self.gate)
            .chain(self.parcels.iter().map(|parcel| &parcel.site))
            .collect();
        let node_id = |id: &str| {
            sites
                .iter()
                .position(|site| site.id == id)
                .map(|index| index as u32)
                .ok_or_else(|| format!("founding road references unknown site {id}"))
        };
        let mut edges = Vec::new();
        for road in &self.roads {
            let (a, b) = (node_id(&road.from)?, node_id(&road.to)?);
            for (from, to) in [(a, b), (b, a)] {
                edges.push(RoadEdge {
                    id: edges.len() as u32,
                    from,
                    to,
                    city_from: 1,
                    city_to: 1,
                    free_flow_seconds: road.free_flow_seconds,
                    capacity_people: road.capacity_people,
                    mode_mask: 1,
                    open: true,
                    boundary_source: None,
                });
            }
        }
        let ids = 0..sites.len() as u32;
        Ok(Opening {
            revision: 1,
            nodes: ids.clone().map(|id| Node { id, city_id: 1 }).collect(),
            entrances: ids
                .map(|id| Entrance {
                    id,
                    owner: 1,
                    node: id,
                    mode_mask: 1,
                    authorized: true,
                })
                .collect(),
            edges,
            demands: Vec::new(),
        })
    }

    fn plan(&self, opening: &mut Opening, home: usize, work: usize) -> Result<Value, String> {
        let demand = |source_id, origin_entrance, people| OdDemand {
            source_id,
            origin_entrance,
            destination_entrance: work as u32 + 1,
            mode: 1,
            people,
        };
        // The core assigns lower source IDs first, so residents book before the outside crew.
        opening.demands = vec![
            demand(1, home as u32 + 1, self.commuters),
            demand(2, 0, self.crew),
        ];
        let assignment = opening
            .assign()
            .map_err(|err| format!("founding traffic: {err:?}"))?;
        // assign emits one outcome per demand in source ID order.
        let report = |outcome: &DemandOutcome| {
            json!({
                "requested": outcome.requested_people,
                "served": outcome.served_people,
                "seconds": outcome.mean_travel_seconds,
            })
        };
        Ok(json!({
            "home": self.parcels[home].site.id,
            "work": self.parcels[work].site.id,
            "commute": report(&assignment.demand_outcomes[0]),
            "crew": report(&assignment.demand_outcomes[1]),
            "river_preserved": !self.parcels[home].river && !self.parcels[work].river,
        }))
    }
}

pub fn run(args: &[String]) -> Result<Value, String> {
    let district: District = serde_json::from_str(include_str!(
        "../../../fixtures/founding-district-network.json"
    ))
    .map_err(|err| format!("founding district fixture: {err}"))?;
    let mut opening = district.opening()?;
    match args {
        [] => {
            let mut plans = Vec::new();
            for home in 0..district.parcels.len() {
                for work in 0..district.parcels.len() {
                    if home != work {
                        plans.push(district.plan(&mut opening, home, work)?);
                    }
                }
            }
            let roads: Vec<_> = district
                .roads
                .iter()
                .map(|road| json!({"from": road.from, "to": road.to}))
                .collect();
            Ok(
                json!({"parcels": district.parcels, "gate": district.gate, "roads": roads, "plans": plans}),
            )
        }
        [home, work] => {
            let parcel = |id: &str| {
                district
                    .parcels
                    .iter()
                    .position(|parcel| parcel.site.id == id)
                    .ok_or_else(|| format!("unknown founding parcel: {id}"))
            };
            let (home, work) = (parcel(home)?, parcel(work)?);
            if home == work {
                return Err("housing and workshop require distinct parcels".to_owned());
            }
            district.plan(&mut opening, home, work)
        }
        _ => Err("usage: founding-preview [HOME WORK]".to_owned()),
    }
}
