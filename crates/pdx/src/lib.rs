//! Clausewitz (HOI4) save files: lossless text/binary parsing and a name-based editing API.
pub mod tree;
pub mod binary;
pub mod text;
mod doc;
pub use doc::{peek, Block, Node, NodeMut, SaveDoc, Tokens, Val};
