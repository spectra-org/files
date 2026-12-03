//! The globs yazi's rules use: `*`, `**`, `?` and `{a,b}`; case-insensitive.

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

fn simple(p: &[char], s: &[char]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some('*') => (0..=s.len()).any(|i| simple(&p[1..], &s[i..])),
        Some('?') => !s.is_empty() && simple(&p[1..], &s[1..]),
        Some(c) => s.first() == Some(c) && simple(&p[1..], &s[1..]),
    }
}

pub fn glob_match(pattern: &str, s: &str) -> bool {
    let s: Vec<char> = s.to_lowercase().chars().collect();
    braces(&pattern.to_lowercase().replace("**", "*"))
        .iter()
        .any(|p| simple(&p.chars().collect::<Vec<_>>(), &s))
}
