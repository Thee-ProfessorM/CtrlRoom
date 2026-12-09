use super::*;
use std::fs;

fn vst3(dir: &Path, file: &str, name: &str, vendor: &str, cats: &[&str]) {
    let res = dir.join(file).join("Contents").join("Resources");
    fs::create_dir_all(&res).unwrap();
    let cats = cats.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
    fs::write(
        res.join("moduleinfo.json"),
        format!(r#"{{"Name":"{name}","Classes":[{{"Category":"Audio Module Class","Name":"{name}","Vendor":"{vendor}","Sub Categories":[{cats}],}}],}}"#),
    )
    .unwrap();
}

fn setup() -> (tempfile::TempDir, Vec<PathBuf>) {
    let t = tempfile::tempdir().unwrap();
    let v3 = t.path().join("VST3");
    let v2 = t.path().join("VST2");
    fs::create_dir_all(&v2).unwrap();
    vst3(&v3, "FabFilter Pro-Q 4.vst3", "Pro-Q 4", "FabFilter", &["Fx", "EQ"]);
    vst3(&v3, "Serum.vst3", "Serum", "Xfer Records", &["Instrument", "Synth"]);
    vst3(&v3, "Mystery.vst3", "Mystery Box", "Small Maker", &["Fx", "Dynamics"]);
    fs::write(v2.join("Pro-Q 4.dll"), b"x").unwrap();
    fs::write(v2.join("ValhallaVintageVerb.dll"), b"x").unwrap();
    fs::write(v2.join("Zyxw.dll"), b"x").unwrap();
    fs::write(v2.join("readme.txt"), b"x").unwrap();
    // CLAP and AU are not loaded by Reason and must be skipped.
    fs::write(v2.join("Other.clap"), b"x").unwrap();
    let dirs = vec![v3, v2];
    (t, dirs)
}

#[test]
fn scans_reason_plugins_and_merges_vst2_vst3() {
    let (t, dirs) = setup();
    let rules = Rules::bundled().unwrap();
    let inv = scan_with(&t.path().join("Reason Studios"), &dirs, &rules).unwrap();
    let names: Vec<_> = inv.entries.iter().map(|e| (e.stem.as_str(), e.kind)).collect();
    assert!(names.contains(&("Pro-Q 4", Kind::Effect)));
    assert!(names.contains(&("Serum", Kind::Generator)));
    assert_eq!(inv.entries.iter().filter(|e| e.stem.contains("Pro-Q")).count(), 1, "VST2 and VST3 copies are one device");
    let q = inv.entries.iter().find(|e| e.stem == "Pro-Q 4").unwrap();
    assert_eq!(q.nfo.get("formats").map(String::as_str), Some("VST3, VST"));
    assert!(q.id.starts_with("rs:effect:"));
    assert!(!inv.entries.iter().any(|e| e.stem == "Other" || e.stem == "readme"));
    // Missing Reason folder and the unknown plugin are reported, but nothing blocks.
    assert!(inv.problems.iter().all(|p| !p.blocking));
    assert!(inv.problems.iter().any(|p| p.message.contains("Zyxw")));
}

#[test]
fn classifies_and_previews_tags() {
    let (t, dirs) = setup();
    let rules = Rules::bundled().unwrap();
    let inv = scan_with(&t.path().join("Reason Studios"), &dirs, &rules).unwrap();
    let classes = classify::classify_all(&rules, &inv, &HashMap::new());
    let cat = |n: &str| classes.iter().find(|c| c.display_name == n).and_then(|c| c.category.clone());
    assert_eq!(cat("Pro-Q 4").as_deref(), Some("EQ"));
    assert_eq!(cat("Serum").as_deref(), Some("Synthesizers"));
    assert_eq!(cat("Mystery Box").as_deref(), Some("Dynamics"), "uses the plugin's own VST3 category");
    assert_eq!(cat("ValhallaVintageVerb").as_deref(), Some("Reverb"));
    assert_eq!(cat("Zyxw"), None, "unknown stays unknown");
    let mb = classes.iter().find(|c| c.display_name == "Mystery Box").unwrap();
    assert_eq!(mb.manufacturer.as_deref(), Some("Small Maker"));

    let p = preview(&inv, &classes);
    assert_eq!(p.devices.len(), inv.entries.len());
    assert_eq!(p.uncategorized, 1);
    assert!(p.tag_counts.iter().any(|(t, n)| t == "EQ" && *n == 1));
}

#[test]
fn user_corrections_win_for_reason_devices() {
    let (t, dirs) = setup();
    let rules = Rules::bundled().unwrap();
    let inv = scan_with(&t.path().join("Reason Studios"), &dirs, &rules).unwrap();
    let id = inv.entries.iter().find(|e| e.stem == "Zyxw").unwrap().id.clone();
    let mut ov = HashMap::new();
    ov.insert(id.clone(), Override { category: Some("Delay".into()), favorite: Some(true), ..Default::default() });
    let classes = classify::classify_all(&rules, &inv, &ov);
    let c = classes.iter().find(|c| c.entry_id == id).unwrap();
    assert_eq!(c.category.as_deref(), Some("Delay"));
    assert!(c.favorite);
}

#[test]
fn inspects_metadata_shape_without_values_or_changes() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("Reason Studios");
    let s = inspect_metadata(&root);
    assert!(!s.exists);
    let path = device_metadata_path(&root);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let body = r#"{"version":1,"devices":{"a":{"tags":["Secret Tag"]}}}"#;
    fs::write(&path, body).unwrap();
    let s = inspect_metadata(&root);
    assert!(s.exists && s.valid_json);
    assert!(s.shape.iter().any(|l| l.starts_with("devices: group of 1")));
    assert!(!s.shape.iter().any(|l| l.contains("Secret Tag")), "values are never shown");
    assert_eq!(fs::read_to_string(&path).unwrap(), body, "file unchanged");
}
