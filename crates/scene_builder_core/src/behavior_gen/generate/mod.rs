mod build;
mod dump;

pub use build::{generate_behavior_for_list, generate_behavior_to, generate_behaviors_under};
#[cfg(test)]
pub(in crate::behavior_gen) use build::visit_lists;
