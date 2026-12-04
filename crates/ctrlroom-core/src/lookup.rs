//! Look up what an unknown plugin does, by searching its name on the web.
//!
//! Only runs when the user asks. The app sends the search words and reads the result
//! titles and short descriptions. This module turns that text into a suggested category.
//! A suggestion is never applied on its own: the user accepts or skips each one, and an
//! accepted one becomes a pending change that still needs Preview and Apply.

use crate::model::Kind;
use serde::{Deserialize, Serialize};

/// One web search result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebHit {
    pub title: String,
    pub snippet: String,
    pub url: String,
}

/// A suggested category with the text that supports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub category: String,
    /// 0 to 1. Capped below CtrlRoom's "Sure" level, because a web guess is only a guess.
    pub confidence: f32,
    /// The words that matched, like "reverb".
    pub words: Vec<String>,
    /// A short quote from a search result, shown to the user.
    pub evidence: String,
    pub source_url: String,
    /// Runner-up category, if close.
    pub other: Option<String>,
}

/// Words people use to describe each kind of plugin. Effects and instruments are separate,
/// so a "drum bus compressor" is never called a drum instrument.
const EFFECT_WORDS: &[(&str, &[&str])] = &[
    ("EQ", &["equalizer", "equaliser", "eq plugin", "parametric eq", "dynamic eq", "graphic eq", "filter plugin"]),
    ("Dynamics", &["compressor", "compression", "limiter", "gate", "expander", "transient shaper", "transient designer", "multiband compressor", "clipper", "ducker", "sidechain"]),
    ("Saturation", &["saturation", "saturator", "distortion", "overdrive", "tape emulation", "tape machine", "harmonic exciter", "exciter", "bitcrusher", "bit crusher", "lo-fi", "lofi", "warmth", "tube"]),
    ("Reverb", &["reverb", "reverberation", "convolution", "room simulator", "plate reverb", "hall reverb"]),
    ("Delay", &["delay", "echo", "tape delay", "ping pong"]),
    ("Modulation", &["chorus", "flanger", "phaser", "tremolo", "vibrato", "rotary", "ensemble", "modulation effect"]),
    ("Pitch Correction", &["pitch correction", "auto-tune", "autotune", "tuning", "pitch shifter", "pitch shift", "harmonizer", "formant"]),
    ("Stereo Imaging", &["stereo imager", "stereo imaging", "stereo widener", "widener", "stereo width", "panner", "mid/side", "mid-side"]),
    ("Mastering", &["mastering", "loudness maximizer", "maximizer", "mastering suite", "mastering chain"]),
    ("Creative FX", &["glitch", "granular", "stutter", "multi-effect", "multi effect", "multi-fx", "creative effect", "sound design", "beat repeat", "gross beat", "filter sequencer", "texture"]),
    ("Restoration", &["noise reduction", "denoise", "de-noise", "declick", "de-click", "dereverb", "de-reverb", "restoration", "repair", "hum removal"]),
    ("Metering", &["meter", "metering", "analyzer", "analyser", "spectrum analyzer", "loudness meter", "lufs", "oscilloscope", "tuner"]),
    ("Utility", &["utility", "gain plugin", "routing", "midi tool", "stem separation", "stem splitter", "sample finder", "chord generator", "chord tool", "midi generator", "melody generator"]),
    ("Vocal Processing", &["vocal", "vocals", "de-esser", "deesser", "vocal chain", "voice", "vocoder", "talkbox"]),
    ("Channel Strips", &["channel strip", "console emulation", "console strip", "mixing console"]),
];

const GENERATOR_WORDS: &[(&str, &[&str])] = &[
    ("Synthesizers", &["synthesizer", "synthesiser", "synth", "wavetable", "subtractive", "fm synthesis", "analog synth", "virtual analog", "polysynth"]),
    ("Samplers", &["sampler", "sample player", "sample-based", "slicer", "chopper", "loop player"]),
    ("Keys and Pianos", &["piano", "electric piano", "keys", "organ", "rhodes", "wurlitzer", "clavinet"]),
    ("Drums and Percussion", &["drum machine", "drum sampler", "drum synth", "drums", "drum", "percussion", "808", "kick", "beat maker"]),
    ("Bass", &["bass synth", "bass instrument", "808 bass", "bass guitar", "sub bass"]),
    ("Guitars", &["guitar", "acoustic guitar", "electric guitar"]),
    ("Orchestral", &["orchestral", "orchestra", "strings", "brass", "woodwinds", "cinematic", "choir"]),
    ("Modular", &["modular", "eurorack", "patchable"]),
    ("Romplers", &["rompler", "preset-based", "sound library", "workstation", "expansion packs", "presets player"]),
    ("Instrument Suites", &["instrument suite", "bundle of instruments", "collection of instruments"]),
    ("Utility", &["midi generator", "chord generator", "melody generator", "arpeggiator", "sequencer", "midi tool"]),
];

