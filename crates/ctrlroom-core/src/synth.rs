//! Builds a fake FL Studio Plugin database for tests and demos. It mirrors the real
//! layout (Effects, Generators, Installed with format sub folders and .nfo files) and
//! includes the awkward cases CtrlRoom must survive.

use anyhow::Result;
use std::fs;
use std::path::Path;

/// 1x1 PNG.
pub const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F,
    0x15, 0xC4, 0x89, 0, 0, 0, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0, 0x05, 0x00, 0x01, 0xFF,
    0x5C, 0xCD, 0xFF, 0x69, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn bmp() -> Vec<u8> {
    // 1x1 24-bit BMP.
    let mut b = vec![0x42, 0x4D, 58, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 24, 0];
    b.extend_from_slice(&[0; 24]);
    b.extend_from_slice(&[0x5D, 0xA6, 0xEF, 0]);
    b
}

fn fst(name: &str) -> Vec<u8> {
    // Not a real FL preset, just distinct bytes per entry.
    let mut v = b"FLhd\x06\x00\x00\x00CTRLROOM-SYNTHETIC-PRESET\x00".to_vec();
    v.extend_from_slice(name.as_bytes());
    v
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(path, bytes)?;
    Ok(())
}

/// Add one favorite entry (.fst, optional .nfo and thumbnail) in `dir`.
pub fn entry(dir: &Path, stem: &str, nfo_name: Option<&str>, thumb: Option<&str>) -> Result<()> {
    write(&dir.join(format!("{stem}.fst")), &fst(stem))?;
    if let Some(n) = nfo_name {
        write(&dir.join(format!("{stem}.nfo")), format!("ps_name={n}\r\n").as_bytes())?;
    }
    match thumb {
        Some("png") => write(&dir.join(format!("{stem}.png")), PNG)?,
        Some("bmp") => write(&dir.join(format!("{stem}.bmp")), &bmp())?,
        _ => {}
    }
    Ok(())
}

/// Add one plugin to FL Studio's Installed inventory.
pub fn installed(root: &Path, kind_folder: &str, format: &str, name: &str, vendor: &str) -> Result<()> {
    let ty = if kind_folder == "Effects" { 0 } else { 1 };
    let body = format!("ps_name={name}\r\nps_file_vendorname_0={vendor}\r\nps_file_type_0={ty}\r\nps_file_name_0={name}\r\n");
    write(&root.join("Installed").join(kind_folder).join(format).join(format!("{name}.nfo")), body.as_bytes())
}

const USER_FAVORITES: [(&str, &str, &str); 30] = [
    ("COMP FET Compressor", "FET Compressor", ""),
    ("COMP Gem Comp LA", "Gem Comp LA", "Overloud"),
    ("COMP Gem Comp76", "Gem Comp76", "Overloud"),
    ("COMP Gem Comp160", "Gem Comp160", "Overloud"),
    ("COMP Gem Comp670", "Gem Comp670", "Overloud"),
    ("COMP Ghz LA-210 3 B1", "Ghz LA-210 3", "Goodhertz"),
    ("COMP Ghz Vulf Compressor 3", "Ghz Vulf Compressor 3", "Goodhertz Inc"),
    ("COMP The Glue", "The Glue", "Cytomic"),
    ("COMP Tube-Tech CL 1B", "Tube-Tech CL 1B", "Softube"),
    ("DELAY Comeback Kid", "Comeback Kid", "Baby Audio"),
    ("EQ Fresh Air", "Fresh Air", "Slate Digital"),
    ("EQ Pro-Q 4", "Pro-Q 4", "FabFilter"),
    ("EQ smartEQ4", "smartEQ4", "sonible"),
    ("FX Bass XXL", "Bass XXL", ""),
    ("FX ICONS", "ICONS", ""),
    ("FX RC-20 Retro Color", "RC-20 Retro Color", "XLN Audio"),
    ("FX RX950", "RX950", ""),
    ("FX Super VHS", "Super VHS", "Baby Audio"),
    ("FX The Fixers", "The Fixers", ""),
    ("FX TONEFLX", "TONEFLX", ""),
    ("LIMITER Fruity Limiter", "Fruity Limiter", "Image-Line"),
    ("LIMITER Uni-L", "Uni-L", ""),
    ("MASTER Master Plan v1.5", "Master Plan", ""),
    ("MASTER Ozone 12", "Ozone 12", "iZotope"),
    ("MASTER smartLimit", "smartLimit", "sonible"),
    ("REVERB ValhallaFutureVerb", "ValhallaFutureVerb", "Valhalla DSP, LLC"),
    ("REVERB ValhallaVintageVerb", "ValhallaVintageVerb", "Valhalla DSP, LLC"),
    ("STRIP Tube-Tech Classic Channel", "Tube-Tech Classic Channel", "Softube"),
    ("STRIP Virtual Mix Rack", "Virtual Mix Rack", "Slate Digital"),
    ("VOX Xvox Pro", "Xvox Pro", ""),
];

