//! One explicit calendar-maintenance registration. Facts remain in the original writer.
use crate::{asset_maintenance as m, assembly::World, facility_work as w,
    transaction::{TxError,Caller,Resource,Lease}, units::{Carry,GameTime,Quantity}};
use serde::{Serialize,Deserialize};

pub const REGISTRATION_ONLY_VERSION:u32=1;
pub const VERSION:u32=2;
pub(crate) mod repair;
pub mod material;
pub const REPAIR_VERSION:u32=3;
pub const PURPOSE:u16=159;
pub(crate) const INSPECTION_NOTICE_SECONDS: u64 = 600;

/// The host's current, job-specific electrical clearance. The operation selects
/// the fresh venue use. Personnel, rates and room come from the original contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ServiceShift {
    pub operation: u64,
    pub starts: u64,
    pub ends: u64,
    pub assessment: crate::qualification_authority::ElectricalAssessment,
}

pub const MAX_OWNED_BYTES:usize=8*1024;
// One fixed component, bounded integer fields and fixed strings; reserve the
// complete future snapshot before accepting registration.
pub const MAX_ENCODED_BYTES:usize=3*1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {pub version:u32,pub project:u64,pub component:u64,pub contract_id:u64,pub material_stock:u32}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Runtime {
    pub opening:Opening,
    pub snapshot:Option<m::Snapshot>,
    pub last_operation:u64,
    pub last_at:u64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub outage:Option<Outage>,
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub repair:Option<Box<repair::Repair>>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Outage {pub started_operation:u64,pub started_at:u64,pub restored_operation:u64,pub restored_at:Option<u64>}

fn bad(_:impl std::fmt::Debug)->TxError{TxError::InvalidOperation}
fn q(n:i64)->Quantity{Quantity::new(n).expect("fixed maintenance quantity")}
pub(crate) fn profile(project:u64)->m::Profile {
    let source=|id|m::Source{id,revision:1};
    m::Profile {revision:m::MAINTENANCE_ONLY_REVISION,kind:m::Kind::OrdinaryEquipment,
        facility:source(u32::try_from(project).expect("checked project")),maintenance:source(159),
        clock:m::ClockKind::LocalDevelopment,inspection_period_seconds:30*86400,
        service_period_seconds:30*86400,inspection_worker_seconds:1440,
        service_worker_seconds:14400,material:source(36),service_material:q(25),
        service_improvement_bps:200,replacement_worker_seconds:0,replacement_material:Quantity::ZERO}
}
impl Opening {
    pub(crate) fn validate(self,world:&World,work:&w::Opening)->Result<(),TxError>{
        if ![REGISTRATION_ONLY_VERSION,VERSION,REPAIR_VERSION].contains(&self.version)||self.project==0||self.project>u64::from(u32::MAX)||self.component==0||self.contract_id==0||self.material_stock==0{return Err(TxError::InvalidOperation);}
        let project=world.construction.as_ref().ok_or(TxError::InvalidOperation)?;
        let capital=world.asset_capital.as_deref().ok_or(TxError::InvalidOperation)?;
        if project.id!=self.project||capital.opening.project!=self.project||capital.opening.owner!=project.owner
            ||project.operating_base_capacity!=0||project.operating_resource==0||project.operating_units==0
            ||world.region.is_some()||world.continuous_supply.is_some(){return Err(TxError::InvalidOperation);}
        let mut contracts=work.contracts.iter().flatten();let c=contracts.next().ok_or(TxError::InvalidOperation)?;
        if contracts.next().is_some()||c.id!=self.contract_id||c.device_id!=self.project||c.role!=w::Role::ElectricalMaintenance
            ||c.version!=2||c.employer_account!=project.owner||c.members.end.checked_sub(c.members.start)!=Some(4){return Err(TxError::InvalidOperation);}
        let stock=world.stocks.get(world.stock_handle(self.material_stock).map_err(bad)?).map_err(bad)?;
        if stock.owner!=world.account_handle(project.owner).map_err(bad)?||stock.commodity!=crate::assembly::Commodity::Raw{return Err(TxError::Stock);}
        Ok(())
    }
}
impl Runtime {
    pub(crate) fn new(opening:Opening)->Self{Self{opening,snapshot:None,last_operation:0,last_at:0,outage:None,repair:None}}
    pub(crate) fn owned_bytes(&self)->usize{std::mem::size_of::<Self>()+self.repair.as_ref().map_or(0, |_| std::mem::size_of::<repair::Repair>())+self.snapshot.as_ref().map_or(0,|s|s.owned_capacity_bytes()-std::mem::size_of::<m::Snapshot>())}
    pub(crate) fn commissioned(&mut self,state:crate::asset_cost_authority::State,at:u64,operation:u64)->Result<(),TxError>{
        if state.commission_operation!=operation||state.commissioned_at!=at||self.snapshot.is_some(){return Err(TxError::InvalidOperation);}
        let time=GameTime::new(i64::try_from(at).map_err(|_|TxError::Overflow)?).map_err(bad)?;
        self.snapshot=Some(m::Snapshot::commissioned(self.opening.project,operation,time,profile(self.opening.project),
            &[(self.opening.component,Carry::new(10,86400).map_err(bad)?,Carry::new(0,1).map_err(bad)?)],Carry::new(0,1).map_err(bad)?).map_err(bad)?);
        self.last_operation=operation;self.last_at=at;Ok(())
    }
    pub(crate) fn is_live(&self)->bool{matches!(self.opening.version,VERSION|REPAIR_VERSION)}
    pub(crate) fn is_origin(&self)->bool{self.snapshot.as_ref().is_some_and(|s|self.last_operation==s.source_snapshot()&&self.last_at==s.clock_origin().value()as u64&&self.outage.is_none())}
    pub(crate) fn first_due_at(&self)->Option<u64>{self.snapshot.as_ref().and_then(|s|(s.clock_origin().value()as u64).checked_add(s.profile().service_period_seconds))}
    pub(crate) fn is_due(&self)->Result<bool,TxError>{self.snapshot.as_ref().map_or(Ok(false),|s|Ok(!s.due_page(None,1).map_err(bad)?.orders.is_empty()))}
    pub(crate) fn is_suspended(&self)->bool{self.outage.is_some_and(|o|o.restored_at.is_none())}
    pub(crate) fn suspends(&self,project:u64)->bool{self.opening.project==project&&self.is_suspended()}
    pub(crate) fn has_remaining_material(&self, world: &World) -> Result<bool, TxError> {
        let snap = self.snapshot.as_ref().ok_or(TxError::InvalidOperation)?;
        let (_, _, _, _, issued) = snap
            .maintenance_progress(self.opening.component)
            .ok_or(TxError::InvalidOperation)?;
        let repair = self.repair.as_deref();
        if repair.is_some_and(|r| r.inspection_shift.is_some()) {
            let Some(order) = repair::next_order(snap)? else { return Ok(false); };
            if order.ordinal != 3 { return Ok(false); }
            if order.kind == m::DueKind::Inspection { return Ok(true); }
            if repair.is_none_or(|r| r.followup_shift.is_none()) { return Ok(false); }
        }
        let ordinal = if repair.is_some_and(|r| r.followup_shift.is_some()) { 3 } else { 2 };
        if let Some(reserved)=material::view(self)?.filter(|v| v.purchase.quote.ordinal == ordinal) {
            let available=reserved.existing_remaining.checked_add(reserved.incoming_remaining).map_err(|_|TxError::Overflow)?;
            return Ok(available.value() >= snap.profile().service_material.value() - issued.value());
        }
        let stock = world
            .stocks
            .get(
                world
                    .stock_handle(self.opening.material_stock)
                    .map_err(bad)?,
            )
            .map_err(bad)?;
        Ok(stock.quantity.value() >= snap.profile().service_material.value() - issued.value())
    }
    pub(crate) fn next_boundary(&self,now:u64)->Result<Option<u64>,TxError>{
        if !self.is_live(){return Ok(None);}
        let Some(s)=self.snapshot.as_ref()else{return Ok(None);};
        let origin=u64::try_from(s.clock_origin().value()).map_err(bad)?;let period=s.profile().service_period_seconds;
        let ordinal=now.checked_sub(origin).ok_or(TxError::InvalidOperation)?.checked_div(period).and_then(|n|n.checked_add(1)).ok_or(TxError::Overflow)?;
        Ok(Some(origin.checked_add(ordinal.checked_mul(period).ok_or(TxError::Overflow)?).ok_or(TxError::Overflow)?))
    }
    pub(crate) fn advance(&mut self,at:u64,operation:u64)->Result<(),TxError>{
        if !self.is_live(){return Ok(());}
        let Some(s)=self.snapshot.as_ref()else{return Ok(());};
        let delta=at.checked_sub(self.last_at).ok_or(TxError::InvalidOperation)?;if delta==0{return Ok(());}
        if operation==0{return Err(TxError::InvalidOperation);}
        let candidate=m::advance(s,m::Exposure{to:GameTime::new(i64::try_from(at).map_err(|_|TxError::Overflow)?).map_err(bad)?,
            development_seconds:delta,obligation_seconds:delta,parts:&[(self.opening.component,0,0)]}).map_err(bad)?;
        if candidate.fee_cents()!=0{return Err(TxError::InvalidOperation);}
        self.snapshot=Some(candidate.against(s).map_err(bad)?.clone());self.last_at=at;self.last_operation=operation;Ok(())
    }
    pub(crate) fn suspend(&mut self,world:&World,caller:Caller,contract:u64,at:u64,operation:u64,resources:&mut [Resource],leases:&[Option<Lease>])->Result<(),TxError>{
        let project=world.construction.ok_or(TxError::InvalidOperation)?;
        let capital=world.asset_capital.as_deref().and_then(|r|r.state).ok_or(TxError::InvalidOperation)?;
        if !matches!(caller,Caller::System)&&!matches!(caller,Caller::Account(id)if id==project.owner){return Err(TxError::Unauthorized);}
        if !self.is_live()||contract!=self.opening.contract_id||!project.operating_published||capital.stopped_at.is_some()||capital.retired_at.is_some()
            ||self.last_at!=at||self.is_suspended()||!self.is_due()?||operation==0{return Err(TxError::InvalidOperation);}
        let row=resources.iter_mut().find(|r|r.id==project.operating_resource).ok_or(TxError::Resource)?;
        // This resource is excluded from timed/venue/Boot ownership by the existing
        // domain gates. Still check every original lease, not just cached totals.
        if row.capacity!=project.operating_units||row.reserved!=0||row.occupied!=0
            ||leases.iter().flatten().any(|l|l.resource==row.id){return Err(TxError::Capacity);}
        row.capacity=row.capacity.checked_sub(project.operating_units).ok_or(TxError::Capacity)?;
        self.outage=Some(Outage{started_operation:operation,started_at:at,restored_operation:0,restored_at:None});self.last_operation=operation;Ok(())
    }
    pub(crate) fn restore_capacity(
        &mut self,
        world: &World,
        caller: Caller,
        contract: u64,
        at: u64,
        operation: u64,
        resources: &mut [Resource],
    ) -> Result<(), TxError> {
        let project = world
            .construction
            .as_ref()
            .ok_or(TxError::InvalidOperation)?;
        if !matches!(caller, Caller::System)
            && !matches!(caller, Caller::Account(id) if id==project.owner)
        {
            return Err(TxError::Unauthorized);
        }
        if self.opening.version != REPAIR_VERSION
            || self.opening.contract_id != contract
            || self.last_at != at
            || !project.operating_published
            || !self.is_suspended()
            || self.is_due()?
        {
            return Err(TxError::InvalidOperation);
        }
        let repair = self.repair.as_deref().ok_or(TxError::InvalidOperation)?;
        let facility = world
            .facility_work
            .as_deref()
            .ok_or(TxError::InvalidOperation)?;
        if !facility
            .state
            .records()
            .iter()
            .flatten()
            .any(|r| r.contract_id == contract && r.phase == w::Phase::Stopped)
            || world.venue.as_deref().is_none_or(|v| {
                !v.states.iter().any(|s| {
                    s.use_id == repair.use_id && s.status == crate::venue_capacity::UseStatus::Released
                })
            })
        {
            return Err(TxError::InvalidOperation);
        }
        let row = resources
            .iter_mut()
            .find(|r| r.id == project.operating_resource)
            .ok_or(TxError::Resource)?;
        if row.capacity != 0 || row.reserved != 0 || row.occupied != 0 {
            return Err(TxError::Capacity);
        }
        row.capacity = project.operating_units;
        let outage = self.outage.as_mut().ok_or(TxError::InvalidOperation)?;
        outage.restored_at = Some(at);
        outage.restored_operation = operation;
        self.last_operation = operation;
        Ok(())
    }
    pub(crate) fn validate(&self,world:&World,capital:Option<crate::asset_cost_authority::State>,completed:u64)->Result<(),TxError>{
        if self.repair.is_some() && (self.opening.version!=REPAIR_VERSION || self.outage.is_none()) {return Err(TxError::InvalidOperation);}
        if self.owned_bytes()>MAX_OWNED_BYTES||serde_json::to_vec(self).map_err(bad)?.len()>MAX_ENCODED_BYTES{return Err(TxError::WorkingLimit);}
        let work=world.facility_work.as_deref().ok_or(TxError::InvalidOperation)?;
        self.opening.validate(world,work.state.opening())?;
        match (&self.snapshot,capital){
            (None,None) if self.last_operation==0&&self.last_at==0&&self.outage.is_none()=>Ok(()),
            (Some(s),Some(capital))=>{
                s.validate().map_err(bad)?;
                if s.asset_id()!=self.opening.project||s.source_snapshot()!=capital.commission_operation
                    ||s.clock_origin().value()<0||s.clock_origin().value()as u64!=capital.commissioned_at
                    ||s.profile()!=&profile(self.opening.project)||!s.single_component(self.opening.component)
                    ||s.at().value()<0||s.at().value()as u64!=self.last_at||self.last_operation==0{return Err(TxError::InvalidOperation);}
                if self.last_at>completed||s.age_seconds()!=self.last_at.checked_sub(capital.commissioned_at).ok_or(TxError::InvalidOperation)? {return Err(TxError::InvalidOperation);}
                if !self.is_live()||self.is_origin(){
                    // Legacy v229 commissioning-only saves inherit the existing
                    // original capital receipt; no missing work history is invented.
                    let mut original=Self::new(self.opening);
                    original.commissioned(capital,capital.commissioned_at,capital.commission_operation)?;
                    if *self!=original{return Err(TxError::InvalidOperation);}
                }
                if let Some(o)=self.outage {
                    if o.started_operation==0||o.started_at<self.first_due_at().ok_or(TxError::InvalidOperation)?
                        ||o.started_at>self.last_at||(o.restored_operation==0)!=o.restored_at.is_none()
                        ||o.restored_at.is_some_and(|at|at<o.started_at||at>self.last_at){return Err(TxError::InvalidOperation);}
                }
                Ok(())
            }
            _=>Err(TxError::InvalidOperation)
        }
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
pub struct View {
    pub inspections_completed:u64,pub services_completed:u64,pub inspection_work:u64,pub service_work:u64,
    pub service_material:Quantity,pub delivery_serial:u64,pub crew_assessment_operation:Option<u64>,
    pub project:u64,pub component:u64,pub commissioned_at:u64,pub commission_operation:u64,pub condition_bps:u16,pub at:u64,pub strategy_version:u32,pub due:Option<bool>,pub suspended:bool}
pub(crate) fn view(r:&Runtime)->Option<View>{r.snapshot.as_ref().and_then(|s|{
    let (inspections_completed,inspection_work,services_completed,service_work,service_material)=s.maintenance_progress(r.opening.component)?;
    Some(View{inspections_completed,services_completed,inspection_work,service_work,service_material,
        delivery_serial:s.last_receipt(),crew_assessment_operation:r.repair.as_deref().and_then(|p|p.current_shift()).map(|x|x.operation),project:r.opening.project,component:r.opening.component,
    commissioned_at:s.clock_origin().value()as u64,commission_operation:s.source_snapshot(),condition_bps:s.condition_bps(r.opening.component).expect("validated component"),at:r.last_at,strategy_version:r.opening.version,due:if r.is_live(){Some(r.is_due().expect("validated maintenance"))}else{None},suspended:r.is_suspended()})})}
