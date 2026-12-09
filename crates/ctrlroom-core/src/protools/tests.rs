use super::*;
use std::fs;

fn plist(name: &str, id: &str, version: &str, copyright: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?>\n<plist version=\"1.0\"><dict>\n<key>CFBundleIdentifier</key>\n<string>{id}</string>\n<key>CFBundleName</key><string>{name}</string>\n<key>CFBundleShortVersionString</key><string>{version}</string>\n<key>NSHumanReadableCopyright</key><string>{copyright}</string>\n</dict></plist>"
    )
}

/// A fake Pro Tools plugin folder: Mac style bundles with Info.plist, Windows style
/// bundles with a version block, a vendor sub folder, a Waves shell and an unused plugin.
fn fake(root: &Path) -> PathBuf {
    let plugins = root.join("Avid").join("Audio").join("Plug-Ins");
    let mac = plugins.join("FabFilter Pro-Q 4.aaxplugin").join("Contents");
    fs::create_dir_all(mac.join("MacOS")).unwrap();
    fs::write(mac.join("Info.plist"), plist("FabFilter Pro-Q 4", "com.fabfilter.Pro-Q.AAX.4", "4.0.2", "© 2024 FabFilter. All rights reserved.")).unwrap();
    fs::write(mac.join("MacOS").join("FabFilter Pro-Q 4"), b"\xCF\xFA\xED\xFE not run").unwrap();

    let win = plugins.join("Serum.aaxplugin").join("Contents").join("x64");
    fs::create_dir_all(&win).unwrap();
    let mut dll = b"MZ\x90\x00 fake dll padding".to_vec();
    dll.extend(std::iter::repeat(0u8).take(4093));
    dll.extend(aax::test_version_string("CompanyName", "Xfer Records"));
    dll.extend(aax::test_version_string("FileVersion", "1.3.6.8"));
    fs::write(win.join("Serum.aaxplugin"), dll).unwrap();

    let sub = plugins.join("Valhalla").join("ValhallaVintageVerb.aaxplugin").join("Contents");
    fs::create_dir_all(&sub).unwrap();
    fs::create_dir_all(plugins.join("WaveShell1-AAX 15.4.aaxplugin").join("Contents")).unwrap();
    fs::write(plugins.join("readme.txt"), "not a plugin").unwrap();

    let unused = root.join("Avid").join("Audio").join(UNUSED_FOLDER);
    fs::create_dir_all(unused.join("Old Comp.aaxplugin").join("Contents")).unwrap();
    plugins
}

#[test]
fn finds_bundles_and_reads_facts() {
    let t = tempfile::tempdir().unwrap();
    let plugins = fake(t.path());
    let found = aax::find_bundles(&plugins);
    assert_eq!(found.len(), 4, "{found:?}");

    let pq = aax::read_bundle(&plugins.join("FabFilter Pro-Q 4.aaxplugin"), &plugins);
    assert_eq!(pq.vendor.as_deref(), Some("FabFilter"));
    assert_eq!(pq.version.as_deref(), Some("4.0.2"));
    assert_eq!(pq.product, None, "same as folder name");

    let serum = aax::read_bundle(&plugins.join("Serum.aaxplugin"), &plugins);
    assert_eq!(serum.vendor.as_deref(), Some("Xfer Records"));
    assert_eq!(serum.version.as_deref(), Some("1.3.6.8"));

    let vv = aax::read_bundle(&plugins.join("Valhalla").join("ValhallaVintageVerb.aaxplugin"), &plugins);
    assert_eq!(vv.subfolder.as_deref(), Some("Valhalla"));
    assert_eq!(vv.vendor, None, "no evidence, stays unknown");
}

#[test]
fn scan_builds_entries_without_files() {
    let t = tempfile::tempdir().unwrap();
    let plugins = fake(t.path());
    let rules = Rules::bundled().unwrap();
    let inv = scan(&plugins, &rules).unwrap();
    assert_eq!(inv.entries.len(), 5);
    assert!(inv.entries.iter().all(|e| e.files.is_empty() && e.id.starts_with("pt:")));
    let serum = inv.entries.iter().find(|e| e.stem == "Serum").unwrap();
    assert_eq!(serum.kind, Kind::Generator);
    let old = inv.entries.iter().find(|e| e.stem == "Old Comp").unwrap();
    assert_eq!(old.nfo.get("enabled").map(String::as_str), Some("no"));
    assert!(inv.problems.iter().any(|p| p.message.contains("WaveShell") && !p.blocking));

    let cls = crate::classify::classify_all(&rules, &inv, &Default::default());
    let pq = cls.iter().find(|c| c.display_name == "FabFilter Pro-Q 4").unwrap();
    assert_eq!(pq.category.as_deref(), Some("EQ"));
    assert_eq!(pq.manufacturer.as_deref(), Some("FabFilter"));
    let vv = cls.iter().find(|c| c.display_name == "ValhallaVintageVerb").unwrap();
    assert_eq!(vv.category.as_deref(), Some("Reverb"));
    assert_eq!(vv.format.as_deref(), Some("AAX"));
}

#[test]
fn scan_never_writes() {
    let t = tempfile::tempdir().unwrap();
    let plugins = fake(t.path());
    let before = snapshot(t.path());
    scan(&plugins, &Rules::bundled().unwrap()).unwrap();
    assert_eq!(before, snapshot(t.path()));
}

fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.push((p.to_string_lossy().into_owned(), Vec::new()));
                stack.push(p);
            } else {
                out.push((p.to_string_lossy().into_owned(), fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn resolves_user_choices() {
    let t = tempfile::tempdir().unwrap();
    let plugins = fake(t.path());
    let audio = plugins.parent().unwrap();
    assert_eq!(resolve_user_choice(audio), Some(plugins.clone()));
    assert_eq!(resolve_user_choice(&plugins), Some(plugins.clone()));
    assert_eq!(resolve_user_choice(&audio.join(UNUSED_FOLDER)), Some(plugins.clone()));
    assert_eq!(describe(&plugins).unused_count, 1);
}

#[test]
fn copyright_and_bundle_id_vendors() {
    assert_eq!(aax::vendor_from_copyright("Copyright 2019-2024 Soundtoys, Inc."), Some("Soundtoys, Inc".into()));
    assert_eq!(aax::vendor_from_copyright("©2023 Universal Audio"), Some("Universal Audio".into()));
    assert_eq!(aax::vendor_from_bundle_id("com.fabfilter.Pro-Q.AAX"), Some("Fabfilter".into()));
    assert_eq!(aax::vendor_from_bundle_id("Pro-Q"), None);
}
