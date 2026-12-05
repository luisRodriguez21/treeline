//! Núcleo Git de Treeline.
//!
//! Todas las operaciones llaman al binario `git` del sistema. Así se respetan
//! la configuración del usuario, sus llaves SSH y el Llavero de macOS
//! (credential helper `osxkeychain`) sin reimplementar autenticación.

pub mod branches;
pub mod conflict;
pub mod diff;
pub mod error;
pub mod log;
pub mod providers;
pub mod remote_ops;
pub mod runner;
pub mod settings;
pub mod stash;
pub mod status;

pub use error::{Error, Result};
pub use runner::Repo;
