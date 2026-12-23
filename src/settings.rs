/* Contelia
 * Copyright (C) 2026  Mathieu Schroeter <mathieu@schroetersa.ch>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const METADATA_JSON: &str = ".contelia.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub volume: Option<usize>,
}

pub struct Settings {
    path: PathBuf,
    pub metadata: Option<Metadata>,
}

impl Settings {
    pub fn from_dir(path: &Path) -> Result<Self> {
        let metadata = None;
        let mut me = Self {
            path: path.to_path_buf(),
            metadata,
        };

        if me.load_metadata().is_err() {
            if let Err(e) = me.save_metadata(0) {
                eprintln!("Metadata error: {e:#}");
            }
        }

        Ok(me)
    }

    fn load_metadata(&mut self) -> Result<()> {
        println!("Load metadata for {:?}", self.path);

        let metadata_path = self.path.join(METADATA_JSON);
        self.metadata = if fs::exists(&metadata_path)? {
            let json =
                fs::read_to_string(metadata_path).context("Cannot read the metadata json file")?;
            serde_json::from_str(&json).context("Cannot parse the metadata json file")?
        } else {
            None
        };

        Ok(())
    }

    pub fn save_metadata(&mut self, volume: usize) -> Result<()> {
        println!("Save volume {:?}", volume);

        let metadata_path = self.path.join(METADATA_JSON);
        let save_current = volume != 0;
        if save_current {
            self.metadata = Some(Metadata {
                volume: Some(volume),
            });
        } else {
            self.metadata = Some(Metadata { volume: None });
        }

        let file =
            fs::File::create(metadata_path).context("The metadata json file cannot be created")?;
        serde_json::to_writer_pretty(file, &self.metadata)
            .context("Cannot write metadata to the metadata json file")?;

        Ok(())
    }
}
