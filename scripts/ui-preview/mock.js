(() => {
  const P = [
    // name, kind, maker, category, sub, format, fav, conf, prefix, art, new
    ["EQ Pro-Q 4","effect","FabFilter","EQ","Dynamic","VST3",1,1,"EQ",1],
    ["COMP Gem Comp76","effect","Arturia","Dynamics","FET","VST3",1,1,"COMP",1],
    ["COMP Pro-C 2","effect","FabFilter","Dynamics","VCA","VST3",1,1,"COMP",0],
    ["LIMITER Pro-L 2","effect","FabFilter","Mastering","Limiter","VST3",1,1,"LIMITER",1],
    ["MASTER Ozone 12","effect","iZotope","Mastering","Suite","VST3",1,1,"MASTER",1],
    ["REVERB Valhalla VintageVerb","effect","Valhalla DSP","Reverb","Algorithmic","VST3",1,1,"REVERB",0],
    ["DELAY EchoBoy","effect","Soundtoys","Delay","Tape","VST3",1,1,"DELAY",1],
    ["VOX Xvox Pro","effect","Antares","Vocal Processing",null,"VST3",1,1,"VOX",0],
    ["STRIP SSL Native Channel Strip 2","effect","Solid State Logic","Channel Strips","Console","VST3",1,1,"STRIP",1],
    ["FX Portal","effect","Output","Creative FX","Granular","VST3",1,1,"FX",0],
    ["Decapitator","effect","Soundtoys","Saturation","Analog","VST",0,0.92,null,0],
    ["Auto-Tune Pro X","effect","Antares","Pitch Correction",null,"VST3",0,0.95,null,1],
    ["Pro-R 2","effect","FabFilter","Reverb","Algorithmic","VST3",0,0.95,null,0],
    ["Fruity Parametric EQ 2","effect","Image-Line","EQ",null,"Fruity",0,0.95,null,1],
    ["Fruity Limiter","effect","Image-Line","Dynamics","Limiter","Fruity",0,0.9,null,0],
    ["Soothe2","effect","oeksound","Dynamics","Resonance","VST3",0,0.7,null,0],
    ["Ozone Imager 2","effect","iZotope","Stereo Imaging",null,"VST3",0,0.88,null,0],
    ["RX 11 De-click","effect","iZotope","Restoration",null,"VST3",0,0.9,null,0],
    ["Youlean Loudness Meter 2","effect","Youlean","Metering",null,"VST3",0,0.9,null,0],
    ["Kickstart 2","effect","Nicky Romero","Dynamics","Ducking","VST3",0,0.6,null,0],
    ["CamelCrusher","effect",null,null,null,"VST",0,0,null,0,1],
    ["OTT","effect","Xfer Records","Dynamics","Multiband","VST3",0,0.65,null,0,1],
    ["Serum 2","generator","Xfer Records","Synthesizers","Wavetable","VST3",1,1,null,1],
    ["Vital","generator","Matt Tytel","Synthesizers","Wavetable","VST3",0,0.95,null,0],
    ["Sylenth1","generator","LennarDigital","Synthesizers","Virtual Analog","VST",0,0.95,null,1],
    ["Omnisphere","generator","Spectrasonics","Instrument Suites",null,"VST",1,0.95,null,1],
    ["Kontakt 8","generator","Native Instruments","Samplers",null,"VST3",0,0.95,null,0],
    ["Keyscape","generator","Spectrasonics","Keys and Pianos",null,"VST",0,0.95,null,0],
    ["FPC","generator","Image-Line","Drums and Percussion",null,"Fruity",0,0.95,null,1],
    ["Trilian","generator","Spectrasonics","Bass",null,"VST",0,0.9,null,0],
    ["Nexus 5","generator","reFX","Romplers",null,"VST3",0,0.9,null,0,1],
    ["Pigments 6","generator","Arturia","Synthesizers",null,"VST3",0,0.55,null,0],
    ["Labs","generator","Spitfire Audio",null,null,"VST3",0,0,null,0],
  ];
  const now = new Date();
  const items = P.map((p, i) => {
    const [name, kind, maker, cat, sub, format, fav, conf, prefix, art, isNew] = p;
    const dir = kind === "effect" ? "Effects/Fx" : "Generators/Instrument-Synth";
    const num = { EQ: "01", Dynamics: "02", Saturation: "03", Reverb: "04", Delay: "05", Mastering: "09", "Vocal Processing": "14", "Channel Strips": "15" }[cat] || "10";
    return {
      entry_id: "e" + i, kind, display_name: name, plugin_key: name.toLowerCase(), prefix, manufacturer: maker,
      manufacturer_source: maker ? "bundled_rule" : "unknown", category: cat, subcategory: sub,
      category_source: prefix ? "user_prefix" : cat ? "bundled_rule" : "unknown", confidence: conf, tags: i === 1 ? ["vocals", "drums"] : [],
      format, reasons: cat ? [prefix ? `Your name starts with ${prefix}` : `${name} is in the CtrlRoom plugin library`] : [],
      favorite: !!fav, notes: "", custom_folder: null, hidden: false, overridden: i === 5, stem: name, rel_dir: dir,
      files: [`${dir}/${name}.fst`, `${dir}/${name}.nfo`], has_thumbnail: false, last_used: new Date(now - i * 9e8).toISOString(),
      used_in: 40 - i, last_project: "Night Drive.flp", has_custom_artwork: false, first_seen: null, is_new: !!isNew,
      proposed_dir: cat ? `${kind === "effect" ? "Effects" : "Generators"}/${num} - ${cat}/${maker ?? "Unknown"}` : `${kind === "effect" ? "Effects" : "Generators"}/99 - Uncategorized`,
      proposed_name: null, collections: i < 3 ? [1] : [],
    };
  });
  const effCats = ["EQ","Dynamics","Saturation","Reverb","Delay","Modulation","Pitch Correction","Stereo Imaging","Mastering","Creative FX","Restoration","Metering","Utility","Vocal Processing","Channel Strips"];
  const genCats = ["Synthesizers","Samplers","Keys and Pianos","Drums and Percussion","Bass","Guitars","Orchestral","Modular","Romplers","Instrument Suites"];
  const layout = { mode: "hybrid", numbered: true, effect_categories: effCats.map((n, i) => ({ name: n, number: i + 1 })), generator_categories: genCats.map((n, i) => ({ name: n, number: i + 1 })), uncategorized: { name: "Uncategorized", number: 99 }, unknown_manufacturer: "Unknown", strip_prefixes: false, subcategory_folders: false, include_empty: false, custom_paths: {}, icons: true, keep_folders: ["FAVORITES"] };
  const status = { db_path: "C:\\Users\\you\\Documents\\Image-Line\\FL Studio\\Presets\\Plugin database", db_ok: true, fl_running: window.__FL_OPEN ? ["FL64.exe"] : [], last_scan: now.toISOString(), pending_recovery: [], data_dir: "", backups_dir: "", layout, version: "0.1.6" };
  const lib = { root: status.db_path, items, problems: [], installed_count: 212, loose_files: 0, diff: { new_entries: [], removed_entries: [], first_scan: true }, last_scan: now.toISOString(), pending_changes: 31 };
  const rules = { effect_categories: effCats.map((n, i) => ({ name: n, number: i + 1, aliases: [], subcategories: [] })), generator_categories: genCats.map((n, i) => ({ name: n, number: i + 1, aliases: [], subcategories: [] })), uncategorized: { name: "Uncategorized", number: 99 } };
  const H = {
    status: () => status, settings: () => ({ db_path: status.db_path, backups_dir: null, view: window.__VIEW || "grid" }),
    scan: () => lib, library: () => lib, update_entries: () => lib, categories: () => rules,
    collections: () => [{ id: 1, name: "Vocal Chain", members: ["e0", "e1", "e2"] }, { id: 2, name: "808 Bus", members: [] }],
    duplicates: () => [{ key: "k", reason: "Same plugin", identical: true, members: [] }], thumbnail: () => null,
    set_view: () => null, "plugin:app|version": () => "0.1.6", "plugin:updater|check": () => null,
    backups: () => [], usage_info: () => ({ folders: [], scanned_at: null, projects: 0, unreadable: 0 }), removed: () => [], profiles: () => [],
  };
  let cb = 0;
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => { const f = H[cmd]; if (!f) { console.warn("mock: no", cmd); return null; } return JSON.parse(JSON.stringify(f(args))); },
    transformCallback: () => ++cb, unregisterCallback: () => {}, convertFileSrc: (p) => p, metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
})();
