use crate::dom::Element;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Rule {
    pub selector: String,
    pub decls: BTreeMap<String, String>,
    pub order: usize,
}

pub fn parse(css: &str) -> Vec<Rule> {
    // Strip comments first so they cannot poison a selector.
    let mut clean = String::with_capacity(css.len());
    let mut rest = css;
    loop {
        match rest.find("/*") {
            Some(start) => {
                clean.push_str(&rest[..start]);
                match rest[start..].find("*/") {
                    Some(end) => rest = &rest[start + end + 2..],
                    None => break,
                }
            }
            None => {
                clean.push_str(rest);
                break;
            }
        }
    }
    let mut out = vec![];
    for (order, chunk) in clean.split('}').enumerate() {
        let Some((sel, body)) = chunk.split_once('{') else {
            continue;
        };
        // At rules are skipped in this proof subset.
        if sel.trim_start().starts_with('@') {
            continue;
        }
        let mut decls = BTreeMap::new();
        for d in body.split(';') {
            if let Some((k, v)) = d.split_once(':') {
                let v = v.trim().trim_end_matches("!important").trim();
                decls.insert(k.trim().to_ascii_lowercase(), v.into());
            }
        }
        for s in sel.split(',') {
            let s = s.trim();
            if !s.is_empty() {
                out.push(Rule {
                    selector: s.into(),
                    decls: decls.clone(),
                    order,
                });
            }
        }
    }
    out
}

fn specificity(sel: &str) -> u32 {
    sel.chars()
        .map(|c| match c {
            '#' => 100,
            '.' => 10,
            _ => 0,
        })
        .sum::<u32>()
        + sel.split_whitespace().count() as u32
}

fn matches_compound(el: &Element, s: &str) -> bool {
    // Pseudo classes and elements are ignored in this proof subset:
    // the base compound still has to match.
    let s = s.split(':').next().unwrap_or("");
    if s == "*" || s.is_empty() {
        return true;
    }
    let mut rest = s;
    if !s.starts_with('.') && !s.starts_with('#') {
        let end = s.find(|c| c == '.' || c == '#').unwrap_or(s.len());
        let tag = &s[..end];
        rest = &s[end..];
        if !tag.is_empty() && tag != "*" && el.tag != tag {
            return false;
        }
    }
    while !rest.is_empty() {
        let kind = rest.chars().next().unwrap();
        let body = &rest[1..];
        let end = body.find(|c| c == '.' || c == '#').unwrap_or(body.len());
        let name = &body[..end];
        match kind {
            '.' => {
                if !el.classes().contains(&name) {
                    return false;
                }
            }
            '#' => {
                if el.attr("id") != Some(name) {
                    return false;
                }
            }
            _ => return false,
        }
        rest = &body[end..];
    }
    true
}

/// Descendant and child combinators against the ancestor chain,
/// nearest ancestor last. Sibling combinators never match in this
/// proof subset, which fails safe instead of styling the wrong box.
pub fn matches_with_ancestors(el: &Element, sel: &str, ancestors: &[Element]) -> bool {
    let sel = sel.trim();
    if sel.contains('+') || sel.contains('~') || sel.contains('[') {
        return false;
    }
    let mut compounds: Vec<&str> = vec![];
    let mut combinators: Vec<char> = vec![];
    for part in sel.split_whitespace() {
        if part == ">" {
            combinators.push('>');
            continue;
        }
        if !compounds.is_empty() && combinators.len() < compounds.len() {
            combinators.push(' ');
        }
        compounds.push(part);
    }
    if compounds.is_empty() {
        return false;
    }
    if !matches_compound(el, compounds[compounds.len() - 1]) {
        return false;
    }
    let mut ai = ancestors.len();
    for ci in (0..compounds.len() - 1).rev() {
        let comb = combinators.get(ci).copied().unwrap_or(' ');
        if comb == '>' {
            if ai == 0 {
                return false;
            }
            ai -= 1;
            if !matches_compound(&ancestors[ai], compounds[ci]) {
                return false;
            }
        } else {
            let mut found = false;
            while ai > 0 {
                ai -= 1;
                if matches_compound(&ancestors[ai], compounds[ci]) {
                    found = true;
                    break;
                }
            }
            if !found {
                return false;
            }
        }
    }
    true
}

pub fn style_for(
    el: &Element,
    rules: &[Rule],
    parent: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    style_for_ancestors(el, rules, parent, &[])
}

