//! Reader for the text unit format (`.sii`/`.sui`) used by the game's defs.
//!
//! Only what definitions need: units, scalar and array attributes, comments
//! and `@include`. Values are kept as text with surrounding quotes removed.

/// One `type : name { ... }` block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unit {
    pub kind: String,
    pub name: String,
    /// Keys in file order; array keys have their `[...]` removed.
    pub attributes: Vec<(String, String)>,
}

impl Unit {
    pub fn get<'a>(&'a self, key: &'a str) -> Option<&'a str> {
        self.all(key).next()
    }

    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.attributes
            .iter()
            .filter(move |(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The part of the unit name after its first dot: `prefab.us_18` gives
    /// `us_18`.
    pub fn short_name(&self) -> &str {
        self.name.split_once('.').map_or(&self.name, |(_, rest)| rest)
    }
}

/// Removes `//`, `#` and `/* */` comments, leaving quoted strings alone.
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            out.push(c);
            if c == '\\' {
                out.extend(chars.next());
            } else if c == '"' || c == '\n' {
                quoted = false;
            }
            continue;
        }
        match c {
            '"' => {
                quoted = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut previous = ' ';
                for c in chars.by_ref() {
                    if previous == '*' && c == '/' {
                        break;
                    }
                    previous = c;
                }
                out.push(' ');
            }
            '#' => skip_line(&mut chars, &mut out),
            '/' if chars.peek() == Some(&'/') => skip_line(&mut chars, &mut out),
            _ => out.push(c),
        }
    }
    out
}

fn skip_line(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, out: &mut String) {
    for c in chars.by_ref() {
        if c == '\n' {
            out.push('\n');
            break;
        }
    }
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value)
}

/// Parses the units of one file. `include` returns the text of an
/// `@include`d path, or `None` when it does not exist.
pub fn parse(text: &str, include: &mut dyn FnMut(&str) -> Option<String>) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut current: Option<Unit> = None;
    parse_into(text, include, &mut units, &mut current, 0);
    units
}

fn parse_into(
    text: &str,
    include: &mut dyn FnMut(&str) -> Option<String>,
    units: &mut Vec<Unit>,
    current: &mut Option<Unit>,
    depth: u32,
) {
    // A header may be split from its brace across lines.
    let mut header: Option<Unit> = None;
    for line in strip_comments(text.trim_start_matches('\u{feff}')).lines() {
        let mut line = line.trim();
        if line.is_empty() || line == "SiiNunit" {
            continue;
        }
        if let Some(path) = line.strip_prefix("@include") {
            if depth < 8 {
                if let Some(text) = include(unquote(path.trim())) {
                    parse_into(&text, include, units, current, depth + 1);
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix('{') {
            if let Some(unit) = header.take() {
                *current = Some(unit);
            }
            line = rest.trim();
            if line.is_empty() {
                continue;
            }
        }
        if line.starts_with('}') {
            units.extend(current.take());
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if current.is_none() {
            let (name, opened) = match value.strip_suffix('{') {
                Some(name) => (name.trim(), true),
                None => (value, false),
            };
            let unit = Unit {
                kind: key.to_string(),
                name: name.to_string(),
                attributes: Vec::new(),
            };
            if opened {
                *current = Some(unit);
            } else {
                header = Some(unit);
            }
        } else if let Some(unit) = current.as_mut() {
            let key = key.split('[').next().unwrap_or(key);
            unit.attributes
                .push((key.to_string(), unquote(value).to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_arrays_comments_and_includes() {
        let text = r#"SiiNunit
{
// comment
prefab_model : prefab.a1
{
	name: "has // slashes" # trailing
	corner0[]: sh45e
	corner0[]: kb5m
	/* block
	   comment */
}
@include "more.sui"
}
"#;
        let units = parse(text, &mut |path| {
            assert_eq!(path, "more.sui");
            Some("city_data : city.x {\n city_name: \"X\"\n}\n".to_string())
        });
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].short_name(), "a1");
        assert_eq!(units[0].get("name"), Some("has // slashes"));
        assert_eq!(units[0].all("corner0").count(), 2);
        assert_eq!(units[1].get("city_name"), Some("X"));
    }
}
