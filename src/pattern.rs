#[derive(Debug, Clone)]
enum Atom {
    Any,
    Literal(char),
    Digit,
    Word,
    Space,
    Class { negated: bool, ranges: Vec<(char, char)>, chars: Vec<char> },
    Group(Vec<Vec<Quantified>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quantifier {
    One,
    ZeroOrOne,
    ZeroOrMore,
    OneOrMore,
}

#[derive(Debug, Clone)]
struct Quantified {
    atom: Atom,
    quant: Quantifier,
}

#[derive(Debug, Clone)]
pub struct RegexMatcher {
    anchored_start: bool,
    anchored_end: bool,
    branches: Vec<Vec<Quantified>>,
    case_insensitive: bool,
}

impl RegexMatcher {
    pub fn compile(pattern: &str, case_insensitive: bool) -> Result<Self, String> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut pos = 0;
        let anchored_start = if chars.get(pos) == Some(&'^') {
            pos += 1;
            true
        } else {
            false
        };
        let (branches, next_pos) = parse_branches(&chars, pos, false)?;
        let mut anchored_end = false;
        let mut final_pos = next_pos;
        if chars.get(final_pos) == Some(&'$') {
            anchored_end = true;
            final_pos += 1;
        }
        if final_pos != chars.len() {
            return Err(format!("Unexpected character at position {}", final_pos));
        }
        Ok(Self {
            anchored_start,
            anchored_end,
            branches,
            case_insensitive,
        })
    }

    pub fn is_match(&self, text: &str) -> bool {
        let input: Vec<char> = text.chars().collect();
        if self.anchored_start {
            return self.match_from(&input, 0);
        }
        for start in 0..=input.len() {
            if self.match_from(&input, start) {
                return true;
            }
        }
        false
    }

    fn match_from(&self, input: &[char], start: usize) -> bool {
        for branch in &self.branches {
            for end in match_seq(branch, 0, input, start, self.case_insensitive) {
                if !self.anchored_end || end == input.len() {
                    return true;
                }
            }
        }
        false
    }
}

fn parse_branches(
    chars: &[char],
    mut pos: usize,
    in_group: bool,
) -> Result<(Vec<Vec<Quantified>>, usize), String> {
    let mut branches = Vec::new();
    let mut current = Vec::new();

    while pos < chars.len() {
        let c = chars[pos];
        if in_group && c == ')' {
            branches.push(current);
            return Ok((branches, pos + 1));
        }
        if !in_group && c == '$' && pos + 1 == chars.len() {
            break;
        }
        if c == '|' {
            branches.push(current);
            current = Vec::new();
            pos += 1;
            continue;
        }

        let (atom, next_pos) = if c == '(' {
            let (inner, after_group) = parse_branches(chars, pos + 1, true)?;
            (Atom::Group(inner), after_group)
        } else if c == '[' {
            parse_char_class(chars, pos + 1)?
        } else if c == '.' {
            (Atom::Any, pos + 1)
        } else if c == '\\' {
            pos += 1;
            let esc = *chars.get(pos).ok_or_else(|| "Trailing backslash".to_string())?;
            let atom = match esc {
                'd' => Atom::Digit,
                'w' => Atom::Word,
                's' => Atom::Space,
                other => Atom::Literal(other),
            };
            (atom, pos + 1)
        } else if matches!(c, '*' | '+' | '?') {
            return Err(format!("Unexpected quantifier '{}' at position {}", c, pos));
        } else {
            (Atom::Literal(c), pos + 1)
        };

        pos = next_pos;
        let quant = match chars.get(pos) {
            Some('*') => {
                pos += 1;
                Quantifier::ZeroOrMore
            }
            Some('+') => {
                pos += 1;
                Quantifier::OneOrMore
            }
            Some('?') => {
                pos += 1;
                Quantifier::ZeroOrOne
            }
            _ => Quantifier::One,
        };
        current.push(Quantified { atom, quant });
    }

    if in_group {
        return Err("Unclosed '('".to_string());
    }
    branches.push(current);
    Ok((branches, pos))
}

fn parse_char_class(chars: &[char], mut pos: usize) -> Result<(Atom, usize), String> {
    let negated = if chars.get(pos) == Some(&'^') {
        pos += 1;
        true
    } else {
        false
    };
    let mut ranges = Vec::new();
    let mut singles = Vec::new();

    while pos < chars.len() {
        let c = chars[pos];
        if c == ']' {
            return Ok((
                Atom::Class {
                    negated,
                    ranges,
                    chars: singles,
                },
                pos + 1,
            ));
        }
        let ch = if c == '\\' {
            pos += 1;
            *chars.get(pos).ok_or_else(|| "Trailing backslash in [...]".to_string())?
        } else {
            c
        };
        if chars.get(pos + 1) == Some(&'-') && chars.get(pos + 2).is_some() && chars[pos + 2] != ']' {
            let end_ch = chars[pos + 2];
            ranges.push((ch, end_ch));
            pos += 3;
        } else {
            singles.push(ch);
            pos += 1;
        }
    }
    Err("Unclosed '['".to_string())
}

fn match_seq(
    seq: &[Quantified],
    idx: usize,
    input: &[char],
    pos: usize,
    ci: bool,
) -> Vec<usize> {
    if idx >= seq.len() {
        return vec![pos];
    }
    let item = &seq[idx];
    let mut results = Vec::new();

    match item.quant {
        Quantifier::One => {
            for next_pos in match_atom(&item.atom, input, pos, ci) {
                results.extend(match_seq(seq, idx + 1, input, next_pos, ci));
            }
        }
        Quantifier::ZeroOrOne => {
            for next_pos in match_atom(&item.atom, input, pos, ci) {
                results.extend(match_seq(seq, idx + 1, input, next_pos, ci));
            }
            results.extend(match_seq(seq, idx + 1, input, pos, ci));
        }
        Quantifier::ZeroOrMore => {
            let mut positions = vec![pos];
            let mut frontier = vec![pos];
            while let Some(cur) = frontier.pop() {
                for next_pos in match_atom(&item.atom, input, cur, ci) {
                    if next_pos > cur && !positions.contains(&next_pos) {
                        positions.push(next_pos);
                        frontier.push(next_pos);
                    }
                }
            }
            for p in positions.into_iter().rev() {
                results.extend(match_seq(seq, idx + 1, input, p, ci));
            }
        }
        Quantifier::OneOrMore => {
            let mut positions = Vec::new();
            let mut frontier = Vec::new();
            for next_pos in match_atom(&item.atom, input, pos, ci) {
                if !positions.contains(&next_pos) {
                    positions.push(next_pos);
                    frontier.push(next_pos);
                }
            }
            while let Some(cur) = frontier.pop() {
                for next_pos in match_atom(&item.atom, input, cur, ci) {
                    if next_pos > cur && !positions.contains(&next_pos) {
                        positions.push(next_pos);
                        frontier.push(next_pos);
                    }
                }
            }
            for p in positions.into_iter().rev() {
                results.extend(match_seq(seq, idx + 1, input, p, ci));
            }
        }
    }

    results
}

fn match_atom(atom: &Atom, input: &[char], pos: usize, ci: bool) -> Vec<usize> {
    match atom {
        Atom::Group(branches) => {
            let mut out = Vec::new();
            for br in branches {
                out.extend(match_seq(br, 0, input, pos, ci));
            }
            out
        }
        _ => {
            let Some(&ch) = input.get(pos) else {
                return Vec::new();
            };
            let ok = match atom {
                Atom::Any => true,
                Atom::Literal(expected) => eq_char(ch, *expected, ci),
                Atom::Digit => ch.is_ascii_digit(),
                Atom::Word => ch.is_ascii_alphanumeric() || ch == '_',
                Atom::Space => ch.is_whitespace(),
                Atom::Class {
                    negated,
                    ranges,
                    chars,
                } => {
                    let matched = chars.iter().any(|&c| eq_char(ch, c, ci))
                        || ranges.iter().any(|&(a, b)| in_range(ch, a, b, ci));
                    if *negated { !matched } else { matched }
                }
                Atom::Group(_) => unreachable!(),
            };
            if ok {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        }
    }
}

fn eq_char(a: char, b: char, ci: bool) -> bool {
    if ci {
        a.to_ascii_lowercase() == b.to_ascii_lowercase()
    } else {
        a == b
    }
}

fn in_range(ch: char, start: char, end: char, ci: bool) -> bool {
    if ci {
        let c = ch.to_ascii_lowercase();
        c >= start.to_ascii_lowercase() && c <= end.to_ascii_lowercase()
    } else {
        ch >= start && ch <= end
    }
}

#[cfg(test)]
mod tests {
    use super::RegexMatcher;

    #[test]
    fn matches_basic_patterns_and_alternation() {
        let re = RegexMatcher::compile(r"(FATAL|ERROR).*pid=\d+", true).unwrap();
        assert!(re.is_match("fatal exception pid=1234"));
        assert!(re.is_match("ERROR in main pid=99"));
        assert!(!re.is_match("INFO pid=1234"));
    }

    #[test]
    fn matches_anchors_and_char_classes() {
        let re = RegexMatcher::compile(r"^[A-Z]+\s+\d+$", false).unwrap();
        assert!(re.is_match("TAG 123"));
        assert!(!re.is_match("TAG 123 extra"));
        assert!(!re.is_match("tag 123"));

        let neg = RegexMatcher::compile(r"^[^0-9]+$", false).unwrap();
        assert!(neg.is_match("abc"));
        assert!(!neg.is_match("abc1"));
    }

    #[test]
    fn reports_invalid_regex_cleanly() {
        assert!(RegexMatcher::compile("(unclosed", true).is_err());
        assert!(RegexMatcher::compile("[abc", true).is_err());
        assert!(RegexMatcher::compile("*abc", true).is_err());
    }
}
