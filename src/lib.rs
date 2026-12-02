#![forbid(unsafe_code)]

pub mod cli;
pub mod converters;
pub mod core;
pub mod engine;

pub use cli::install::{plan_commands, BackendState, InstallOptions, PlanResult};
pub use core::error::Error;
pub use core::format::{family, with_extension};
pub use core::job::{resolve_jobs, Job, Preset, Resolved};
pub use core::registry::specs;
pub use core::router::{groups, select, Group, Route};
pub use core::suggest::{choices, preferred, reachable};
pub use engine::Plan;
pub use engine::{pdf_engine_hint, pdf_engine_ready};

pub fn route(from: &str, to: &str) -> Result<Route<'static>, Error> {
    select(specs(), from, to)
}

pub fn plan_for(id: &str, job: &Job) -> Result<Plan, Error> {
    core::registry::by_id(id)
        .ok_or_else(|| Error::Usage(format!("unknown converter {id}")))?
        .plan(job)
}
