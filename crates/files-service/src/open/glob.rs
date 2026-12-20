//! The globs yazi's rules and the portal's filters use: `*`, `**`, `?`,
//! `[abc]`, `[a-z]`, `[!a]` and `{a,b}`; case-insensitive (browsers send
//! `*.[iI][cC][sS]`).

fn braces(p: &str) -> Vec<String> {
    let Some(open) = p.find('{') else {
        return vec![p.to_string()];
    };
    let Some(close) = p[open..].find('}').map(|i| open + i) else {
        return vec![p.to_string()];
    };
    let (head, tail) = (&p[..open], &p[close + 1..]);
    p[open + 1..close]
        .split(',')
        .flat_map(|alt| braces(&format!("{head}{alt}{tail}")))
        .collect()
}

/// A bracket class right after its `[`: whether `c` is in it, and the
/// pattern after its `]`; none when it never closes (a plain `[`).
fn class(p: &[char], c: char) -> Option<(bool, &[char])> {
    let neg = matches!(p.first(), Some('!' | '^'));
    let start = usize::from(neg);
    // A `]` first is a member, not the end.
    let end = start + 1 + p.get(start + 1..)?.iter().position(|x| *x == ']')?;
    let set = &p[start..end];
    let (mut i, mut hit) = (0, false);
    while i < set.len() {
        if i + 2 < set.len() && set[i + 1] == '-' {
            hit |= set[i] <= c && c <= set[i + 2];
            i += 3;
        } else {
            hit |= set[i] == c;
            i += 1;
        }
    }
    Some((hit != neg, &p[end + 1..]))
}

fn simple(p: &[char], s: &[char]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some('*') => (0..=s.len()).any(|i| simple(&p[1..], &s[i..])),
        Some('?') => !s.is_empty() && simple(&p[1..], &s[1..]),
        Some('[') if s.first().is_some_and(|c| class(&p[1..], *c).is_some()) => {
            let (hit, rest) = class(&p[1..], s[0]).unwrap();
            hit && simple(rest, &s[1..])
        }
        Some(c) => s.first() == Some(c) && simple(&p[1..], &s[1..]),
    }
}

pub fn glob_match(pattern: &str, s: &str) -> bool {
    let s: Vec<char> = s.to_lowercase().chars().collect();
    braces(&pattern.to_lowercase().replace("**", "*"))
        .iter()
        .any(|p| simple(&p.chars().collect::<Vec<_>>(), &s))
}
