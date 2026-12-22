//! Graph, scoring, allocator and bundle format. No network, no clock, no randomness:
//! everything here is a function of the repository and the request.

pub mod git;
pub mod graph;
pub mod index;
pub mod resolve;
pub mod store;
