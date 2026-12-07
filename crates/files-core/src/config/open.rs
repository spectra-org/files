//! `[opener]` and `[open]`: yazi's model. An opener is a command template
//! (`%s` the files, `%s1` the first, `%d` their folders, `%d1` the first's);
//! a rule picks openers by mime type or file name, the first match wins.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

/// One way to open files.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Opener {
    /// The command, split like a shell line (`$VAR` and `${VAR:-x}` filled
    /// from the environment); `%s`, `%s1`, `%d`, `%d1` as above.
    pub run: String,
    /// Shown in "Open with" (`O`).
    #[serde(default)]
    pub desc: String,
    /// Needs a terminal: runs in `terminal` (yazi takes over its own).
    #[serde(default)]
    pub block: bool,
    /// Started on its own, not watched as a task.
    #[serde(default)]
    pub orphan: bool,
    /// Only on this OS (`unix`, `linux`, …); others are skipped.
    #[serde(default, rename = "for")]
    pub for_os: Option<String>,
}

/// A rule: which openers a file gets.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenRule {
    /// A mime glob (`text/*`, `{audio,video}/*`); folders are `folder/*`.
    #[serde(default)]
    pub mime: Option<String>,
    /// A file name glob (`*.md`, `*` for every file).
    #[serde(default)]
    pub url: Option<String>,
    /// Opener names, in order.
    #[serde(rename = "use", deserialize_with = "one_or_many")]
    pub use_: Vec<String>,
}

/// `[open]`: `rules` replaces the defaults; `prepend_rules` and
/// `append_rules` go around them.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct OpenConfig {
    /// Replaces the default rules.
    pub rules: Option<Vec<OpenRule>>,
    /// Tried before the defaults.
    pub prepend_rules: Vec<OpenRule>,
    /// Tried after the defaults.
    pub append_rules: Vec<OpenRule>,
}

impl OpenConfig {
    /// Every rule in the order they are tried.
    pub fn effective(&self) -> Vec<OpenRule> {
        let mut out = self.prepend_rules.clone();
        out.extend(self.rules.clone().unwrap_or_else(default_rules));
        out.extend(self.append_rules.iter().cloned());
        out
    }
}

/// A string or a list of strings (yazi accepts both).
pub fn one_or_many<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Om {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Om::deserialize(d)? {
        Om::One(s) => vec![s],
        Om::Many(v) => v,
    })
}

fn op(run: &str, desc: &str, block: bool, orphan: bool) -> Opener {
    Opener {
        run: run.into(),
        desc: desc.into(),
        block,
        orphan,
        for_os: None,
    }
}

/// yazi's Linux openers; `extract` is yazi's own line, which Files runs
/// itself (as yazi's built-in `extract` plugin: 7-Zip, a task).
pub fn default_openers() -> BTreeMap<String, Vec<Opener>> {
    BTreeMap::from([
        (
            "edit".into(),
            vec![op("${EDITOR:-vi} %s", "$EDITOR", true, false)],
        ),
        (
            "open".into(),
            vec![op("xdg-open %s1", "Open", false, false)],
        ),
        (
            "reveal".into(),
            vec![op("xdg-open %d1", "Reveal", false, false)],
        ),
        ("play".into(), vec![op("xdg-open %s1", "Play", false, true)]),
        (
            "extract".into(),
            vec![op("ya pub extract --list %s", "Extract here", false, false)],
        ),
    ])
}

fn rule(mime: Option<&str>, url: Option<&str>, use_: &[&str]) -> OpenRule {
    OpenRule {
        mime: mime.map(Into::into),
        url: url.map(Into::into),
        use_: use_.iter().map(|s| s.to_string()).collect(),
    }
}

/// yazi's rules, less its virtual file systems and trash.
pub fn default_rules() -> Vec<OpenRule> {
    vec![
        rule(Some("folder/*"), None, &["edit", "open", "reveal"]),
        rule(Some("text/*"), None, &["edit", "reveal"]),
        rule(Some("image/*"), None, &["open", "reveal"]),
        rule(Some("{audio,video}/*"), None, &["play", "reveal"]),
        rule(
            Some("application/{json,ndjson,javascript,wine-extension-ini}"),
            None,
            &["edit", "reveal"],
        ),
        rule(
            Some(
                "application/{zip,rar,7z*,tar,gzip,xz,zstd,bzip*,lzma,compress,archive,cpio,arj,xar,ms-cab*}",
            ),
            None,
            &["extract", "reveal"],
        ),
        rule(Some("inode/empty"), None, &["edit", "reveal"]),
        rule(None, Some("*"), &["open", "reveal"]),
    ]
}
