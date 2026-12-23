//! Input adapters: one per supported agent, each producing a [`Session`](crate::session::Session).

pub mod agy;
pub mod claude;

mod lenient;
