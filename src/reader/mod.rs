//! Reader state and motions: the cursor and viewport over a [`DocLayout`],
//! marks, jumps, search and selection. Commands from the vim parser (or the
//! legacy keymaps) are applied with [`ReaderState::apply`].
//!
//! [`DocLayout`]: crate::layout::DocLayout

pub mod fold;
pub mod labels;
pub mod marks;
pub mod place;
pub mod review;
pub mod search;
pub mod select;
pub mod targets;
pub mod text;
mod view;

#[cfg(test)]
mod tests;

pub use view::{Mode, Outcome, ReaderState};