/// Web search words for a plugin.
pub fn search_query(display_name: &str, manufacturer: Option<&str>) -> String {
    let base = crate::art::search_query(display_name, manufacturer);
    let base = base.trim_end_matches(" plugin");
    format!("{base} audio plugin vst")
}

pub fn bing_web_url(query: &str) -> String {
    let img = crate::art::bing_images_url(query);
    let q = img.split("q=").nth(1).and_then(|s| s.split('&').next()).unwrap_or("");
    format!("https://www.bing.com/search?q={q}&setlang=en-US&cc=US")
}

/// Read results from a Bing web search page: `<li class="b_algo">` blocks with an `<h2>` title
/// link and a `<p>` description.
pub fn parse_bing_web(html: &str, max: usize) -> Vec<WebHit> {
    let mut out = Vec::new();
    for block in html.split("<li class=\"b_algo\"").skip(1) {
        let block = block.split("</li>").next().unwrap_or(block);
        let Some(h2) = between(block, "<h2", "</h2>") else { continue };
        let url = attr(h2, "href").unwrap_or_default();
        let title = text(h2.split_once('>').map(|x| x.1).unwrap_or(h2));
        let snippet = between(block, "<p", "</p>").map(|p| text(p.split_once('>').map(|x| x.1).unwrap_or(p))).unwrap_or_default();
        if title.is_empty() || !crate::art::is_http(&url) {
            continue;
        }
        out.push(WebHit { title, snippet, url });
        if out.len() >= max {
            break;
        }
    }
    out
}

/// Pick a category from search results. Each result counts once per category, titles count
/// double, and the winner must clearly beat the runner-up. Returns None when unsure.
pub fn suggest(kind: Kind, plugin_name: &str, hits: &[WebHit], allowed: &[String]) -> Option<Suggestion> {
    let table = match kind {
        Kind::Effect => EFFECT_WORDS,
        Kind::Generator => GENERATOR_WORDS,
    };
    let name_l = plugin_name.to_lowercase();
    let name_tokens: Vec<String> = crate::classify::tokens(&name_l).into_iter().filter(|t| t.len() > 2).collect();
    let mut score: Vec<(String, f32, Vec<String>, Option<(String, String)>)> = Vec::new();
    for hit in hits {
        let title = hit.title.to_lowercase();
        let snip = hit.snippet.to_lowercase();
        // Results that do not mention the plugin at all are about something else.
        let about = name_tokens.is_empty() || name_tokens.iter().any(|t| title.contains(t.as_str()) || snip.contains(t.as_str()));
        if !about {
            continue;
        }
        for (cat, words) in table {
            if !allowed.iter().any(|a| a == cat) {
                continue;
            }
            let mut best = 0.0f32;
            let mut found = Vec::new();
            for w in *words {
                // A word that is part of the plugin's own name says nothing.
                if name_l.contains(w) {
                    continue;
                }
                let in_title = has_word(&title, w);
                let in_snip = has_word(&snip, w);
                if in_title || in_snip {
                    found.push(w.to_string());
                    best = best.max(if in_title { 2.0 } else { 1.0 });
                }
            }
            if best > 0.0 {
                let i = match score.iter().position(|s| s.0 == *cat) {
                    Some(i) => i,
                    None => {
                        score.push((cat.to_string(), 0.0, Vec::new(), None));
                        score.len() - 1
                    }
                };
                score[i].1 += best;
                for f in found {
                    if !score[i].2.contains(&f) {
                        score[i].2.push(f);
                    }
                }
                if score[i].3.is_none() {
                    let quote = if hit.snippet.is_empty() { hit.title.clone() } else { hit.snippet.clone() };
                    score[i].3 = Some((shorten(&quote, 220), hit.url.clone()));
                }
            }
        }
    }
    score.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    let top = score.first()?;
    let second = score.get(1).map(|s| s.1).unwrap_or(0.0);
    if top.1 < 3.0 || top.1 < second * 1.5 {
        return None;
    }
    let (evidence, source_url) = top.3.clone().unwrap_or_default();
    let confidence = (0.5 + (top.1 - second) / 20.0).min(0.8);
    Some(Suggestion {
        category: top.0.clone(),
        confidence,
        words: top.2.iter().take(4).cloned().collect(),
        evidence,
        source_url,
        other: score.get(1).filter(|s| s.1 * 2.0 >= top.1).map(|s| s.0.clone()),
    })
}

