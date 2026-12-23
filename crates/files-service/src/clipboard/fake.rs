//! A clipboard in memory, for tests.

use std::sync::Mutex;

use super::{Clipboard, Items};

#[derive(Default)]
pub struct FakeClipboard {
    pub held: Mutex<Items>,
    /// Every `write`, `clear` and read, in order (what a test asserts on).
    pub log: Mutex<Vec<String>>,
    /// A failing clipboard (no compositor).
    pub broken: Mutex<Option<String>>,
}

impl FakeClipboard {
    pub fn with(items: &[(&str, &[u8])]) -> FakeClipboard {
        let f = FakeClipboard::default();
        *f.held.lock().unwrap() = items
            .iter()
            .map(|(m, d)| (m.to_string(), d.to_vec()))
            .collect();
        f
    }

    pub fn held(&self, mime: &str) -> Option<Vec<u8>> {
        let h = self.held.lock().unwrap();
        h.iter().find(|(m, _)| m == mime).map(|(_, d)| d.clone())
    }

    fn check(&self) -> Result<(), String> {
        match &*self.broken.lock().unwrap() {
            Some(e) => Err(e.clone()),
            None => Ok(()),
        }
    }
}

impl Clipboard for FakeClipboard {
    fn types(&self) -> Result<Vec<String>, String> {
        self.check()?;
        self.log.lock().unwrap().push("types".into());
        Ok(self
            .held
            .lock()
            .unwrap()
            .iter()
            .map(|(m, _)| m.clone())
            .collect())
    }

    fn read(&self, mime: &str) -> Result<Vec<u8>, String> {
        self.check()?;
        self.log.lock().unwrap().push(format!("read {mime}"));
        self.held(mime)
            .ok_or_else(|| format!("no {mime} on the clipboard"))
    }

    fn write(&self, items: Items) -> Result<(), String> {
        self.check()?;
        self.log.lock().unwrap().push("write".into());
        *self.held.lock().unwrap() = items;
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        self.check()?;
        self.log.lock().unwrap().push("clear".into());
        self.held.lock().unwrap().clear();
        Ok(())
    }
}
