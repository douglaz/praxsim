//! Per-tick observable snapshots.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub tick: u64,
    pub food: u32,
    pub wood: u32,
    pub nets: u32,
    pub labor_used: u32,
    pub leisure_taken: u32,
    pub food_consumed: u32,
    pub hunger_deficit: u32,
    pub active_projects: u32,
    pub completed_projects: u32,
    pub abandoned_projects: u32,
    pub capital_labor_consumed: u32,
    pub capital_goods_consumed: u32,
    pub gather_actions: u32,
    pub cut_wood_actions: u32,
    pub fish_actions: u32,
    pub project_actions: u32,
}
