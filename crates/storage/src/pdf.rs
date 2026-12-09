use std::io::{self, Write};
use std::path::Path;

use urlaubstool_application::PdfFileRepository;

use crate::database::{remove_failed_output, reserve_new_file, StorageError};

#[derive(Debug, Clone, Copy, Default)]
pub struct PdfFileStorage;

impl PdfFileRepository for PdfFileStorage {
    type Error = StorageError;

    fn write_pdf_to_new(&self, destination: &Path, contents: &[u8]) -> Result<(), Self::Error> {
        let mut file = reserve_new_file(destination)?;
        let result = file.write_all(contents).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| {
            if std::fs::read(destination)? == contents {
                Ok(())
            } else {
                Err(io::Error::other(
                    "Die PDF-Datei konnte nicht vollständig geprüft werden.",
                ))
            }
        });
        if let Err(source) = result {
            remove_failed_output(destination)?;
            return Err(StorageError::Io {
                path: destination.to_path_buf(),
                source,
            });
        }
        Ok(())
    }

    fn remove_new_pdf(&self, destination: &Path) -> Result<(), Self::Error> {
        remove_failed_output(destination)
    }
}
