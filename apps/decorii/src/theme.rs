//! Wallpaper -> Material You colors -> small color files for the Torii apps and the desktop.
//! Same maths as matugen (the user's own desktop): Celebi quantizer, Score, TonalSpot scheme.
//!
//! Written (each is an include, so a user's own dotfiles simply don't load it):
//!   ~/.config/torii/colors.css, colors-dark.css   Torii apps (torii-kit reloads them live)
//!   ~/.config/hypr/torii-colors.lua               window borders (hyprland.lua loads it, then `hyprctl reload`)
//!   ~/.config/hypr/hyprlock-colors.conf           lock screen
//!   ~/.config/rofi/colors.rasi                    launcher
//!   ~/.config/foot/colors.ini                     terminal (new windows)
//!   ~/.config/gtk-4.0/gtk.css, gtk-3.0/gtk.css    accent for other GTK apps (only if absent or ours)
use material_colors::color::Argb;
use material_colors::quantize::{Quantizer, QuantizerCelebi};
use material_colors::scheme::Scheme;
use material_colors::score::Score;
use material_colors::theme::ThemeBuilder;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MARK: &str = "/* torii: written by Decorii from your wallpaper; delete this file to keep your own */";

/// 112x112 RGB pixels of a picture or a video's representative frame (ffmpeg is already a Torii dependency).
fn pixels(p: &Path) -> Option<Vec<Argb>> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(p)
        .args(["-vf", "thumbnail,scale=112:112", "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    (out.status.success() && out.stdout.len() >= 3)
        .then(|| out.stdout.chunks_exact(3).map(|c| Argb::new(255, c[0], c[1], c[2])).collect())
}

/// The wallpaper's best Material You source color (what matugen calls the seed).
pub fn source_color(px: &[Argb]) -> Argb {
    let q = QuantizerCelebi::quantize(px, 128);
    Score::score(&q.color_to_count, Some(1), None, None)[0]
}

pub struct Palette {
    pub light: Scheme,
    pub dark: Scheme,
}

pub fn palette(source: Argb) -> Palette {
    let t = ThemeBuilder::with_source(source).build();
    Palette { light: t.schemes.light, dark: t.schemes.dark }
}

fn h(c: Argb) -> String {
    format!("#{}", c.to_hex())
}

fn kit_css(s: &Scheme, dark: bool) -> String {
    format!(
        "{MARK}\n@define-color accent_bg_color {};\n@define-color accent_fg_color {};\n@define-color accent_color {};\n\
         @define-color window_bg_color {};\n@define-color window_fg_color {};\n@define-color view_bg_color {};\n\
         @define-color card_bg_color {};\n@define-color headerbar_bg_color {};\n@define-color sidebar_bg_color {};\n\
         @define-color error_color {};\n",
        h(s.primary), h(s.on_primary), h(s.primary), h(s.surface), h(s.on_surface), h(s.surface_container_low),
        h(s.surface_container), h(s.surface),
        h(if dark { s.surface_container_lowest } else { s.surface_container_low }), h(s.error)
    )
}

/// Every file, as (path under ~/.config, contents). Pure, so it's testable.
pub fn files(p: &Palette) -> Vec<(&'static str, String)> {
    let d = &p.dark;
    let x = |c: Argb| c.to_hex();
    let gtk = format!(
        "{MARK}\n@define-color accent_bg_color {};\n@define-color accent_fg_color {};\n@define-color accent_color {};\n",
        h(d.primary), h(d.on_primary), h(d.primary)
    );
    vec![
        ("torii/colors.css", kit_css(&p.light, false)),
        ("torii/colors-dark.css", kit_css(d, true)),
        (
            "hypr/torii-colors.lua",
            format!(
                "-- torii: written by Decorii from your wallpaper (window borders)\nhl.config({{ general = {{ col = {{\n    \
                 active_border   = {{ colors = {{\"rgba({}ee)\", \"rgba({}ee)\"}}, angle = 45 }},\n    \
                 inactive_border = \"rgba({}aa)\",\n}} }} }})\n",
                x(d.primary), x(d.tertiary), x(d.outline_variant)
            ),
        ),
        (
            "hypr/hyprlock-colors.conf",
            format!(
                "# torii: written by Decorii from your wallpaper\n$text = rgba({}ff)\n$accent = rgba({}ff)\n$field = rgba({}8c)\n$fail = rgba({}ff)\n",
                x(d.on_surface), x(d.primary), x(d.surface_container), x(d.error)
            ),
        ),
        (
            "rofi/colors.rasi",
            format!(
                "/* torii: written by Decorii from your wallpaper */\n* {{\n    main-bg: #{}c4;\n    accent: #{}ff;\n    accent-fg: #{}ff;\n    \
                 fg: #{}ff;\n    dim-fg: #{}c0;\n    sel-bg: #{}ff;\n    sel-fg: #{}ff;\n}}\n",
                x(d.surface_container), x(d.primary), x(d.on_primary), x(d.on_surface), x(d.on_surface_variant),
                x(d.primary), x(d.on_primary)
            ),
        ),
        (
            "waybar/colors.css",
            format!(
                "/* torii: written by Decorii from your wallpaper */\n@define-color bar_bg #{};\n@define-color bar_fg #{};\n@define-color bar_dim #{};\n\
                 @define-color bar_accent #{};\n@define-color bar_accent_fg #{};\n",
                x(d.surface_container), x(d.on_surface), x(d.on_surface_variant), x(d.primary), x(d.on_primary)
            ),
        ),
        (
            "foot/colors.ini",
            format!(
                "# torii: written by Decorii from your wallpaper\n[colors]\nalpha=0.92\nbackground={}\nforeground={}\n\
                 selection-background={}\nselection-foreground={}\nregular0={}\n\
                 regular4={}\nregular7={}\nbright0={}\nbright7={}\n",
                x(d.surface), x(d.on_surface), x(d.primary_container), x(d.on_primary_container), x(d.surface_container_high),
                x(d.primary), x(d.on_surface_variant), x(d.outline), x(d.on_surface)
            ),
        ),
        ("gtk-4.0/gtk.css", gtk.clone()),
        ("gtk-3.0/gtk.css", gtk),
    ]
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
}

/// Recolor everything from a wallpaper. Never overwrites a user's own gtk.css.
pub fn apply_from(wallpaper: &Path) -> Option<Argb> {
    let src = source_color(&pixels(wallpaper)?);
    let base = config_dir();
    for (rel, text) in files(&palette(src)) {
        let path = base.join(rel);
        let ours = std::fs::read_to_string(&path).map(|t| t.contains("torii: written by Decorii")).unwrap_or(true);
        if rel.starts_with("gtk-") && !ours {
            continue;
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("torii-tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path); // atomic: apps watching the file never read half of it
        }
    }
    let _ = Command::new("pkill").args(["-USR2", "-x", "waybar"]).status();   // waybar re-reads its colours
    let _ = Command::new("hyprctl").arg("reload").stdout(Stdio::null()).stderr(Stdio::null()).status();
    Some(src)
}

pub fn has_theme() -> bool {
    config_dir().join("torii/colors.css").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_red_wallpaper_gives_a_red_accent() {
        let px: Vec<Argb> = (0..2000).map(|i| if i % 10 == 0 { Argb::new(255, 30, 30, 30) } else { Argb::new(255, 200, 40, 40) }).collect();
        let src = source_color(&px);
        assert!(src.red > src.green && src.red > src.blue, "source {src:?}");
        let p = palette(src);
        assert!(p.dark.primary.red > p.dark.primary.blue);
    }

    #[test]
    fn every_file_is_filled_in() {
        let fs = files(&palette(Argb::new(255, 176, 106, 85)));
        assert_eq!(fs.len(), 9);
        for (rel, text) in &fs {
            assert!(!text.contains("{}"), "{rel} has a hole");
            assert!(text.contains("torii: written by Decorii"), "{rel} has no marker");
        }
        let kit = &fs[0].1;
        assert!(kit.contains("@define-color accent_bg_color #") && kit.contains("@define-color window_bg_color #"));
        assert!(fs[2].1.contains("active_border") && fs[2].1.contains("rgba("));
    }
}
