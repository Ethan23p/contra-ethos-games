//! Roles: what a colour is for, as a scoring rule over the tags, resolved
//! against a palette into a [`Theme`].
//!
//! The rules file (`palettes/roles`) has one role per line:
//!
//! ```text
//! # name: tag target ×weight, …; option; …
//! background: lightness low, chroma low ×0.3
//! danger: hue red, chroma high ×0.8, lightness 0.7 ×0.3
//! pieces[12]: lightness 0.75, chroma high ×0.6; spread 1; avoid danger, text
//! ```
//!
//! - Tags are `lightness`, `chroma` (targets 0–1, or `low` 0, `mid` 0.5, `high` 1)
//!   and `hue` (degrees, or a family from [`super::HUES`]). A missing weight is 1;
//!   `x` works as well as `×`.
//! - A colour's fit is the weighted mean of its closeness to each target. Hue
//!   closeness falls to 0 sixty degrees away and is weighed by the colour's chroma,
//!   so a grey is near no hue.
//! - `[n]` makes a sequence: the n best colours, picked one at a time, each
//!   docked `spread` × its similarity to the colours already picked so they stay
//!   distinct. It stops early if the palette runs out.
//! - `avoid` skips the colours other roles took. Single roles resolve first, in
//!   file order, then sequences.
//! - A palette's `.tags` file can `pin` a role outright; pins win over rules.

use super::{HUES, Palette, Swatch, delta_e, hue_distance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Lightness,
    Chroma,
    Hue,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Term {
    pub tag: Tag,
    /// 0–1 for lightness and chroma, degrees for hue.
    pub target: f32,
    pub weight: f32,
}

impl Term {
    /// How close `s` is to this term's target, 0 to 1.
    pub fn closeness(&self, s: &Swatch) -> f32 {
        match self.tag {
            Tag::Lightness => 1.0 - (s.scores.lightness - self.target).abs().min(1.0),
            Tag::Chroma => 1.0 - (s.scores.chroma - self.target).abs().min(1.0),
            Tag::Hue => {
                (1.0 - hue_distance(s.scores.hue, self.target) / HUE_REACH).max(0.0) * s.scores.chroma.max(0.0).sqrt()
            }
        }
    }
}

/// Degrees from a target hue at which hue closeness reaches 0.
pub const HUE_REACH: f32 = 60.0;
/// OKLab distance under which two colours count as similar when spreading a
/// sequence: similarity falls from 1 (identical) to 0 at this distance.
pub const SPREAD_REACH: f32 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub name: String,
    /// `Some(n)` for a sequence of up to n colours.
    pub count: Option<usize>,
    pub terms: Vec<Term>,
    pub avoid: Vec<String>,
    pub spread: f32,
    /// The rule as written, for the gallery and the report.
    pub source: String,
}

impl Rule {
    pub fn fit(&self, s: &Swatch) -> f32 {
        let total: f32 = self.terms.iter().map(|t| t.weight).sum();
        if total <= 0.0 {
            return 0.0;
        }
        self.terms.iter().map(|t| t.weight * t.closeness(s)).sum::<f32>() / total
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Roles {
    pub rules: Vec<Rule>,
}

impl Roles {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rules = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            rules.push(parse_rule(line).map_err(|e| format!("roles line {}: {e}", n + 1))?);
        }
        Ok(Self { rules })
    }

    pub fn get(&self, name: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.name == name)
    }
}

fn parse_rule(line: &str) -> Result<Rule, String> {
    let (head, body) = line.split_once(':').ok_or("expected `name: rule`")?;
    let head = head.trim();
    let (name, count) = match head.split_once('[') {
        Some((name, rest)) => {
            let n = rest.trim_end_matches(']').trim().parse::<usize>().map_err(|_| format!("bad count in {head:?}"))?;
            (name.trim(), Some(n))
        }
        None => (head, None),
    };
    let mut parts = body.split(';');
    let terms = parts.next().unwrap_or("").split(',').map(parse_term).collect::<Result<Vec<_>, _>>()?;
    let mut rule =
        Rule { name: name.to_string(), count, terms, avoid: Vec::new(), spread: 0.0, source: body.trim().to_string() };
    for option in parts {
        let option = option.trim();
        if let Some(rest) = option.strip_prefix("avoid") {
            rule.avoid.extend(rest.split(',').map(|r| r.trim().to_string()).filter(|r| !r.is_empty()));
        } else if let Some(rest) = option.strip_prefix("spread") {
            rule.spread = rest.trim().parse().map_err(|_| format!("bad spread {rest:?}"))?;
        } else if !option.is_empty() {
            return Err(format!("unknown option {option:?}"));
        }
    }
    Ok(rule)
}

fn parse_term(text: &str) -> Result<Term, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (tag, target, weight) = match words[..] {
        [tag, target] => (tag, target, None),
        [tag, target, weight] => (tag, target, Some(weight)),
        _ => return Err(format!("expected `tag target [×weight]`, got {text:?}")),
    };
    let weight = match weight {
        None => 1.0,
        Some(w) => w.trim_start_matches(['×', 'x']).parse::<f32>().map_err(|_| format!("bad weight {w:?}"))?,
    };
    let level = |t: &str| match t {
        "low" => Ok(0.0),
        "mid" => Ok(0.5),
        "high" => Ok(1.0),
        _ => t.parse::<f32>().map_err(|_| format!("bad target {t:?}")),
    };
    let (tag, target) = match tag {
        "lightness" => (Tag::Lightness, level(target)?),
        "chroma" => (Tag::Chroma, level(target)?),
        "hue" => {
            let degrees = match HUES.iter().find(|h| h.0 == target) {
                Some(h) => h.1,
                None => target.parse::<f32>().map_err(|_| format!("bad hue {target:?}"))?,
            };
            (Tag::Hue, degrees)
        }
        _ => return Err(format!("unknown tag {tag:?}: tags are lightness, chroma and hue")),
    };
    Ok(Term { tag, target, weight })
}

