use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

/// Compute SHA256 hash of a file, returning the hex string.
///
/// Uses a single spawn_blocking call to avoid per-read context switches
/// between the async runtime and the blocking thread pool.
pub async fn sha256_file(path: &Path) -> io::Result<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut file = std::fs::File::open(&path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];

        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }

        Ok(format!("{:x}", hasher.finalize()))
    })
    .await
    .map_err(|e| io::Error::other(e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn test_sha256_known_value() {
        let dir = std::env::temp_dir().join("aptx-fetch-test-hash");
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("test_hash.txt");

        let mut f = tokio::fs::File::create(&path).await.unwrap();
        f.write_all(b"hello world\n").await.unwrap();
        f.flush().await.unwrap();
        drop(f);

        let hash = sha256_file(&path).await.unwrap();
        // echo -n "hello world\n" | sha256sum — but with actual newline
        assert_eq!(
            hash,
            "a948904f2f0f479b8f8197694b30184b0d2ed1c1cd2a1ec0fb85d299a192a447"
        );

        tokio::fs::remove_file(&path).await.unwrap();
        let _ = tokio::fs::remove_dir(&dir).await;
    }

    #[tokio::test]
    async fn test_sha256_empty_file() {
        let dir = std::env::temp_dir().join("aptx-fetch-test-hash-empty");
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("empty.txt");

        tokio::fs::File::create(&path).await.unwrap();

        let hash = sha256_file(&path).await.unwrap();
        assert_eq!(
            hash,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );

        tokio::fs::remove_file(&path).await.unwrap();
        let _ = tokio::fs::remove_dir(&dir).await;
    }
}
