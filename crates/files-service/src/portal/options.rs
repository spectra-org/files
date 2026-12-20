//! The FileChooser portal's options and results (xdg-desktop-portal's
//! `org.freedesktop.impl.portal.FileChooser`, version 4), turned into a
//! pick and back. Pure, so it is tested without a bus.

use std::os::unix::ffi::OsStringExt;

use spectra_files_core::model::{Choice, Filter, PickKind, PickResult, PickSpec};
use zbus::{DeserializeDict, SerializeDict, Type};

/// `(name, [(0 glob | 1 mime, pattern)])`.
pub type PortalFilter = (String, Vec<(u32, String)>);

/// `(id, label, [(id, label)], default)`: a choice (no options: a checkbox,
/// "true" or "false").
pub type PortalChoice = (String, String, Vec<(String, String)>, String);

#[derive(DeserializeDict, Type, Debug, Default, PartialEq)]
#[zbus(signature = "a{sv}")]
pub struct Options {
    pub accept_label: Option<String>,
    pub modal: Option<bool>,
    pub multiple: Option<bool>,
    pub directory: Option<bool>,
    pub filters: Option<Vec<PortalFilter>>,
    pub current_filter: Option<PortalFilter>,
    /// Bytes, NUL-terminated (a path).
    pub current_folder: Option<Vec<u8>>,
    pub current_name: Option<String>,
    pub current_file: Option<Vec<u8>>,
    /// SaveFiles: the names, as NUL-terminated bytes.
    pub files: Option<Vec<Vec<u8>>>,
    pub choices: Option<Vec<PortalChoice>>,
}

#[derive(SerializeDict, Type, Debug, Default, PartialEq)]
#[zbus(signature = "a{sv}")]
pub struct Results {
    pub uris: Vec<String>,
    pub current_filter: Option<PortalFilter>,
    pub choices: Option<Vec<(String, String)>>,
}

fn bytes_path(b: &[u8]) -> String {
    let b = b.strip_suffix(&[0]).unwrap_or(b);
    std::ffi::OsString::from_vec(b.to_vec())
        .to_string_lossy()
        .into_owned()
}

fn filter(f: &PortalFilter) -> Filter {
    let (globs, mimes): (Vec<_>, Vec<_>) = f.1.iter().partition(|(k, _)| *k == 0);
    Filter {
        name: f.0.clone(),
        globs: globs.into_iter().map(|(_, p)| p.clone()).collect(),
        mimes: mimes.into_iter().map(|(_, p)| p.clone()).collect(),
    }
}

/// A choice as the app gave it; a default not among its options takes
/// the first (a checkbox: anything but "true" is off).
fn choice(c: &PortalChoice) -> Choice {
    let (id, label, options, default) = c.clone();
    let value = if options.is_empty() {
        if default == "true" { "true" } else { "false" }.to_string()
    } else if options.iter().any(|(o, _)| *o == default) {
        default
    } else {
        options[0].0.clone()
    };
    Choice {
        id,
        label: label.replace('_', ""),
        options,
        value,
    }
}

