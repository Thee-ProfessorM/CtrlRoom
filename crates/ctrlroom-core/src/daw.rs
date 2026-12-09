//! Which music program CtrlRoom is organizing. FL Studio is the original target.
//! Each program keeps its own code in its own module (`reason`, `protools`); this file only
//! names them so the app and the command line tool can switch between them.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Daw {
    #[default]
    FlStudio,
    ProTools,
    Reason,
}

impl Daw {
    pub fn all() -> [Daw; 3] {
        [Daw::FlStudio, Daw::ProTools, Daw::Reason]
    }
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
    pub fn from_key(s: &str) -> Option<Daw> {
        Daw::all().into_iter().find(|d| d.key() == s)
    }
}
