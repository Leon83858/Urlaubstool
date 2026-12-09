use std::path::Path;

use crate::{MigrationRepository, RequestRepository, SchoolHolidayImport, SettingsRepository};

pub trait CalendarRepository {
    type Error: std::fmt::Display;

    fn load_school_holidays(
        &self,
        state_code: &str,
    ) -> Result<Option<SchoolHolidayImport>, Self::Error>;

    fn replace_school_holidays(&mut self, import: &SchoolHolidayImport) -> Result<(), Self::Error>;
}

pub trait BackupRepository {
    type Error: std::fmt::Display;

    fn backup_to_new(&self, destination: &Path) -> Result<(), Self::Error>;

    fn restore_from_backup(
        &mut self,
        backup: &Path,
        safety_backup: &Path,
    ) -> Result<(), Self::Error>;
}

pub trait PdfFileRepository {
    type Error: std::fmt::Display;

    fn write_pdf_to_new(&self, destination: &Path, contents: &[u8]) -> Result<(), Self::Error>;

    fn remove_new_pdf(&self, destination: &Path) -> Result<(), Self::Error>;
}

pub trait ApplicationRepository:
    SettingsRepository + RequestRepository + MigrationRepository + CalendarRepository + BackupRepository
{
}

impl<T> ApplicationRepository for T where
    T: SettingsRepository
        + RequestRepository
        + MigrationRepository
        + CalendarRepository
        + BackupRepository
{
}
