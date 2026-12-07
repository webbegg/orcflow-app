//! Docks: what takes the composer's place while the assistant waits on the user (P7c): a
//! permission request ([`permission`], writer B) and questions ([`question`], writer C), each
//! in a [`DockFrame`], the composer's own box.

pub mod frame;
pub mod permission;
pub mod question;

pub use frame::{DOCK_MAX_H, DockFrame};
pub use permission::{Decision, PermissionDock};
pub use question::{Answers, Choice, Question, QuestionDock, QuestionRow};
