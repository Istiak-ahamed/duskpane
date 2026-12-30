//! Spring physics and multi-beat transition timelines for Duskpane.

pub mod spring;
pub mod timeline;

pub use spring::{SpringConfig, SpringState};
pub use timeline::{ease_in_out_cubic, sample_break_bloom, sample_heads_up_pill, OpticalFrame};
