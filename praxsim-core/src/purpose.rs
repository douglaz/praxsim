//! Shared IDs and purpose tags for project-funded credit.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectPlanId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct M2ProjectId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoanPurpose {
    Consumption,
    ProjectFunding(ProjectPlanId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebtPurpose {
    Consumption,
    ProjectFunding {
        plan: ProjectPlanId,
        project: Option<M2ProjectId>,
    },
}

impl LoanPurpose {
    pub fn project_plan(&self) -> Option<ProjectPlanId> {
        match self {
            LoanPurpose::Consumption => None,
            LoanPurpose::ProjectFunding(plan) => Some(*plan),
        }
    }
}

impl DebtPurpose {
    pub fn project_plan(&self) -> Option<ProjectPlanId> {
        match self {
            DebtPurpose::Consumption => None,
            DebtPurpose::ProjectFunding { plan, .. } => Some(*plan),
        }
    }

    pub fn linked_project(&self) -> Option<M2ProjectId> {
        match self {
            DebtPurpose::Consumption => None,
            DebtPurpose::ProjectFunding { project, .. } => *project,
        }
    }
}

impl fmt::Display for LoanPurpose {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoanPurpose::Consumption => f.write_str("Consumption"),
            LoanPurpose::ProjectFunding(plan) => write!(f, "ProjectFunding(plan={})", plan.0),
        }
    }
}
