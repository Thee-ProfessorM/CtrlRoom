//! Possible duplicates (VST2/VST3 variants, mono/stereo, copies). CtrlRoom only reports
//! them. It never deletes or hides anything on its own.

use crate::model::*;
use crate::util::normalize_name;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateMember {
    pub entry_id: String,
    pub name: String,
    pub folder: String,
    pub format: Option<String>,
    pub size: u64,
    pub preset_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub key: String,
    pub reason: String,
    pub identical: bool,
    pub members: Vec<DuplicateMember>,
}

const NOISE: [&str; 14] = ["vst3", "vst2", "vst", "x64", "64bit", "x86", "clap", "mono", "stereo", "ms", "m", "s", "aax", "au"];

/// Name with format and channel words removed: "Pro-Q 4 (VST3) Stereo" -> "proq4".
pub fn base_key(name: &str) -> String {
    let mut lowered = name.trim().to_lowercase();
    // Trailing copy numbers like "Serum (2)".
    if lowered.ends_with(')') {
        if let Some(open) = lowered.rfind('(') {
            let inner = &lowered[open + 1..lowered.len() - 1];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                lowered.truncate(open);
            }
        }
    }
    let words: Vec<String> = lowered
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !NOISE.contains(w))
        .map(str::to_string)
        .collect();
    normalize_name(&words.join(" "))
}

pub fn find(inv: &Inventory, cls: &[Classification]) -> Vec<DuplicateGroup> {
    let by_id: BTreeMap<&str, &Classification> = cls.iter().map(|c| (c.entry_id.as_str(), c)).collect();
    let mut groups: BTreeMap<(Kind, String), Vec<&Entry>> = BTreeMap::new();
    for e in &inv.entries {
        let name = by_id.get(e.id.as_str()).map(|c| c.display_name.as_str()).unwrap_or(&e.stem);
        let k = base_key(name);
        if !k.is_empty() {
            groups.entry((e.kind, k)).or_default().push(e);
        }
    }
    let mut out = Vec::new();
    for ((_, key), list) in groups {
        if list.len() < 2 {
            continue;
        }
        let members: Vec<DuplicateMember> = list
            .iter()
            .map(|e| DuplicateMember {
                entry_id: e.id.clone(),
                name: e.stem.clone(),
                folder: e.rel_dir.clone(),
                format: by_id.get(e.id.as_str()).and_then(|c| c.format.clone()),
                size: e.total_size,
                preset_hash: e.files.iter().find(|f| f.rel_path.to_lowercase().ends_with(".fst")).map(|f| f.sha256.clone()),
            })
            .collect();
        let identical = members.iter().all(|m| m.preset_hash.is_some() && m.preset_hash == members[0].preset_hash);
        let same_name = list.iter().all(|e| e.stem.eq_ignore_ascii_case(&list[0].stem));
        let reason = if identical {
            "Exact copies (same preset data)".to_string()
        } else if same_name {
            "Same name in different folders".to_string()
        } else {
            "Similar names (for example VST2 and VST3, or mono and stereo)".to_string()
        };
        out.push(DuplicateGroup { key, reason, identical, members });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_format_words() {
        assert_eq!(base_key("Pro-Q 4 (VST3)"), base_key("Pro-Q 4"));
        assert_eq!(base_key("Pro-Q 4 Stereo"), "proq4");
        assert_eq!(base_key("Serum x64"), "serum");
        assert_ne!(base_key("Pro-Q 3"), base_key("Pro-Q 4"));
        assert_eq!(base_key("Serum (2)"), "serum");
        assert_eq!(base_key("Comp (m)"), "comp");
    }
}
