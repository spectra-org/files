//! Previews by path, mtime and size, the newest `CAP` kept; a picture made
//! for one goes when it does. Pictures live in the service's runtime dir
//! (`$XDG_RUNTIME_DIR/spectra-files/previews`, 0700: gone at logout).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use spectra_files_core::protocol::Preview;

const CAP: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub path: PathBuf,
    pub mtime_ns: i128,
    pub size: u64,
}

impl Key {
    /// The file as it is now; `None` when it is gone.
    pub fn of(path: &Path) -> Option<Key> {
        let m = std::fs::metadata(path).ok()?;
        Some(Key {
            path: path.to_path_buf(),
            mtime_ns: m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128,
            size: m.len(),
        })
    }

    /// Its picture's file name in `dir`.
    pub fn picture(&self, dir: &Path) -> PathBuf {
        let mut h = DefaultHasher::new();
        self.hash(&mut h);
        dir.join(format!("{:016x}.png", h.finish()))
    }
}

pub struct Cache {
    dir: PathBuf,
    map: HashMap<Key, (Preview, u64)>,
    tick: u64,
}

impl Cache {
    /// Starts empty: pictures an earlier service left in `dir` go.
    pub fn new(dir: PathBuf) -> Cache {
        if let Ok(list) = std::fs::read_dir(&dir) {
            for f in list.flatten() {
                if f.path().extension().is_some_and(|e| e == "png") {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        Cache {
            dir,
            map: HashMap::new(),
            tick: 0,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn get(&mut self, k: &Key) -> Option<Preview> {
        self.tick += 1;
        let t = self.tick;
        self.map.get_mut(k).map(|(p, used)| {
            *used = t;
            p.clone()
        })
    }

    pub fn put(&mut self, k: Key, p: Preview) {
        self.tick += 1;
        self.map.insert(k, (p, self.tick));
        while self.map.len() > CAP {
            let Some(old) = self
                .map
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some((p, _)) = self.map.remove(&old)
                && Path::new(&p.image).starts_with(&self.dir)
            {
                let _ = std::fs::remove_file(&p.image);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyed_by_mtime_and_size_and_bounded() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let k1 = Key::of(&f).unwrap();
        let mut c = Cache::new(t.path().join("pics"));
        c.put(k1.clone(), Preview::default());
        assert!(c.get(&k1).is_some());
        std::fs::write(&f, "three").unwrap();
        let k2 = Key::of(&f).unwrap();
        assert_ne!(k1, k2);
        assert!(c.get(&k2).is_none());
        let pic = k1.picture(c.dir());
        std::fs::write(&pic, "png").unwrap();
        c.put(
            k1.clone(),
            Preview {
                image: pic.to_string_lossy().into(),
                ..Default::default()
            },
        );
        for i in 0..CAP {
            let mut k = k2.clone();
            k.size = i as u64 + 100;
            c.put(k, Preview::default());
        }
        assert!(c.get(&k1).is_none());
        assert!(!pic.exists(), "its picture went with it");
    }
}
