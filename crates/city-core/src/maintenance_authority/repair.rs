//! Actual deliveries for the single registered electrical maintenance component.
use super::bad;
use crate::{
    asset_maintenance as m,
    facility_work::{Phase, Record},
    transaction::TxError,
    units::{Money, Quantity},
};
use serde::{Deserialize, Serialize};

const CREW: u64 = 4;

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Repair {
    pub first_activity: u64,
    pub use_id: u64,
    pub material_cost: Money,
    pub last: Option<Delivered>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub shift: Option<super::ServiceShift>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub purchase: Option<super::material::Purchase>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub inspection_shift: Option<super::ServiceShift>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub third_purchase: Option<super::material::Purchase>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub followup_shift: Option<super::ServiceShift>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Delivered {
    pub operation: u64,
    #[serde(with = "OrderKind")]
    pub kind: m::DueKind,
    pub ordinal: u64,
    pub quantity: Quantity,
    pub material_cost: Money,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "m::DueKind", rename_all = "snake_case")]
enum OrderKind {
    Inspection,
    MinimumService,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    pub kind: m::DueKind,
    pub ordinal: u64,
    pub remaining_seconds: u64,
    asset: u64,
    component: u64,
    generation: u64,
    source_snapshot: u64,
    revision: u64,
    work: u64,
    required_work: u64,
    material: Quantity,
}

impl Order {
    pub(crate) fn material_for(&self, elapsed: u64) -> Result<Quantity, TxError> {
        if elapsed > self.remaining_seconds {
            return Err(TxError::InvalidOperation);
        }
        let end = self.work + elapsed * CREW;
        material_prefix(self.material, end, self.required_work)
            .checked_sub(material_prefix(
                self.material,
                self.work,
                self.required_work,
            ))
            .map_err(bad)
    }
}

fn material_prefix(material: Quantity, work: u64, required: u64) -> Quantity {
    // Each caller establishes work <= required and the profile requires a nonzero
    // denominator. The wide product fits for every Quantity and u64.
    let value = i128::from(material.value()) * i128::from(work) / i128::from(required);
    Quantity::new(i64::try_from(value).expect("bounded material prefix"))
        .expect("nonnegative material prefix")
}

pub(crate) fn next_order(s: &m::Snapshot) -> Result<Option<Order>, TxError> {
    let page = s.due_page(None, 1).map_err(bad)?;
    let Some(due) = page.orders.first() else {
        return Ok(None);
    };
    let (_, inspection_work, _, service_work, service_material) = s
        .maintenance_progress(due.component)
        .ok_or(TxError::InvalidOperation)?;
    let profile = s.profile();
    let (work, required_work, material) = match due.kind {
        m::DueKind::Inspection => (
            inspection_work,
            profile.inspection_worker_seconds,
            Quantity::ZERO,
        ),
        m::DueKind::MinimumService => {
            if service_material
                != material_prefix(
                    profile.service_material,
                    service_work,
                    profile.service_worker_seconds,
                )
            {
                return Err(TxError::InvalidOperation);
            }
            (
                service_work,
                profile.service_worker_seconds,
                profile.service_material,
            )
        }
    };
    let remaining = required_work - work;
    // The general candidate can represent other worker counts and independently
    // staged material. This policy only accepts the registered four-person recipe.
    if remaining == 0 || work % CREW != 0 || remaining % CREW != 0 {
        return Err(TxError::InvalidOperation);
    }
    Ok(Some(Order {
        kind: due.kind,
        ordinal: due.first_ordinal,
        remaining_seconds: remaining / CREW,
        asset: due.asset,
        component: due.component,
        generation: s
            .component_generation(due.component)
            .ok_or(TxError::InvalidOperation)?,
        source_snapshot: s.source_snapshot(),
        revision: due.base_revision,
        work,
        required_work,
        material,
    }))
}

impl Repair {
    pub(crate) fn current_shift(&self) -> Option<super::ServiceShift> {
        self.followup_shift.or(self.inspection_shift).or(self.shift)
    }

    pub(crate) fn begin(&mut self, activity: u64, use_id: u64) -> Result<(), TxError> {
        if self.first_activity != 0 || activity == 0 || use_id == 0 {
            return Err(TxError::InvalidOperation);
        }
        self.first_activity = activity;
        self.use_id = use_id;
        Ok(())
    }

