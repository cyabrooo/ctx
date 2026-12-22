//! Graph, scoring, allocator and bundle format. No network, no clock, no randomness:
//! everything here is a function of the repository and the request.

pub mod alloc;
pub mod build;
pub mod bundle;
pub mod config;
pub mod expand;
pub mod git;
pub mod graph;
pub mod index;
pub mod links;
pub mod log;
pub mod memory;
pub mod ops;
pub mod resolve;
pub mod route;
pub mod seeds;
pub mod stats;
pub mod store;
pub mod tokens;
pub mod traceback;
