//! A palette as text: every colour's name, numbers and contrast, and every
//! role's choice. It's how a palette reads as numbers rather than by eye, and
//! it's written to `palettes/<name>.md` by
//! `cargo run -p engine --example palette-report`.

use std::fmt::Write;

use super::role;
use super::{Theme, contrast};

pub fn report(theme: &Theme) -> String {
    let p = &theme.palette;
    let bg = theme.hex(role::BACKGROUND);
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Palette: {}\n", p.name);
    let _ = writeln!(
        w,
        "Generated from `palettes/{0}.hex`, `palettes/{0}.tags` and `palettes/roles` by \
         `cargo run -p engine --example palette-report`. Don't edit it by hand; a test fails when it's stale.\n",
        p.name
    );
    let _ = writeln!(w, "{} colours. Names are hue family, then OKLCH lightness out of 100.\n", p.swatches.len());

    let _ = writeln!(w, "## Colours\n");
    let _ = writeln!(w, "| # | Hex | Name | Nickname | Lightness | Chroma | Hue | Contrast on background |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- | --- | --- |");
    for s in &p.swatches {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {:.2} | {:.2} | {:.0}° | {:.1} |",
            s.index + 1,
            s.hex_string(),
            s.name,
            s.nickname.as_deref().unwrap_or(""),
            s.scores.lightness,
            s.scores.chroma,
            s.scores.hue,
            contrast(s.hex, bg),
        );
    }

    let _ = writeln!(w, "\n## Roles\n");
    let _ = writeln!(w, "Each role's colour, its fit (0–1) and the next best, under the rule shown.\n");
    let _ = writeln!(w, "| Role | Colour | Fit | Then | Rule |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- |");
    for rule in theme.roles.rules.iter().filter(|r| r.count.is_none()) {
        let s = theme.swatch(&rule.name);
        let ranking = theme.ranking(&rule.name);
        let fit = ranking.iter().find(|r| r.0 == s.index).map_or(0.0, |r| r.1);
        let then: Vec<String> = ranking
            .iter()
            .filter(|r| r.0 != s.index)
            .take(2)
            .map(|&(i, f)| format!("{} {f:.2}", p.swatches[i].name))
            .collect();
        let how = if theme.pinned(&rule.name) { "pinned in .tags" } else { &rule.source };
        let _ = writeln!(
            w,
            "| {} | {} `{}` | {fit:.2} | {} | `{how}` |",
            rule.name,
            s.name,
            s.hex_string(),
            then.join(", ")
        );
    }

    for rule in theme.roles.rules.iter().filter(|r| r.count.is_some()) {
        let _ = writeln!(w, "\n## Sequence: {}\n", rule.name);
        let how = if theme.pinned(&rule.name) { "pinned in .tags" } else { &rule.source };
        let _ = writeln!(w, "Rule: `{how}`\n");
        let _ = writeln!(w, "| # | Colour | Contrast with ink | Contrast with text |");
        let _ = writeln!(w, "| --- | --- | --- | --- |");
        for (n, &i) in theme.picks(&rule.name).iter().enumerate() {
            let s = &p.swatches[i];
            let _ = writeln!(
                w,
                "| {} | {} `{}` | {:.1} | {:.1} |",
                n + 1,
                s.name,
                s.hex_string(),
                contrast(s.hex, theme.hex(role::INK)),
                contrast(s.hex, theme.hex(role::TEXT)),
            );
        }
    }
    out
}
