//! A game's version, x.y.z, read from its `VERSIONS.md`: one line per version,
//! newest first, `- 1.2.0 (2026-12-27): what changed`. The top line is the
//! current version, and nothing else states it. CLAUDE.md says which number a
//! change raises.

/// The entries' version numbers as written, newest first.
fn entries(versions: &str) -> impl Iterator<Item = &str> {
    versions.lines().filter_map(|l| l.strip_prefix("- ")?.split_whitespace().next())
}

/// The current version: the newest entry's.
pub fn current(versions: &str) -> &str {
    entries(versions).next().expect("VERSIONS.md has an entry")
}

fn parse(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

/// Whether every entry is one step on from the one under it: x+1.0.0, x.y+1.0 or
/// x.y.z+1. Two changes merged in parallel under one number fail here. Each
/// game's tests run this on its own file.
pub fn check(versions: &str) -> Result<(), String> {
    let list: Vec<_> = entries(versions)
        .map(|e| parse(e).map(|v| (e, v)).ok_or(format!("{e} isn't x.y.z")))
        .collect::<Result<_, _>>()?;
    if list.is_empty() {
        return Err("no entries".into());
    }
    for pair in list.windows(2) {
        let ((new, n), (old, [x, y, z])) = (pair[0], pair[1]);
        if ![[x + 1, 0, 0], [x, y + 1, 0], [x, y, z + 1]].contains(&n) {
            return Err(format!("{new} doesn't follow {old}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_entry_is_the_current_version() {
        let text = "# Game\n\nIntro.\n\n- 1.1.0 (2026-12-28): Two.\n- 1.0.0 (2026-12-27): One.\n";
        assert_eq!(current(text), "1.1.0");
        assert_eq!(check(text), Ok(()));
    }

    #[test]
    fn each_version_is_one_step_on() {
        for (new, old, ok) in [
            ("1.0.1", "1.0.0", true),
            ("1.3.0", "1.2.7", true),
            ("2.0.0", "1.2.7", true),
            ("1.10.0", "1.9.0", true),
            ("1.3.0", "1.3.0", false),
            ("1.2.0", "1.3.0", false),
            ("1.4.0", "1.2.7", false),
            ("1.3.1", "1.2.1", false),
            ("1.3", "1.2.0", false),
        ] {
            assert_eq!(check(&format!("- {new} (d): b\n- {old} (d): a\n")).is_ok(), ok, "{old} to {new}");
        }
        assert!(check("").is_err());
    }
}
