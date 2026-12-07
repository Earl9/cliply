use crate::error::CliplyError;
use crate::runtime::AppContext;
use crate::services::database_service;

pub fn database_path(app: &AppContext) -> Result<std::path::PathBuf, CliplyError> {
    let app_data_dir = app.data_dir().to_path_buf();
    std::fs::create_dir_all(&app_data_dir)?;
    Ok(app_data_dir.join("cliply.db"))
}

pub fn initialize_storage(app: &AppContext) -> Result<(), CliplyError> {
    database_service::initialize(app)
}
