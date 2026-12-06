use super::*;

/// A monochrome palette kept for the tests: the roles have to make sense even
/// when lightness is the only tag that varies.
const MONO: &str = "0d0d0d\n262626\n404040\n595959\n737373\n8c8c8c\na6a6a6\nbfbfbf\nd9d9d9\nf2f2f2\n";

fn palettes() -> Vec<Palette> {
    let mut all = builtin();
    all.push(Palette::parse("mono", MONO, "").unwrap());
    all
}

fn roles() -> Roles {
    Roles::parse(ROLES).unwrap()
}

#[test]
fn parse_reads_lospec_hex() {
    let p = Palette::parse("t", "ff0000\r\n#00ff00\r\n\r\n0000ff", "").unwrap();
    assert_eq!(p.swatches.iter().map(|s| s.hex).collect::<Vec<_>>(), [0xff0000, 0x00ff00, 0x0000ff]);
    assert!(Palette::parse("t", "ff00\n", "").is_err());
    assert!(Palette::parse("t", "", "").is_err());
}

#[test]
fn oklch_matches_reference_values() {
    let white = oklch(0xffffff);
    assert!((white.l - 1.0).abs() < 1e-3 && white.c < 1e-3);
    let red = oklch(0xff0000);
    assert!((red.l - 0.628).abs() < 2e-3 && (red.c - 0.258).abs() < 2e-3 && (red.h - 29.2).abs() < 0.5);
    assert!((contrast(0x000000, 0xffffff) - 21.0).abs() < 1e-3);
}

#[test]
fn names_are_hue_family_and_lightness() {
    let chasm = builtin().into_iter().find(|p| p.name == "chasm").unwrap();
    let names: Vec<&str> = chasm.swatches.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(&names[..4], ["cyan-84", "cyan-78", "blue-69", "blue-59"]);
    assert_eq!(names[6], "grey-32");
    assert_eq!(names[21], "grey-100");
    assert_eq!(chasm.full_name(19), "chasm.magenta-72");
}

#[test]
fn names_are_unique_in_every_palette() {
    for p in palettes() {
        let mut names: Vec<&str> = p.swatches.iter().map(|s| s.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), p.swatches.len(), "{} repeats a name", p.name);
    }
    let twins = Palette::parse("t", "5fc9e7\n5fc9e7\n", "").unwrap();
    assert_eq!(twins.swatches[1].name, "cyan-78b");
}

#[test]
fn tags_file_sets_nicknames_scores_and_pins() {
    let tags = "# notes\ngrey-32 nickname abyss\n2 lightness 0.5\npin danger abyss\npin pieces 1 cyan-78\n";
    let p = Palette::parse("chasm", include_str!("../../../../palettes/chasm.hex"), tags).unwrap();
    assert_eq!(p.find("abyss"), Some(6));
    assert_eq!(p.find("chasm.grey-32"), Some(6));
    assert_eq!(p.swatches[1].scores.lightness, 0.5);
    let theme = Theme::resolve(p, &roles());
    assert_eq!(theme.swatch(role::DANGER).name, "grey-32");
    assert!(theme.pinned(role::DANGER));
    assert_eq!(theme.picks(role::PIECES), [0, 1]);
    assert!(Palette::parse("t", "ffffff\n", "white glow 1\n").is_err());
}

#[test]
fn roles_define_every_shared_role() {
    let roles = roles();
    for name in role::ALL {
        assert!(roles.get(name).is_some(), "palettes/roles has no {name}");
    }
}

#[test]
fn roles_take_only_the_three_tags() {
    assert!(Roles::parse("text: lightness high, warmth 1").is_err());
    let r = Roles::parse("pieces[3]: hue red ×2, chroma mid x0.5; spread 1; avoid text").unwrap();
    let rule = &r.rules[0];
    assert_eq!((rule.count, rule.spread, rule.avoid.as_slice()), (Some(3), 1.0, &["text".to_string()][..]));
    assert_eq!(rule.terms[0], Term { tag: Tag::Hue, target: 29.0, weight: 2.0 });
    assert_eq!(rule.terms[1].target, 0.5);
}

#[test]
fn roles_resolve_in_every_palette() {
    for p in palettes() {
        let name = p.name.clone();
        let theme = Theme::resolve(p, &roles());
        for rule in &theme.roles.rules {
            let picks = theme.picks(&rule.name);
            assert!(!picks.is_empty(), "{name}: {} took no colour", rule.name);
            let mut unique = picks.to_vec();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), picks.len(), "{name}: {} repeats a colour", rule.name);
        }
    }
}

#[test]
fn roles_avoid_what_others_took() {
    for p in palettes() {
        let theme = Theme::resolve(p, &roles());
        let bg = theme.picks(role::BACKGROUND)[0];
        assert_ne!(theme.picks(role::SURFACE)[0], bg);
        // Pins are taste over rule: a legacy palette may reuse a colour on purpose.
        if !theme.pinned(role::PIECES) && theme.palette.name != "mono" {
            assert!(!theme.picks(role::PIECES).contains(&theme.picks(role::DANGER)[0]));
        }
    }
}

