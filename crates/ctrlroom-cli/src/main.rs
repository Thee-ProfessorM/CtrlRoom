//! Developer tool for the CtrlRoom engine. Not needed by normal users.
//!
//! ctrlroom-cli synth <folder> [extra]          build a fake FL Studio plugin database
//! ctrlroom-cli scan <database>                 read-only scan, prints JSON
//! ctrlroom-cli plan <database> [data-dir]      print the proposed folders as JSON
//! ctrlroom-cli library <database> [data-dir]   print what the app would show, as JSON
//! ctrlroom-cli dump <database> [data-dir]      everything the interface shows, as JSON
//! ctrlroom-cli apply <database> <data-dir>     apply the plan (synthetic data only!)
//! ctrlroom-cli reason [reason-folder]          read-only: Reason plugins, proposed tags, tag file shape

use anyhow::{bail, Result};
use ctrlroom_core::env::{AppPaths, RealHost};
use ctrlroom_core::{inventory, synth, Engine};
use std::path::PathBuf;

fn engine(db: &str, data: Option<&String>) -> Result<Engine> {
    let data = data.map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("ctrlroom-cli-data"));
    let mut e = Engine::open(AppPaths::at(data), Box::new(RealHost))?;
    e.set_db_path(&PathBuf::from(db))?;
    e.scan()?;
    Ok(e)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    match cmd {
        "synth" => {
            let Some(dir) = args.get(1) else { bail!("usage: synth <folder> [extra]") };
            let extra = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            synth::build(&PathBuf::from(dir), extra)?;
            println!("Synthetic database created at {dir}");
        }
        "scan" => {
            let inv = inventory::scan(&PathBuf::from(args.get(1).expect("database path")))?;
            println!("{}", serde_json::to_string_pretty(&inv)?);
        }
        "plan" => {
            let e = engine(args.get(1).expect("database path"), args.get(2))?;
            println!("{}", serde_json::to_string_pretty(&e.plan()?)?);
        }
        "library" => {
            let e = engine(args.get(1).expect("database path"), args.get(2))?;
            println!("{}", serde_json::to_string_pretty(&e.library()?)?);
        }
        "apply" => {
            let (Some(db), Some(data)) = (args.get(1), args.get(2)) else { bail!("usage: apply <database> <data-dir>") };
            let mut e = engine(db, Some(data))?;
            let r = e.apply(&Default::default())?;
            println!("{}", serde_json::to_string_pretty(&r)?);
        }
        "dump" => {
            // Everything the interface needs, for interface tests and screenshots.
            let e = engine(args.get(1).expect("database path"), args.get(2))?;
            let out = serde_json::json!({
                "status": e.status(),
                "library": e.library()?,
                "plan": e.plan()?,
                "duplicates": e.duplicates()?,
                "categories": e.rules_categories(),
                "backups": e.backups()?,
            });
            println!("{}", serde_json::to_string(&out)?);
        }
        "reason" => {
            // Read only. Lists Reason's plugins and the tags CtrlRoom would give them.
            use ctrlroom_core::{classify, reason};
            let root = args.get(1).map(PathBuf::from).or_else(reason::default_root).expect("Reason folder");
            let rules = classify::Rules::bundled()?;
            let inv = reason::scan(&root)?;
            let classes = classify::classify_all(&rules, &inv, &Default::default());
            let out = serde_json::json!({
                "metadata": reason::inspect_metadata(&root),
                "problems": inv.problems,
                "preview": reason::preview(&inv, &classes),
            });
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        _ => {
            eprintln!("commands: synth, scan, plan, library, dump, apply, reason");
        }
    }
    Ok(())
}
