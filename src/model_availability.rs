//! Public model availability is independent of route/account health and never gates dispatch.
mod catalog;
mod history;
pub(crate) mod observation;
mod schedule;
mod storage;
mod worker;

pub(crate) use catalog::text_model;
pub(crate) use history::initialize;
pub(crate) use observation::{buffered, failure, Evidence, Observation};
pub(crate) use storage::{filter_published, manage, status, SCHEMA};
pub(crate) use worker::worker;

fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}
