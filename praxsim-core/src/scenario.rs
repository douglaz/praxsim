//! Built-in M0 scenarios.

use crate::agent::{Agent, AgentId, Want, WantKind};
use crate::good::{Horizon, Stock, FOOD, NET, WOOD};
use crate::project::{
    build_net_template, builtin_project_templates, builtin_recipes, Project, ProjectId,
    ProjectState, ProjectTemplate, Recipe, RecipeId, Tick,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioName {
    CrusoeSurvival,
    CrusoeCapital,
    CrusoeAbandon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScenarioInfo {
    pub name: &'static str,
    pub scenario: ScenarioName,
    pub description: &'static str,
}

pub const BUILTIN_SCENARIOS: &[ScenarioInfo] = &[
    ScenarioInfo {
        name: "crusoe-survival",
        scenario: ScenarioName::CrusoeSurvival,
        description: "direct production, consumption, and rest",
    },
    ScenarioInfo {
        name: "crusoe-capital",
        scenario: ScenarioName::CrusoeCapital,
        description: "saving, net building, and higher food output",
    },
    ScenarioInfo {
        name: "crusoe-abandon",
        scenario: ScenarioName::CrusoeAbandon,
        description: "abandonment and physical capital loss",
    },
];

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: &'static str,
    pub seed: u64,
    pub periods: u64,
    pub agent: Agent,
    pub recipes: Vec<Recipe>,
    pub project_templates: Vec<ProjectTemplate>,
    pub initial_projects: Vec<Project>,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub tick: Tick,
    pub kind: EventKind,
}

#[derive(Clone, Debug)]
pub enum EventKind {
    DisableRecipe(RecipeId),
}

impl ScenarioName {
    pub fn parse(name: &str) -> Option<Self> {
        BUILTIN_SCENARIOS
            .iter()
            .find(|info| info.name == name)
            .map(|info| info.scenario)
    }
}

pub fn scenario_infos() -> &'static [ScenarioInfo] {
    BUILTIN_SCENARIOS
}

pub fn scenario_names() -> Vec<&'static str> {
    BUILTIN_SCENARIOS.iter().map(|info| info.name).collect()
}

pub fn scenario_description(name: ScenarioName) -> &'static str {
    scenario_info(name).description
}

pub fn builtin_scenario(name: ScenarioName) -> Scenario {
    match name {
        ScenarioName::CrusoeSurvival => crusoe_survival(),
        ScenarioName::CrusoeCapital => crusoe_capital(),
        ScenarioName::CrusoeAbandon => crusoe_abandon(),
    }
}

fn scenario_info(name: ScenarioName) -> &'static ScenarioInfo {
    BUILTIN_SCENARIOS
        .iter()
        .find(|info| info.scenario == name)
        .expect("all scenario names have metadata")
}

fn stock(food: u32, wood: u32, nets: u32) -> Stock {
    let mut stock = Stock::new(3);
    stock.add(FOOD, food);
    stock.add(WOOD, wood);
    stock.add(NET, nets);
    stock
}

fn want(kind: WantKind, horizon: Horizon) -> Want {
    Want {
        kind,
        horizon,
        qty: 1,
        satisfied: false,
    }
}

fn repeat(scale: &mut Vec<Want>, kind: WantKind, horizon: Horizon, n: usize) {
    for _ in 0..n {
        scale.push(want(kind, horizon));
    }
}

fn base_agent(scale: Vec<Want>, stock: Stock, labor_capacity: u32) -> Agent {
    Agent {
        id: AgentId(1),
        scale,
        stock,
        labor_capacity,
        hunger_deficit: 0,
    }
}

fn crusoe_survival() -> Scenario {
    let mut scale = Vec::new();
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Now, 1);
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Next, 1);
    repeat(&mut scale, WantKind::Leisure, Horizon::Now, 2);
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Later(3), 1);

    Scenario {
        name: scenario_info(ScenarioName::CrusoeSurvival).name,
        seed: 1,
        periods: 12,
        agent: base_agent(scale, stock(0, 0, 0), 3),
        recipes: builtin_recipes(),
        project_templates: builtin_project_templates(),
        initial_projects: Vec::new(),
        events: Vec::new(),
    }
}

fn crusoe_capital() -> Scenario {
    let mut scale = Vec::new();
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Now, 1);
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Next, 2);
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Later(3), 6);
    repeat(&mut scale, WantKind::Leisure, Horizon::Now, 1);
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Later(6), 3);
    repeat(&mut scale, WantKind::Leisure, Horizon::Now, 4);

    Scenario {
        name: scenario_info(ScenarioName::CrusoeCapital).name,
        seed: 2,
        periods: 20,
        agent: base_agent(scale, stock(1, 0, 0), 4),
        recipes: builtin_recipes(),
        project_templates: builtin_project_templates(),
        initial_projects: Vec::new(),
        events: Vec::new(),
    }
}

fn crusoe_abandon() -> Scenario {
    let mut scale = Vec::new();
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Now, 1);
    repeat(&mut scale, WantKind::Good(FOOD), Horizon::Later(4), 1);
    repeat(&mut scale, WantKind::Leisure, Horizon::Now, 2);

    let template = build_net_template();
    let project = Project {
        id: ProjectId(1),
        template: template.id,
        state: ProjectState::Forming,
        started_at: Tick(0),
        labor_advanced: 1,
        input_goods_committed: template.input_goods.clone(),
        output_good: template.output_good,
        output_qty: template.output_qty,
        salvage_bps: template.salvage_bps,
    };

    Scenario {
        name: scenario_info(ScenarioName::CrusoeAbandon).name,
        seed: 3,
        periods: 12,
        agent: base_agent(scale, stock(2, 0, 0), 1),
        recipes: builtin_recipes(),
        project_templates: builtin_project_templates(),
        initial_projects: vec![project],
        events: vec![Event {
            tick: Tick(1),
            kind: EventKind::DisableRecipe(RecipeId::FishWithNet),
        }],
    }
}
