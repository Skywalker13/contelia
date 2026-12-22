/* Contelia
 * Copyright (C) 2025  Mathieu Schroeter <mathieu@schroetersa.ch>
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

use crate::book::{Book, book::Source};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const METADATA_JSON: &str = ".contelia.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub volume: Option<usize>,
}

pub struct Books {
    path: PathBuf,
    books: Vec<Book>,
    current_book_index: usize,

    pub(super) metadata: Option<Metadata>,
}

impl Books {
    pub fn from_dir(path: &Path) -> Result<Self> {
        let current_book_index = 0;
        let books = vec![];
        let metadata = None;

        let mut me = Self {
            path: path.to_path_buf(),
            books,
            current_book_index,

            metadata,
        };
        me.reload();

        Ok(me)
    }

    fn load(path: &Path) -> Result<(Vec<Book>, usize), Box<dyn Error>> {
        let mut books = Vec::new();
        let mut book_index: usize = 0;

        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }

            let factory_disabled = path.join(".factory_disabled");
            if fs::exists(&factory_disabled)? {
                continue;
            }

            let source = if Book::is_story_archive(&path) {
                Source::StoryArchive(&path)
            } else if Book::is_story_fs(&path) {
                Source::StoryFs(&path)
            } else {
                continue;
            };

            match Book::from_source(source) {
                Ok(mut book) => {
                    let metadata = book.metadata();
                    if let Some(metadata) = metadata {
                        let position = metadata.position;
                        if let Some(position) = position {
                            if position > Duration::from_millis(0) {
                                if book_index == 0 {
                                    book_index = books.len();
                                } else {
                                    /* Ensure only one book with a duration */
                                    if let Err(e) = book.save_metadata(Duration::from_millis(0)) {
                                        eprintln!("Metadata error: {e:#}");
                                    }
                                }
                            }
                        }
                    }

                    books.push(book);
                }
                Err(e) => eprintln!("Cannot load the book {:?}: {}", path, e),
            }
        }

        println!("Loaded {} books, index {}", books.len(), book_index);

        Ok((books, book_index))
    }

    pub fn reload(&mut self) {
        let (mut books, mut book_index) = Self::load(&self.path).unwrap_or_default();

        /* Load the "empty" book, because the user must enable the captive
         * portal in order to load real books. In other words, it's empty.
         */
        if books.len() == 0 {
            match env::current_exe() {
                Ok(current_exe) => {
                    let mut base_books_dir = current_exe;
                    base_books_dir.pop();
                    base_books_dir.pop();
                    base_books_dir = base_books_dir.join("share/contelia/books");

                    (books, _) = Self::load(base_books_dir.as_path()).unwrap_or_default();
                    book_index = 0;
                }
                _ => {}
            }
        }

        self.books = books;
        self.current_book_index = book_index;

        if self.load_metadata().is_err() {
            if let Err(e) = self.save_metadata(0) {
                eprintln!("Metadata error: {e:#}");
            }
        }
    }

    pub fn get(&mut self) -> Option<&mut Book> {
        self.books.get_mut(self.current_book_index)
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

    pub fn button_wheel_right(&mut self) {
        let mut book_index = self.current_book_index as isize;
        book_index = book_index + 1;
        if book_index >= self.books.len() as isize {
            self.current_book_index = 0;
        } else {
            self.current_book_index = book_index as usize;
        }
    }

    pub fn button_wheel_left(&mut self) {
        let mut book_index = self.current_book_index as isize;
        book_index = book_index - 1;
        if book_index < 0 {
            self.current_book_index = self.books.len() - 1;
        } else {
            self.current_book_index = book_index as usize;
        }
    }
}