/// Minimum contrasts every palette must meet, as WCAG ratios: body text 4.5,
/// large text and shapes 3.
#[test]
fn contrast_meets_minimums_in_every_palette() {
    for p in palettes() {
        let name = p.name.clone();
        let t = Theme::resolve(p, &roles());
        let bg = t.hex(role::BACKGROUND);
        let check = |what: &str, a: u32, b: u32, min: f32| {
            let c = contrast(a, b);
            assert!(c >= min, "{name}: {what} contrast {c:.2} is under {min}");
        };
        check("text on background", t.hex(role::TEXT), bg, 4.5);
        check("dim on background", t.hex(role::DIM), bg, 3.0);
        check("accent on background", t.hex(role::ACCENT), bg, 3.0);
        check("danger on background", t.hex(role::DANGER), bg, 3.0);
        check("text on surface", t.hex(role::TEXT), t.hex(role::SURFACE), 4.5);
        for &i in t.picks(role::PIECES) {
            let piece = t.palette.swatches[i].hex;
            check(&format!("piece {} on background", t.palette.swatches[i].name), piece, bg, 2.5);
        }
    }
}

#[test]
fn report_is_current() {
    for p in builtin() {
        let path = format!("{}/../../palettes/{}.md", env!("CARGO_MANIFEST_DIR"), p.name);
        let on_disk = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert!(
            on_disk == report(&theme(&p.name)),
            "{path} is stale: run `cargo run -p engine --example palette-report`"
        );
    }
}

/// Hex colours in `text`: `0x` or `#` and exactly six hex digits, or `#` and three.
fn hex_colours(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let hexdig = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_hexdigit());
    let word = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let mut found = Vec::new();
    for i in 0..b.len() {
        let start = if b[i] == b'#' {
            i + 1
        } else if b[i] == b'0' && b.get(i + 1) == Some(&b'x') && !word(i.wrapping_sub(1)) {
            i + 2
        } else {
            continue;
        };
        let n = (start..).take_while(|&j| hexdig(j)).count();
        let six = n == 6 && !word(start + 6);
        let three = b[i] == b'#' && n == 3 && !word(start + 3);
        if six || three {
            found.push(text[i..start + n].to_string());
        }
    }
    found
}

fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "target" && name != "dist" && !name.to_string_lossy().starts_with('.') {
                files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs" || e == "wgsl" || e == "html") {
            out.push(path);
        }
    }
}

/// Every colour comes from `palettes/` through a role. Code may not name a hex
/// colour (the palette module itself aside); a page's CSS may use only colours of
/// the palette its `<meta name="palette">` names, whose background it must match,
/// and an app's code must draw in that same palette.
#[test]
fn colours_live_only_in_palettes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut all = Vec::new();
    for dir in ["crates", "apps", "web"] {
        files(&root.join(dir), &mut all);
    }
    let own = root.join("crates/engine/src/palette");
    let mut problems = Vec::new();
    for path in all {
        let rel = path.strip_prefix(&root).unwrap_or(&path).display().to_string().replace('\\', "/");
        let text = std::fs::read_to_string(&path).unwrap();
        if path.starts_with(&own) {
            continue;
        }
        let found = hex_colours(&text);
        if !rel.ends_with(".html") {
            if !found.is_empty() {
                problems.push(format!("{rel}: raw colours {found:?}; use a role from engine::palette"));
            }
            continue;
        }
        if found.is_empty() {
            continue;
        }
        let Some(name) = text.split("<meta name=\"palette\" content=\"").nth(1).and_then(|r| r.split('"').next())
        else {
            problems.push(format!("{rel}: has colours but no <meta name=\"palette\">"));
            continue;
        };
        if !builtin().iter().any(|p| p.name == name) {
            problems.push(format!("{rel}: no palette {name:?}"));
            continue;
        }
        let t = theme(name);
        let roles: Vec<u32> =
            t.roles.rules.iter().flat_map(|r| t.picks(&r.name).iter().map(|&i| t.palette.swatches[i].hex)).collect();
        for c in &found {
            let hex = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(u32::MAX);
            if c.len() != 7 || !roles.contains(&hex) {
                problems.push(format!("{rel}: {c} isn't a role colour of {name}"));
            }
        }
        if let Some(bg) = text.split("background: ").nth(1).and_then(|r| r.get(..7))
            && bg != format!("#{:06x}", t.hex(role::BACKGROUND))
        {
            problems.push(format!("{rel}: page background {bg} isn't {name}'s background role"));
        }
        if let Some(app) = rel.strip_prefix("apps/").and_then(|r| r.strip_suffix("/index.html")) {
            let mut srcs = Vec::new();
            files(&root.join("apps").join(app).join("src"), &mut srcs);
            let code: String = srcs.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
            let names_it = code.contains(&format!("\"{name}\""));
            let gallery = app == "palette" && name == "chasm";
            if !names_it && !gallery {
                problems.push(format!("{rel}: the page says {name:?} but apps/{app}/src never names it"));
            }
        }
    }
    assert!(problems.is_empty(), "colours outside palettes/:\n{}", problems.join("\n"));
}

