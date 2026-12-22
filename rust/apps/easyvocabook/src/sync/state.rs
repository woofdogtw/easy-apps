//! What has to be remembered between two synchronizations.

use super::decide::Synced;
use crate::store;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The times of each location when both sides were last the same.
    pub synced: BTreeMap<String, Synced>,
    /// The fingerprint of each server that the user trusts.
    pub trusted: BTreeMap<String, String>,
}

impl State {
    pub fn load(path: &Path) -> Self {
        store::read(path)
    }

    /// Changes the file, which other windows of this program may have changed too.
    pub fn update(path: &Path, change: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut state = Self::load(path);
        change(&mut state);
        store::write(path, &state)
    }
}