fn has_word(hay: &str, w: &str) -> bool {
    let mut from = 0;
    while let Some(i) = hay[from..].find(w) {
        let s = from + i;
        let e = s + w.len();
        let before = hay[..s].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        // Allow simple plurals: "compressors", "synths".
        let rest = &hay[e..];
        let after = rest.chars().next().is_none_or(|c| !c.is_alphanumeric())
            || (rest.starts_with('s') && rest[1..].chars().next().is_none_or(|c| !c.is_alphanumeric()));
        if before && after {
            return true;
        }
        from = e;
    }
    false
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)?;
    let rest = &s[i..];
    let j = rest.find(end)?;
    Some(&rest[..j])
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')?;
    Some(unescape(&tag[i..i + j]))
}

fn text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#0183;", "·")
        .replace("&ensp;", " ")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max).collect();
    format!("{}…", cut.rsplit_once(' ').map(|x| x.0).unwrap_or(&cut))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(t: &str, s: &str) -> WebHit {
        WebHit { title: t.into(), snippet: s.into(), url: "https://example.com/x".into() }
    }

    fn fx() -> Vec<String> {
        EFFECT_WORDS.iter().map(|x| x.0.to_string()).collect()
    }

    #[test]
    fn reads_bing_web_results() {
        let html = r#"<ol><li class="b_algo"><h2><a href="https://www.kvraudio.com/product/beam" h="ID=1">BEAM by <strong>Vendor</strong> &amp; Co</a></h2><div class="b_caption"><p>BEAM is a creative <b>reverb</b> plugin&#0183;more</p></div></li>
        <li class="b_algo"><h2><a href="/relative">skip</a></h2></li>
        <li class="b_algo"><h2><a href="https://b.example/">Two</a></h2><p>Second</p></li></ol>"#;
        let h = parse_bing_web(html, 10);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].title, "BEAM by Vendor & Co");
        assert_eq!(h[0].snippet, "BEAM is a creative reverb plugin·more");
        assert_eq!(h[0].url, "https://www.kvraudio.com/product/beam");
        assert!(bing_web_url("a b").starts_with("https://www.bing.com/search?q=a+b"));
        assert_eq!(search_query("Fermenter", Some("Initial Audio")), "Initial Audio Fermenter audio plugin vst");
    }

    #[test]
    fn suggests_clear_winner() {
        let hits = vec![
            hit("Fermenter by Vendor - Reverb Plugin", "Fermenter is a lush shimmer reverb with modulation."),
            hit("Fermenter review", "A creative reverb for vocals and synths."),
            hit("Fermenter download", "Hall and plate reverb modes."),
        ];
        let s = suggest(Kind::Effect, "Fermenter", &hits, &fx()).unwrap();
        assert_eq!(s.category, "Reverb");
        assert!(s.words.contains(&"reverb".to_string()));
        assert!(s.confidence < 0.85, "never as sure as the user's own choice");
        assert!(s.evidence.contains("reverb"));
    }

    #[test]
    fn unsure_and_unrelated_give_nothing() {
        // Mixed signals: no clear winner.
        let mixed = vec![hit("Thing plugin", "delay and reverb"), hit("Thing", "reverb and delay")];
        assert!(suggest(Kind::Effect, "Thing", &mixed, &fx()).is_none());
        // Results that never mention the plugin are ignored.
        let other = vec![hit("Best reverb plugins", "top reverb"), hit("Reverb guide", "reverb"), hit("Reverb", "reverb")];
        assert!(suggest(Kind::Effect, "Zorblax", &other, &fx()).is_none());
        // Words in the plugin's own name do not count.
        let named = vec![hit("Delay Lama", "a vocal synth"), hit("Delay Lama", "free vocal"), hit("Delay Lama", "vocal")];
        assert_eq!(suggest(Kind::Effect, "Delay Lama", &named, &fx()).map(|s| s.category), Some("Vocal Processing".into()));
    }

    #[test]
    fn instruments_use_instrument_words() {
        let hits = vec![
            hit("KNOCK 2 - drum sampler", "KNOCK 2 is a drum plugin with 808 and kick layers."),
            hit("KNOCK 2", "Drum machine plugin by DECAP"),
        ];
        let allowed: Vec<String> = GENERATOR_WORDS.iter().map(|x| x.0.to_string()).collect();
        assert_eq!(suggest(Kind::Generator, "KNOCK 2", &hits, &allowed).unwrap().category, "Drums and Percussion");
        assert!(has_word("great compressors here", "compressor"));
        assert!(!has_word("decompressor", "compressor"));
    }
}