#[test]
fn hex_colours_finds_colours_only() {
    let found = hex_colours("rgb(0x5fc9e7) 0x3ff 0x9e3779b9 a0x123456 #abc #32313b; #no-webgpu c0ffee");
    assert_eq!(found, ["0x5fc9e7", "#abc", "#32313b"]);
}

#[test]
fn pins_set_live_and_copy_as_tags_lines() {
    use_palette("chasm");
    let before = current().swatch(role::DANGER).index;
    let teal = current().palette.find("teal-72").unwrap();
    set_pin(role::DANGER, Some(vec![teal]));
    assert_eq!(current().swatch(role::DANGER).name, "teal-72");
    assert_eq!(pins_text(), "pin danger teal-72");
    set_pin(role::DANGER, None);
    assert_eq!(current().swatch(role::DANGER).index, before);
    assert_eq!(pins_text(), "");
}

#[test]
fn varied_pieces_change_by_seed_and_stay_apart() {
    let t = theme("chasm");
    let len = t.picks(role::PIECES).len();
    let sets: Vec<Vec<usize>> = (0..40).map(|seed| t.varied(role::PIECES, 6, seed)).collect();
    assert_eq!(t.varied(role::PIECES, 6, 7), sets[7], "the same seed draws the same colours");
    let distinct: std::collections::HashSet<&Vec<usize>> = sets.iter().collect();
    assert!(distinct.len() > 20, "only {} different draws in 40 seeds", distinct.len());
    for set in &sets {
        let mut sorted = set.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 6, "a colour repeats in {set:?}");
        assert!(set.iter().all(|&p| p < len));
    }
    // Kept apart: the closest pair in a draw is never the closest pair the
    // sequence has.
    let hex = |p: usize| t.palette.swatches[t.picks(role::PIECES)[p]].hex;
    let closest = |ps: &[usize]| {
        let mut m = f32::MAX;
        for (i, &a) in ps.iter().enumerate() {
            for &b in &ps[i + 1..] {
                m = m.min(delta_e(hex(a), hex(b)));
            }
        }
        m
    };
    let all: Vec<usize> = (0..len).collect();
    for set in &sets {
        assert!(closest(set) > closest(&all), "{set:?} keeps the two closest pieces together");
    }
    // Past the sequence's length the draw starts over.
    let long = t.varied(role::PIECES, len + 3, 1);
    assert_eq!(long.len(), len + 3);
}

#[test]
fn slices_cross_only_palette_colours_and_blend_between_them() {
    use spectrum::{Slice, wave};
    for p in palettes() {
        let t = Theme::resolve(p, &roles());
        let slice = Slice::new((20.0, 0.4), (60.0, 0.9));
        let runs = slice.runs(&t, 0.85);
        assert!(!runs.is_empty());
        assert!(runs.windows(2).all(|w| w[0].0 != w[1].0 && w[0].1 < w[1].1), "{}: {runs:?}", t.palette.name);
        // Smooth is pure palette at each run's middle.
        for &(i, mid) in &runs {
            let want = t.palette.swatches[i].color();
            let got = slice.smooth(&t, 0.85, mid);
            assert!((0..3).all(|k| (got[k] - want[k]).abs() < 0.01), "{}: {got:?} vs {want:?}", t.palette.name);
        }
    }
    assert!(wave(2, 5.0) < 1e-6);
    assert!((wave(64, 5.0) - 1.0).abs() < 1e-6);
    assert!(wave(2048, 5.0) < 1e-6);
    let s = Slice::new((350.0, 0.3), (10.0, 0.9));
    assert!((s.at(0.5).0 - 0.0).abs() < 1e-3 || (s.at(0.5).0 - 360.0).abs() < 1e-3, "hue goes the short way");
    assert_eq!(Slice::parse(&s.text()), Some(s));
}

#[test]
fn tags_files_carry_slices_for_blob_value_ramps() {
    let p = Palette::parse("t", "000000\nffffff\n", "slice 1 182 0.44 178 0.69\nslice 2 63 0.63 60 0.92\n").unwrap();
    assert_eq!(
        p.slices,
        vec![spectrum::Slice::new((182.0, 0.44), (178.0, 0.69)), spectrum::Slice::new((63.0, 0.63), (60.0, 0.92))]
    );
    assert!(Palette::parse("t", "000000\n", "slice 1 2 3\n").is_err());
    // Chasm ships one slice per blob group.
    assert_eq!(theme("chasm").palette.slices.len(), 6);
}
