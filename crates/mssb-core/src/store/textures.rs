//! Which textures of a file were replaced, and putting one of them back.

use std::sync::Arc;

use anyhow::Result;

use super::Store;
use crate::formats;
use crate::index::Entry;
use crate::texedit;
use crate::together::Change;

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

    /// What puts these textures of the entry back and leaves its others: the original itself when
    /// nothing else was changed. None when the file was never changed.
    pub fn with_original_textures(&self, e: &Entry, which: &[usize]) -> Result<Option<Change>> {
        let Some(original) = self.original(e)? else {
            return Ok(None);
        };
        let was = formats::identify(&original)?;
        let mut data = self.data(e)?.to_vec();
        for &n in which {
            let now = formats::identify(&data)?;
            data = texedit::restore_texture(&data, &now, &original, &was, n)?;
        }
        let now = formats::identify(&data)?;
        let same = texedit::only_moved(&data, &now, &original, &was)?;
        if same {
            return Ok(Some(Change::Restore));
        }
        if let Some(shorter) = texedit::as_laid_out(&data, &now, &original, &was)? {
            data = shorter;
        }
        Ok(Some(Change::Write(Arc::new(data))))
    }
}