/// A palette with every role resolved to its colours.
#[derive(Clone, Debug)]
pub struct Theme {
    pub palette: Palette,
    pub roles: Roles,
    picks: Vec<(String, Vec<usize>)>,
}

impl Theme {
    pub fn resolve(palette: Palette, roles: &Roles) -> Self {
        let mut theme = Self { palette, roles: roles.clone(), picks: Vec::new() };
        let order =
            roles.rules.iter().filter(|r| r.count.is_none()).chain(roles.rules.iter().filter(|r| r.count.is_some()));
        for rule in order {
            let picks = match theme.palette.pins.iter().find(|(role, _)| *role == rule.name) {
                Some((_, pinned)) => pinned.clone(),
                None => theme.choose(rule),
            };
            theme.picks.push((rule.name.clone(), picks));
        }
        theme
    }

    /// Swatches `rule` may take: all but the ones its `avoid` roles took.
    fn allowed(&self, rule: &Rule) -> Vec<usize> {
        let taken: Vec<usize> = rule.avoid.iter().filter_map(|r| self.picks_of(r)).flatten().copied().collect();
        let allowed: Vec<usize> = (0..self.palette.swatches.len()).filter(|i| !taken.contains(i)).collect();
        // A palette too small to avoid everything still gets an answer.
        if allowed.is_empty() { (0..self.palette.swatches.len()).collect() } else { allowed }
    }

    fn choose(&self, rule: &Rule) -> Vec<usize> {
        let sw = &self.palette.swatches;
        let mut left = self.allowed(rule);
        let mut picked: Vec<usize> = Vec::new();
        for _ in 0..rule.count.unwrap_or(1) {
            let score = |i: usize| {
                let similar = picked
                    .iter()
                    .map(|&p| (1.0 - delta_e(sw[i].hex, sw[p].hex) / SPREAD_REACH).max(0.0))
                    .fold(0.0, f32::max);
                rule.fit(&sw[i]) - rule.spread * similar
            };
            let Some(best) = left.iter().copied().max_by(|&a, &b| score(a).total_cmp(&score(b))) else { break };
            picked.push(best);
            left.retain(|&i| i != best);
        }
        picked
    }

    fn picks_of(&self, role: &str) -> Option<&Vec<usize>> {
        self.picks.iter().find(|(r, _)| r == role).map(|(_, p)| p)
    }

    /// The swatches a role took: one for a single role, several for a sequence.
    pub fn picks(&self, role: &str) -> &[usize] {
        self.picks_of(role).unwrap_or_else(|| panic!("no role {role:?} in palettes/roles"))
    }

    pub fn swatch(&self, role: &str) -> &Swatch {
        &self.palette.swatches[self.picks(role)[0]]
    }

    pub fn hex(&self, role: &str) -> u32 {
        self.swatch(role).hex
    }

    pub fn color(&self, role: &str) -> [f32; 4] {
        self.swatch(role).color()
    }

    pub fn rgba(&self, role: &str, alpha: f32) -> [f32; 4] {
        super::with_alpha(self.color(role), alpha)
    }

    /// The `i`th colour of a sequence role, wrapping past its end.
    pub fn nth(&self, role: &str, i: usize) -> [f32; 4] {
        let picks = self.picks(role);
        self.palette.swatches[picks[i % picks.len()]].color()
    }

    /// Whether the role was pinned by hand rather than chosen by its rule.
    pub fn pinned(&self, role: &str) -> bool {
        self.palette.pins.iter().any(|(r, _)| r == role)
    }

    /// `n` positions in a sequence role (for [`Self::nth`]), drawn for variety
    /// rather than in order: a different set for each `seed`, but kept apart
    /// from each other. Each next colour is the one farthest from those already
    /// drawn, with that distance jittered by up to ±40% so close calls go either
    /// way. Past the sequence's length the positions repeat.
    pub fn varied(&self, role: &str, n: usize, seed: u64) -> Vec<usize> {
        let picks = self.picks(role);
        let hex = |pos: usize| self.palette.swatches[picks[pos]].hex;
        let mut state = seed;
        let mut unit = move || {
            // splitmix64
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 11) as f32 / (1u64 << 53) as f32
        };
        let mut out: Vec<usize> = Vec::with_capacity(n);
        let mut left: Vec<usize> = (0..picks.len()).collect();
        while out.len() < n {
            if left.is_empty() {
                left = (0..picks.len()).collect();
            }
            let fresh = out.len() % picks.len().max(1);
            let start = out.len() - fresh;
            let score = |pos: usize, jitter: f32| {
                let near = out[start..].iter().map(|&o| delta_e(hex(pos), hex(o))).fold(f32::MAX, f32::min);
                if near == f32::MAX { jitter } else { near * (0.6 + 0.8 * jitter) }
            };
            let scored: Vec<(usize, f32)> = left.iter().map(|&pos| (pos, score(pos, unit()))).collect();
            let best = scored.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0).unwrap_or(0);
            out.push(best);
            left.retain(|&p| p != best);
        }
        out
    }

    /// Every colour the role may take, best fit first, with its fit (0–1).
    pub fn ranking(&self, role: &str) -> Vec<(usize, f32)> {
        let Some(rule) = self.roles.get(role) else { return Vec::new() };
        let mut ranked: Vec<(usize, f32)> =
            self.allowed(rule).into_iter().map(|i| (i, rule.fit(&self.palette.swatches[i]))).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        ranked
    }
}
