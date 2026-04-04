use super::StorageBackend;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use tokio::fs;

#[derive(Debug, Clone)]
pub struct LocalStorage {
    base_path: PathBuf,
}

impl LocalStorage {
    pub fn new(base_path: impl AsRef<Path>) -> Self {
        Self {
            base_path: base_path.as_ref().to_path_buf(),
        }
    }

    pub async fn init(&self) -> Result<()> {
        fs::create_dir_all(&self.base_path)
            .await
            .context("Failed to create storage directory")?;
        tracing::info!("Storage initialized at {:?}", self.base_path);
        Ok(())
    }
}

#[axum::async_trait]
impl StorageBackend for LocalStorage {
    async fn store(&self, relative_path: &str, data: &[u8]) -> Result<PathBuf> {
        let full = self.base_path.join(relative_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)
                .await
                .context("Failed to create parent directories")?;
        }
        fs::write(&full, data)
            .await
            .context("Failed to write file")?;
        tracing::debug!("Stored {} bytes at {:?}", data.len(), full);
        Ok(full)
    }

    async fn read(&self, relative_path: &str) -> Result<Vec<u8>> {
        let full = self.base_path.join(relative_path);
        fs::read(&full)
            .await
            .with_context(|| format!("Failed to read file: {:?}", full))
    }

    fn full_path(&self, relative_path: &str) -> PathBuf {
        self.base_path.join(relative_path)
    }

    async fn exists(&self, relative_path: &str) -> Result<bool> {
        let full = self.base_path.join(relative_path);
        Ok(full.exists())
    }

    async fn delete(&self, relative_path: &str) -> Result<()> {
        let full = self.base_path.join(relative_path);
        if full.exists() {
            fs::remove_file(&full)
                .await
                .with_context(|| format!("Failed to delete file: {:?}", full))?;
        }
        Ok(())
    }

    async fn delete_dir(&self, relative_path: &str) -> Result<()> {
        let full = self.base_path.join(relative_path);
        if full.exists() {
            fs::remove_dir_all(&full)
                .await
                .with_context(|| format!("Failed to delete directory: {:?}", full))?;
            tracing::info!("Deleted directory {:?}", full);
        }
        Ok(())
    }
}