/// Build the standard synthetic database at `root` (which must not exist yet or be empty).
/// `extra` adds that many generated entries to simulate a large library.
pub fn build(root: &Path, extra: usize) -> Result<()> {
    fs::create_dir_all(root)?;
    let fx = root.join("Effects");
    let gen = root.join("Generators");

    // Installed inventory (read only for CtrlRoom).
    for (_, name, vendor) in USER_FAVORITES {
        if !vendor.is_empty() {
            let fmt = if name.starts_with("Fruity") { "Fruity" } else { "VST3" };
            installed(root, "Effects", fmt, name, vendor)?;
        }
    }
    installed(root, "Effects", "VST", "Pro-Q 4", "FabFilter")?;
    installed(root, "Effects", "VST3", "Pro-C 2", "FabFilter")?;
    installed(root, "Effects", "VST3", "Decapitator", "Soundtoys")?;
    installed(root, "Effects", "VST3", "EchoBoy", "Soundtoys")?;
    installed(root, "Effects", "VST3", "CLA-76", "Waves")?;
    installed(root, "Effects", "VST3", "1176 Classic Limiter Collection", "Universal Audio (UADx)")?;
    installed(root, "Effects", "New", "Pro-Q 4", "FabFilter")?;
    installed(root, "Generators", "VST3", "Serum", "Xfer Records")?;
    installed(root, "Generators", "VST3", "Kontakt 8", "Native Instruments GmbH")?;
    installed(root, "Generators", "VST3", "Omnisphere", "Spectrasonics")?;
    installed(root, "Generators", "VST3", "Keyscape", "Spectrasonics")?;
    installed(root, "Generators", "Fruity", "Sytrus", "Image-Line")?;
    write(&root.join("Installed").join("Effects").join("VerifiedIDs.nfo"), b"ids=1\r\n")?;

    // The user's own favorites, flat in Effects, as in their FL Studio.
    for (i, (stem, _, _)) in USER_FAVORITES.iter().enumerate() {
        let thumb = match i % 3 {
            0 => Some("png"),
            1 => Some("bmp"),
            _ => None,
        };
        entry(&fx, stem, None, thumb)?;
    }

    // Some entries already sorted into old folders.
    entry(&fx.join("Old Stuff").join("Dynamics"), "Pro-C 2", Some("Pro-C 2"), Some("png"))?;
    entry(&fx.join("Reverb"), "Mystery Space", None, None)?;
    entry(&fx.join("Fruity"), "Fruity Parametric EQ 2", Some("Fruity Parametric EQ 2"), None)?;
    entry(&fx, "Decapitator", Some("Decapitator"), Some("png"))?;
    entry(&fx, "EchoBoy", Some("EchoBoy"), None)?;
    entry(&fx, "CLA-76", Some("CLA-76"), None)?;
    // Hardware name, real maker comes from the Installed data.
    entry(&fx, "1176 Classic Limiter Collection", None, None)?;

    // Duplicates: same name in two folders, and different case in two folders.
    entry(&fx.join("Mixing"), "EQ Pro-Q 4", None, None)?;
    entry(&fx.join("A"), "pro-c 2", None, None)?;
    // VST2 / VST3 style variants.
    entry(&fx, "Saturn 2 (VST3)", None, None)?;
    entry(&fx, "Saturn 2", None, None)?;

    // Missing pieces and odd files.
    write(&fx.join("Only Info.nfo"), b"ps_name=Only Info\r\n")?; // .nfo without .fst
    entry(&fx, "No Thumb No Info", None, None)?;
    entry(&fx, "Ünïcode Vèrb Ω", None, Some("png"))?;
    entry(&fx, "Weird Extras", None, None)?;
    write(&fx.join("Weird Extras.xyz"), b"unknown companion file")?;
    write(&fx.join("desktop.ini"), b"[.ShellClassInfo]\r\n")?;
    write(&fx.join("Reverb").join("readme.txt"), b"user note")?;
    let long = format!("Very Long Name {}", "x".repeat(60));
    entry(&fx, &long, None, None)?;
    fs::create_dir_all(fx.join("Empty Folder"))?;

    // A read-only file.
    let ro = fx.join("Read Only Plugin.fst");
    write(&ro, &fst("Read Only Plugin"))?;
    let mut perms = fs::metadata(&ro)?.permissions();
    perms.set_readonly(true);
    fs::set_permissions(&ro, perms)?;

    // Generators.
    entry(&gen, "Serum", Some("Serum"), Some("png"))?;
    entry(&gen, "Kontakt 8", Some("Kontakt 8"), Some("bmp"))?;
    entry(&gen, "Omnisphere", Some("Omnisphere"), None)?;
    entry(&gen.join("Keys"), "Keyscape", Some("Keyscape"), None)?;
    entry(&gen, "Sytrus", Some("Sytrus"), None)?;
    entry(&gen, "Mystery Box", None, None)?;
    entry(&gen, "SYNTH My Lead", None, None)?;

    for i in 0..extra {
        let words = ["Comp", "Verb", "Delay", "EQ", "Synth", "Tape", "Chorus", "Meter", "Thing"];
        let w = words[i % words.len()];
        let dir = if w == "Synth" { &gen } else { &fx };
        entry(dir, &format!("Generated {w} {i:05}"), None, if i % 4 == 0 { Some("png") } else { None })?;
    }
    Ok(())
}
