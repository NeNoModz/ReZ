//! Immutable classification only; live values and holds remain at each bind.
use super::Plan;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum RootBindKind {
    Cbv, Srv { biased:bool }, Memory, Rtas { k:u32, user:Option<(u8,u32)> },
    Tables, Strides, Shifts, Uav, Positions { instance:Option<usize> }, Counts, Faults,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct RootBindOp { pub(crate) slot:u8, pub(crate) param:u32, pub(crate) kind:RootBindKind }
pub(super) fn compile(cbvs:&[(u8,u32)],srvs:&[(u8,u32)],uavs:&[(u8,u32)],plan:&Plan)->Vec<RootBindOp> {
    use rez_shader::emit::{self,sites};
    let mut out=Vec::with_capacity(cbvs.len()+srvs.len()+uavs.len());
    for &(slot,param) in cbvs {out.push(RootBindOp {slot,param,kind:RootBindKind::Cbv});}
    for &(slot,param) in srvs {
        let kind=if slot==emit::SLOT_MEMORY {RootBindKind::Memory}
        else if sites::is_rtas_slot(slot) {let k=u32::from(slot-sites::SLOT_RTAS);RootBindKind::Rtas{k,user:plan.structure_user[k as usize]}}
        else if slot==emit::SLOT_TABLES {RootBindKind::Tables}
        else if slot==emit::SLOT_STRIDES {RootBindKind::Strides}
        else if slot==emit::SLOT_SHIFTS {RootBindKind::Shifts}
        else {RootBindKind::Srv {biased:plan.biased(slot)}};
        out.push(RootBindOp {slot,param,kind});
    }
    for &(slot,param) in uavs {
        let kind=if crate::rt::is_positions_slot(slot) {RootBindKind::Positions {instance:crate::rt::instances_view(slot)}}
        else if slot==sites::SLOT_RT_COUNTS {RootBindKind::Counts}
        else if slot==emit::SLOT_FAULTS {RootBindKind::Faults}
        else {RootBindKind::Uav};
        out.push(RootBindOp {slot,param,kind});
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_bind_ops_preserve_all_slots_params_duplicates_and_class_order() {
        let plan=Plan {lists:false,memory:false,structures:false,biased:[u64::MAX;4],structure_user:[None;rez_shader::emit::sites::RTAS_VIEWS as usize],table_used:Vec::new(),user_projection:Vec::new(),tables:Vec::new()};
        let cbvs=vec![(7,0),(7,1)];
        let srvs:Vec<_>=(0..=u8::MAX).map(|s|(s,u32::from(s)+2)).collect();
        let uavs:Vec<_>=(0..=u8::MAX).rev().map(|s|(s,u32::from(s)+500)).collect();
        let ops=compile(&cbvs,&srvs,&uavs,&plan);
        assert_eq!(ops.iter().map(|o|(o.slot,o.param)).collect::<Vec<_>>(),cbvs.iter().chain(&srvs).chain(&uavs).copied().collect::<Vec<_>>());
        assert!(ops[..2].iter().all(|o|o.kind==RootBindKind::Cbv));
        let memory=ops.iter().find(|o|o.param==u32::from(rez_shader::emit::SLOT_MEMORY)+2).unwrap();
        assert_eq!(memory.kind,RootBindKind::Memory);
        for op in &ops[2..258] {if let RootBindKind::Srv{biased}=op.kind {assert!(biased);}}
    }
}