/// The pick for a request.
pub fn spec(kind: PickKind, app_id: &str, parent: &str, title: &str, o: &Options) -> PickSpec {
    let filters: Vec<PortalFilter> = o.filters.clone().unwrap_or_default();
    let mut list: Vec<Filter> = filters.iter().map(filter).collect();
    // A current filter not in the list is added (the spec allows it).
    let current = o.current_filter.as_ref().map(|c| {
        filters.iter().position(|f| f == c).unwrap_or_else(|| {
            list.push(filter(c));
            list.len() - 1
        })
    });
    // Without a plain `*` filter the app's can hide a file it would take
    // (a guessed type, an odd extension): `F` always reaches everything.
    if kind == PickKind::Open
        && !list.is_empty()
        && !list.iter().any(|f| f.globs.iter().any(|g| g == "*"))
    {
        list.push(Filter {
            name: "All files".into(),
            globs: vec!["*".into()],
            mimes: Vec::new(),
        });
    }
    let current_file = o.current_file.as_deref().map(bytes_path);
    let folder = o
        .current_folder
        .as_deref()
        .map(bytes_path)
        .or_else(|| {
            current_file.as_ref().and_then(|f| {
                std::path::Path::new(f)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
            })
        })
        .filter(|f| !f.is_empty());
    let name = o.current_name.clone().unwrap_or_else(|| {
        current_file
            .as_ref()
            .and_then(|f| std::path::Path::new(f).file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let accept = o.accept_label.clone().unwrap_or_else(|| {
        match kind {
            PickKind::Open => "Open",
            _ => "Save",
        }
        .into()
    });
    PickSpec {
        kind,
        title: title.into(),
        accept: accept.replace('_', ""),
        multiple: kind == PickKind::Open && o.multiple.unwrap_or(false),
        directory: kind == PickKind::Open && o.directory.unwrap_or(false),
        filters: list,
        filter: current,
        folder,
        name,
        files: o.files.iter().flatten().map(|b| bytes_path(b)).collect(),
        app_id: app_id.into(),
        parent: parent.into(),
        choices: o.choices.iter().flatten().map(choice).collect(),
    }
}

/// `file://` URIs, percent-encoded as the spec wants.
pub fn uri(path: &str) -> String {
    format!(
        "file://{}",
        crate::trash::encode_path(std::path::Path::new(path))
    )
}

/// The response code (0 chosen, 1 cancelled) and results.
pub fn results(r: &PickResult, spec: &PickSpec) -> (u32, Results) {
    if r.cancelled || r.paths.is_empty() {
        return (1, Results::default());
    }
    let current_filter = r.filter.and_then(|i| spec.filters.get(i)).map(|f| {
        let mut pats: Vec<(u32, String)> = f.globs.iter().map(|g| (0, g.clone())).collect();
        pats.extend(f.mimes.iter().map(|m| (1, m.clone())));
        (f.name.clone(), pats)
    });
    (
        0,
        Results {
            uris: r.paths.iter().map(|p| uri(p)).collect(),
            current_filter,
            choices: (!spec.choices.is_empty()).then(|| r.choices.clone()),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_options_become_a_pick() {
        let png: PortalFilter = (
            "Images".into(),
            vec![(0, "*.png".into()), (1, "image/jpeg".into())],
        );
        let o = Options {
            accept_label: Some("_Upload".into()),
            multiple: Some(true),
            filters: Some(vec![("All".into(), vec![(0, "*".into())]), png.clone()]),
            current_filter: Some(png),
            current_folder: Some(b"/home/me/Pictures\0".to_vec()),
            ..Default::default()
        };
        let s = spec(
            PickKind::Open,
            "org.mozilla.firefox",
            "wayland:abc",
            "Upload",
            &o,
        );
        assert!(s.multiple && !s.directory);
        assert_eq!(s.accept, "Upload");
        assert_eq!(s.folder.as_deref(), Some("/home/me/Pictures"));
        assert_eq!(s.filter, Some(1));
        assert_eq!(s.filters[1].globs, ["*.png"]);
        assert_eq!(s.filters[1].mimes, ["image/jpeg"]);
        assert_eq!(s.parent, "wayland:abc");
    }

    #[test]
    fn save_takes_the_name_from_current_file_or_name() {
        let o = Options {
            current_file: Some(b"/tmp/x/report.pdf\0".to_vec()),
            ..Default::default()
        };
        let s = spec(PickKind::Save, "a", "", "Save", &o);
        assert_eq!(
            (s.name.as_str(), s.folder.as_deref()),
            ("report.pdf", Some("/tmp/x"))
        );
        assert!(!s.multiple);
        let o = Options {
            current_name: Some("new.txt".into()),
            files: Some(vec![b"a\0".to_vec()]),
            ..Default::default()
        };
        assert_eq!(spec(PickKind::SaveFiles, "a", "", "", &o).files, ["a"]);
    }

    #[test]
    fn results_are_uris_and_the_filter() {
        let s = spec(
            PickKind::Open,
            "a",
            "",
            "",
            &Options {
                filters: Some(vec![("Text".into(), vec![(1, "text/*".into())])]),
                ..Default::default()
            },
        );
        let (code, r) = results(
            &PickResult {
                paths: vec!["/home/me/a b.txt".into()],
                filter: Some(0),
                cancelled: false,
                choices: Vec::new(),
            },
            &s,
        );
        assert_eq!(code, 0);
        assert_eq!(r.uris, ["file:///home/me/a%20b.txt"]);
        assert_eq!(
            r.current_filter,
            Some(("Text".into(), vec![(1, "text/*".into())]))
        );
        assert_eq!(
            results(
                &PickResult {
                    cancelled: true,
                    ..Default::default()
                },
                &s
            )
            .0,
            1
        );
    }
}

#[cfg(test)]
mod choice_tests {
    use super::*;

    #[test]
    fn choices_come_in_and_go_back() {
        let o = Options {
            choices: Some(vec![
                ("ro".into(), "Open _read-only".into(), vec![], "true".into()),
                (
                    "enc".into(),
                    "Encoding".into(),
                    vec![
                        ("utf8".into(), "UTF-8".into()),
                        ("latin1".into(), "Latin-1".into()),
                    ],
                    "nope".into(),
                ),
            ]),
            ..Default::default()
        };
        let s = spec(PickKind::Open, "a", "", "", &o);
        assert_eq!(s.choices[0].label, "Open read-only");
        assert!(s.choices[0].checkbox() && s.choices[0].value == "true");
        assert_eq!(s.choices[1].value, "utf8", "an unknown default: the first");
        assert_eq!(s.choices[1].next(), "latin1");
        let r = PickResult {
            paths: vec!["/a".into()],
            choices: vec![
                ("ro".into(), "false".into()),
                ("enc".into(), "latin1".into()),
            ],
            ..Default::default()
        };
        assert_eq!(results(&r, &s).1.choices.unwrap()[1].1, "latin1");
        let plain = spec(PickKind::Open, "a", "", "", &Options::default());
        assert!(
            results(&r, &plain).1.choices.is_none(),
            "none asked, none sent"
        );
    }
}

#[cfg(test)]
mod all_files_tests {
    use super::*;

    fn open(filters: Vec<PortalFilter>) -> PickSpec {
        let o = Options {
            filters: Some(filters),
            ..Default::default()
        };
        spec(PickKind::Open, "a", "", "", &o)
    }

    #[test]
    fn without_a_star_filter_all_files_comes_last() {
        let ics: PortalFilter = ("Calendar".into(), vec![(0, "*.[iI][cC][sS]".into())]);
        let s = open(vec![ics.clone()]);
        assert_eq!(s.filters.len(), 2);
        assert_eq!(s.filters[1].name, "All files");
        assert_eq!(s.filters[1].globs, ["*"]);
        assert_eq!(s.filter, None, "the app's first stays the default");
        let r = PickResult {
            paths: vec!["/a.ics".into()],
            filter: Some(1),
            ..Default::default()
        };
        assert_eq!(
            results(&r, &s).1.current_filter,
            Some(("All files".into(), vec![(0, "*".into())])),
        );
        let with_star = open(vec![ics, ("All".into(), vec![(0, "*".into())])]);
        assert_eq!(with_star.filters.len(), 2, "the app's own star is enough");
        assert!(open(vec![]).filters.is_empty(), "no filters, none added");
        let save = spec(
            PickKind::Save,
            "a",
            "",
            "",
            &Options {
                filters: Some(vec![("Text".into(), vec![(0, "*.txt".into())])]),
                ..Default::default()
            },
        );
        assert_eq!(save.filters.len(), 1, "a save's type follows its name");
    }
}
