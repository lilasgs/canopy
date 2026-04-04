pub mod local;

use anyhow::Result;
use std::path::PathBuf;

#[axum::async_trait]
pub trait StorageBackend: Send + Sync {
    /// Store bytes at the given relative path. Returns the full path where stored.
    async fn store(&self, relative_path: &str, data: &[u8]) -> Result<PathBuf>;

    /// Read the full contents of a file at the given relative path.
    async fn read(&self, relative_path: &str) -> Result<Vec<u8>>;

    /// Get the absolute filesystem path for a relative storage path.
    fn full_path(&self, relative_path: &str) -> PathBuf;

    /// Check if a file exists at the given relative path.
    async fn exists(&self, relative_path: &str) -> Result<bool>;

    /// Delete a file at the given relative path.
    async fn delete(&self, relative_path: &str) -> Result<()>;

    /// Delete an entire directory and its contents at the given relative path.
    async fn delete_dir(&self, relative_path: &str) -> Result<()>;
}

pub use local::LocalStorage;
