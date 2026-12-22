//! A local folder that stands in for a server in tests.

use super::Remote;
use crate::sync::{Error, Result};
use std::{fs, io::ErrorKind, path::PathBuf};

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(path: &std::path::Path) -> Self {
        Self(path.into())
    }
}

impl Remote for Folder {
    async fn connect(&mut self) -> Result<()> {
        if self.0.is_dir() {
            Ok(())
        } else {
            Err(Error::Folder)
        }
    }

    fn trust(&mut self, _: &str) {}

    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        match fs::read(self.0.join(name)) {
            Ok(content) => Ok(Some(content)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Refused(e.to_string())),
        }
    }

    async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()> {
        fs::write(self.0.join(name), content).map_err(|e| Error::Refused(e.to_string()))
    }

    async fn remove(&mut self, name: &str) -> Result<()> {
        let _ = fs::remove_file(self.0.join(name));
        Ok(())
    }

    async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
        fs::rename(self.0.join(from), self.0.join(to)).map_err(|e| Error::Refused(e.to_string()))
    }

    async fn close(&mut self) {}
}
