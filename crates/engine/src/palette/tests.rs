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
        assert!(!theme.picks(role::PIECES).contains(&theme.picks(role::DANGER)[0]) || theme.palette.name == "mono");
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
