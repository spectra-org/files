//! What the files service and its clients share: wire types, config,
//! socket protocol, paths and how the service is started.

pub mod config;
pub mod launch;
pub mod model;
pub mod paths;
pub mod protocol;
pub mod uri;

pub use config::Config;
