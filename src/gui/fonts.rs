//! Fonts that can be used in themes.

use crate::i18n::t;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct FontEntry {
    pub name: String,
    pub value: String,
}

fn walk(d: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 4 {
        return;
    }
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out, depth + 1);
        } else if p.extension().is_some_and(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "ttf" | "otf")) {
            out.push(p);
        }
    }
}

/// Embedded fonts + .ttf/.otf files from the usual system/user font folders.
pub fn scan_fonts() -> Vec<FontEntry> {
    let mut v: Vec<FontEntry> = crate::render::text::EMBEDDED.iter().map(|(n, _)| FontEntry { name: format!("{n}{}", t(" (built-in)")), value: n.to_string() }).collect();
    let mut dirs: Vec<PathBuf> = vec![];
    if cfg!(windows) {
        dirs.push(std::env::var("WINDIR").map(|w| PathBuf::from(w).join("Fonts")).unwrap_or_else(|_| "C:\\Windows\\Fonts".into()));
        dirs.extend(dirs::data_local_dir().map(|l| l.join("Microsoft").join("Windows").join("Fonts")));
    } else {
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from));
        if let Some(h) = dirs::home_dir() {
            dirs.extend([h.join(".local/share/fonts"), h.join(".fonts")]);
        }
    }
    let mut files = vec![];
    for d in dirs {
        walk(&d, &mut files, 0);
    }
    files.sort_by_key(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()));
    v.extend(files.iter().map(|f| FontEntry { name: font_label(&f.to_string_lossy()), value: f.to_string_lossy().to_string() }));
    v
}

pub fn font_label(font: &str) -> String {
    Path::new(font).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| font.to_string())
}
