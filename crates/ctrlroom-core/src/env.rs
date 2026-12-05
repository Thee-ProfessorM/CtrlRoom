//! Where CtrlRoom keeps its own data, and how it checks the computer (FL Studio running,
//! free disk space). The checks sit behind a trait so tests can simulate them.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub backups_dir: PathBuf,
}

impl AppPaths {
    /// `%LOCALAPPDATA%\CtrlRoom` on Windows.
    pub fn default_location() -> Result<AppPaths> {
        let base = dirs::data_local_dir().ok_or_else(|| anyhow::anyhow!("Cannot find the local app data folder"))?;
        Ok(AppPaths::at(base.join("CtrlRoom")))
    }
    pub fn at(data_dir: PathBuf) -> AppPaths {
        AppPaths { backups_dir: data_dir.join("Backups"), data_dir }
    }
    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("ctrlroom.sqlite")
    }
    pub fn journals(&self) -> PathBuf {
        self.data_dir.join("Transactions")
    }
    pub fn logs(&self) -> PathBuf {
        self.data_dir.join("Logs")
    }
    pub fn hidden(&self) -> PathBuf {
        self.data_dir.join("Hidden entries")
    }
    pub fn artwork(&self) -> PathBuf {
        self.data_dir.join("Artwork")
    }
    pub fn user_rules(&self) -> PathBuf {
        self.data_dir.join("user-rules.json")
    }
    pub fn ensure(&self) -> Result<()> {
        for d in [self.data_dir.clone(), self.backups_dir.clone(), self.journals(), self.logs(), self.hidden(), self.artwork()] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}

/// Facts about the computer that matter before changing files.
pub trait Host: Send + Sync {
    /// Names of running FL Studio processes (empty when FL Studio is closed).
    fn running_fl(&self) -> Vec<String>;
    /// Free bytes on the drive holding `path`, if known.
    fn free_space(&self, path: &Path) -> Option<u64>;
}

pub struct RealHost;

pub fn is_fl_process(name: &str) -> bool {
    let n = name.to_lowercase();
    n == "fl64.exe" || n == "fl.exe" || n == "fl64" || n.starts_with("fl studio") || n == "ilbridge.exe" || n == "ilbridge" || n == "flengine_x64.dll" || n == "osxfl"
}

impl Host for RealHost {
    fn running_fl(&self) -> Vec<String> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
        let mut sys = System::new();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let mut names: Vec<String> = sys
            .processes()
            .values()
            .map(|p| p.name().to_string_lossy().into_owned())
            .filter(|n| is_fl_process(n))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    fn free_space(&self, path: &Path) -> Option<u64> {
        let disks = sysinfo::Disks::new_with_refreshed_list();
        let mut p = path.to_path_buf();
        while !p.exists() {
            p = p.parent()?.to_path_buf();
        }
        let canon = std::fs::canonicalize(&p).ok()?;
        let text = canon.to_string_lossy().replace("\\\\?\\", "").to_lowercase();
        disks
            .list()
            .iter()
            .filter(|d| text.starts_with(&d.mount_point().to_string_lossy().to_lowercase()))
            .max_by_key(|d| d.mount_point().as_os_str().len())
            .map(|d| d.available_space())
    }
}

/// Test helper: a computer where we decide the answers.
#[derive(Default)]
pub struct FakeHost {
    pub fl_running: Vec<String>,
    pub free: Option<u64>,
}

impl Host for FakeHost {
    fn running_fl(&self) -> Vec<String> {
        self.fl_running.clone()
    }
    fn free_space(&self, _path: &Path) -> Option<u64> {
        self.free
    }
}
