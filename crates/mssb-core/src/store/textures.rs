//! Which textures of a file were replaced, and putting one of them back.

use anyhow::Result;

use super::Store;
use crate::formats;
use crate::index::Entry;
use crate::texedit;

impl Store {
    /// The numbers of the entry's textures that aren't the original's.
    pub fn changed_textures(&self, e: &Entry) -> Result<Vec<usize>> {
        let Some(original) = self.original(e)? else {
            return Ok(Vec::new());
        };
        let was = formats::identify(&original)?;
        let (data, now) = (self.data(e)?, self.info(e)?);
        texedit::changed_textures(&data, &now, &original, &was)
    }

    /// The entry's file with texture `n` as in the original. None when the file was never changed.
    pub fn with_original_texture(&self, e: &Entry, n: usize) -> Result<Option<Vec<u8>>> {
        let Some(original) = self.original(e)? else {
            return Ok(None);
        };
        let was = formats::identify(&original)?;
        let (data, now) = (self.data(e)?, self.info(e)?);
        texedit::restore_texture(&data, &now, &original, &was, n).map(Some)
    }
}
