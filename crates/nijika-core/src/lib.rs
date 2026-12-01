//! Portable Maven parsing and querying. POM parsing is raw, not an effective-model resolver.
pub mod config;
pub mod coordinate;
pub mod error;
pub mod metadata;
pub mod minecraft;
pub mod pom;
pub mod repository;
pub mod resolver;
pub mod version;
mod xml;

pub use coordinate::MavenCoordinate;
pub use error::{NijikaError, Result};
pub use metadata::MavenMetadata;
pub use pom::MavenPom;
pub use repository::MavenRepository;
pub use resolver::{MavenQueryResult, Resolver, Transport};