    // The root calls this on its prepared copy after the original ledgers prove
    // attendance, eligibility and the identical actual stock consumption.
    pub(crate) fn deliver(
        &mut self,
        s: &m::Snapshot,
        order: Order,
        elapsed: u64,
        operation: u64,
        actual_quantity: Quantity,
        actual_cost: Money,
    ) -> Result<m::Snapshot, TxError> {
        if self.first_activity == 0
            || self.use_id == 0
            || operation == 0
            || elapsed == 0
            || order.asset != s.asset_id()
            || order.source_snapshot != s.source_snapshot()
            || order.revision != s.revision()
        {
            return Err(TxError::InvalidOperation);
        }
        if actual_quantity != order.material_for(elapsed)?
            || (actual_quantity == Quantity::ZERO && actual_cost != Money::ZERO)
        {
            return Err(TxError::Stock);
        }
        let total_cost = self
            .material_cost
            .checked_add(actual_cost)
            .map_err(|_| TxError::Overflow)?;
        let receipt_serial = s.last_receipt().checked_add(1).ok_or(TxError::Overflow)?;
        let candidate = m::deliver(
            s,
            &m::Delivery {
                receipt_serial,
                source_snapshot: order.source_snapshot,
                component: order.component,
                generation: order.generation,
                action: match order.kind {
                    m::DueKind::Inspection => m::Action::Inspect,
                    m::DueKind::MinimumService => m::Action::Service,
                },
                due_ordinal: order.ordinal,
                worker_seconds: elapsed * CREW,
                material: s.profile().material,
                quantity: actual_quantity,
            },
        )
        .map_err(bad)?;
        let next = candidate.against(s).map_err(bad)?.clone();
        self.material_cost = total_cost;
        self.last = Some(Delivered {
            operation,
            kind: order.kind,
            ordinal: order.ordinal,
            quantity: actual_quantity,
            material_cost: actual_cost,
        });
        Ok(next)
    }

    /// Cross-check the two structural representations after their own restore
    /// validation. The root also authenticates the original activity, use and
    /// physical-cost sources.
    pub(crate) fn validate(
        &self,
        s: &m::Snapshot,
        component: u64,
        labor: &Record,
    ) -> Result<(), TxError> {
        let (inspection_done, inspection_work, service_done, service_work, service_material) = s
            .maintenance_progress(component)
            .ok_or(TxError::InvalidOperation)?;
        let profile = s.profile();
        let total_work = u128::from(inspection_done)
            * u128::from(profile.inspection_worker_seconds)
            + u128::from(inspection_work)
            + u128::from(service_done) * u128::from(profile.service_worker_seconds)
            + u128::from(service_work);
        if total_work != u128::from(labor.work_seconds) * u128::from(CREW)
            || inspection_work % CREW != 0
            || service_work % CREW != 0
            || s.last_receipt() > labor.work_seconds
            || service_material
                != material_prefix(
                    profile.service_material,
                    service_work,
                    profile.service_worker_seconds,
                )
            || (service_done == 0
                && service_material == Quantity::ZERO
                && self.material_cost != Money::ZERO)
        {
            return Err(TxError::InvalidOperation);
        }
        if labor.phase == Phase::Pending {
            if self.first_activity != 0 || self.use_id != 0 {
                return Err(TxError::InvalidOperation);
            }
        } else if self.first_activity == 0
            || self.use_id == 0
            || (labor.last_resume.is_none() && self.first_activity != labor.activity_id)
        {
            return Err(TxError::InvalidOperation);
        }
        match (self.last, labor.last_interval) {
            (None, None) if labor.work_seconds == 0 => Ok(()),
            (Some(last), Some(interval)) if s.last_receipt() > 0 => {
                let (done, partial, required, period, material) = match last.kind {
                    m::DueKind::Inspection => (
                        inspection_done,
                        inspection_work,
                        profile.inspection_worker_seconds,
                        profile.inspection_period_seconds,
                        Quantity::ZERO,
                    ),
                    m::DueKind::MinimumService => (
                        service_done,
                        service_work,
                        profile.service_worker_seconds,
                        profile.service_period_seconds,
                        profile.service_material,
                    ),
                };
                let work = if partial == 0 { required } else { partial };
                let ordinal = done
                    .checked_add(u64::from(partial != 0))
                    .ok_or(TxError::Overflow)?;
                let due_at = last
                    .ordinal
                    .checked_mul(period)
                    .and_then(|elapsed| elapsed.checked_add(s.clock_origin().value() as u64))
                    .ok_or(TxError::Overflow)?;
                let elapsed_work = (interval.until - interval.from)
                    .checked_mul(CREW)
                    .ok_or(TxError::Overflow)?;
                let prior = work
                    .checked_sub(elapsed_work)
                    .ok_or(TxError::InvalidOperation)?;
                let quantity = material_prefix(material, work, required)
                    .checked_sub(material_prefix(material, prior, required))
                    .map_err(bad)?;
                if last.operation != interval.device_operation_id
                    || last.ordinal == 0
                    || last.ordinal != ordinal
                    || interval.from < due_at
                    || last.quantity != quantity
                    || (last.quantity == Quantity::ZERO && last.material_cost != Money::ZERO)
                    || last.material_cost > self.material_cost
                {
                    return Err(TxError::InvalidOperation);
                }
                Ok(())
            }
            _ => Err(TxError::InvalidOperation),
        }
    }
}
