//! Debloat e ottimizzazione di Windows 11: sul sistema installato e su una ISO.

pub mod apply;
pub mod catalog;
#[cfg(test)]
mod check_script;
pub mod iso;
pub mod netfix;
pub mod panel;
pub mod paths;
pub mod postboot;
pub mod ps;
pub mod target;
pub mod unattend;
pub mod unlock;
pub mod uup;
pub mod verify;