pub fn style_for_ancestors(
    el: &Element,
    rules: &[Rule],
    parent: &BTreeMap<String, String>,
    ancestors: &[Element],
) -> BTreeMap<String, String> {
    let mut st = BTreeMap::new();
    for k in ["color", "font-size"] {
        if let Some(v) = parent.get(k) {
            st.insert(k.into(), v.clone());
        }
    }
    let mut matched: Vec<&Rule> = rules
        .iter()
        .filter(|r| matches_with_ancestors(el, &r.selector, ancestors))
        .collect();
    matched.sort_by_key(|r| (specificity(&r.selector), r.order));
    for r in matched {
        for (k, v) in &r.decls {
            st.insert(k.clone(), v.clone());
        }
    }
    if let Some(inline) = el.attr("style") {
        for d in inline.split(';') {
            if let Some((k, v)) = d.split_once(':') {
                st.insert(k.trim().to_ascii_lowercase(), v.trim().into());
            }
        }
    }
    st
}

pub fn px(v: Option<&String>, default: f32) -> f32 {
    v.and_then(|s| s.trim().trim_end_matches("px").parse::<f32>().ok())
        .unwrap_or(default)
}

/// Resolve a CSS length: px, unitless number, percent of basis, or
/// auto/none as None. Proof subset only, no em/rem/calc yet.
pub fn length(v: Option<&String>, basis: f32) -> Option<f32> {
    let s = v?.trim().to_ascii_lowercase();
    if s == "auto" || s == "none" || s.is_empty() {
        return None;
    }
    if let Some(pct) = s.strip_suffix('%') {
        return pct.trim().parse::<f32>().ok().map(|p| basis * p / 100.0);
    }
    s.trim_end_matches("px").trim().parse::<f32>().ok()
}

/// Box sides from a shorthand: 1 to 4 values, CSS order top right
/// bottom left. Returns (top, right, bottom, left).
pub fn sides(v: Option<&String>, basis: f32) -> (f32, f32, f32, f32) {
    let vals: Vec<f32> = v
        .map(|s| {
            s.split_whitespace()
                .filter_map(|p| length(Some(&p.to_string()), basis))
                .collect()
        })
        .unwrap_or_default();
    match vals.len() {
        0 => (0.0, 0.0, 0.0, 0.0),
        1 => (vals[0], vals[0], vals[0], vals[0]),
        2 => (vals[0], vals[1], vals[0], vals[1]),
        3 => (vals[0], vals[1], vals[2], vals[1]),
        _ => (vals[0], vals[1], vals[2], vals[3]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css() {
        let r = parse("h1{color:red} .x{color:blue}");
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn descendant_selectors() {
        let doc = crate::html::parse(
            "<body><div class=\"col\"><div id=\"in\">x</div></div><div id=\"out\">y</div></body>",
        );
        let body = doc.find("body").unwrap().clone();
        let col = match &body.children[0] {
            crate::dom::Node::Element(e) => e.clone(),
            _ => panic!("col"),
        };
        let inside = match &col.children[0] {
            crate::dom::Node::Element(e) => e.clone(),
            _ => panic!("inside"),
        };
        let outside = match &body.children[1] {
            crate::dom::Node::Element(e) => e.clone(),
            _ => panic!("outside"),
        };
        assert!(matches_with_ancestors(
            &inside,
            ".col div",
            &[body.clone(), col.clone()]
        ));
        assert!(!matches_with_ancestors(
            &outside,
            ".col div",
            &[body.clone()]
        ));
        assert!(matches_with_ancestors(
            &inside,
            ".col > div",
            &[body.clone(), col.clone()]
        ));
        assert!(!matches_with_ancestors(&inside, "body > div", &[body, col]));
    }

    #[test]
    fn lengths_and_sides() {
        assert_eq!(length(Some(&"50%".into()), 200.0), Some(100.0));
        assert_eq!(length(Some(&"24px".into()), 200.0), Some(24.0));
        assert_eq!(length(Some(&"auto".into()), 200.0), None);
        assert_eq!(
            sides(Some(&"10px 20px".into()), 0.0),
            (10.0, 20.0, 10.0, 20.0)
        );
        assert_eq!(
            sides(Some(&"1px 2px 3px 4px".into()), 0.0),
            (1.0, 2.0, 3.0, 4.0)
        );
    }
}
