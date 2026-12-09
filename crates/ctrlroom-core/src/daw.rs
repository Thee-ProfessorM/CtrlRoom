//! Which music program CtrlRoom is working with.
//! (Placeholder matching the shared design. The Reason branch owns the final version.)

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Daw {
    #[default]
    FlStudio,
    ProTools,
    Reason,
}

impl Daw {
    pub fn key(self) -> &'static str {
        match self {
            Daw::FlStudio => "fl_studio",
            Daw::ProTools => "pro_tools",
            Daw::Reason => "reason",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Daw::FlStudio => "FL Studio",
            Daw::ProTools => "Pro Tools",
            Daw::Reason => "Reason",
        }
    }
    pub fn all() -> [Daw; 3] {
        [Daw::FlStudio, Daw::ProTools, Daw::Reason]
    }
    pub fn from_key(k: &str) -> Option<Daw> {
        Daw::all().into_iter().find(|d| d.key() == k)
    }
}
