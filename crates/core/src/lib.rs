//! Tipos compartidos por los crates de dominio. No depende de ningún otro crate del workspace.

mod cancel;
mod category;
pub mod csv;
mod protected;
mod size;

pub use cancel::CancelToken;
pub use category::{Category, CategoryRules};
pub use protected::ProtectedPaths;
pub use size::ByteSize;
