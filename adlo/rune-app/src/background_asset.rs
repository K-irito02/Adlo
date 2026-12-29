//! Browser custom background asset import and readback (desktop local files).
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use std::path::Path;

const BACKGROUND_DIR: &str = "adl-backgrounds";
const MAX_BACKGROUND_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundAsset {
    pub path: String,
    pub file_name: String,
    pub bytes: u64,
}

pub fn is_allowed_background_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "gif" | "mp4" | "webm")
}

fn sanitized_file_name(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(
            |ch| {
                if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') { ch } else { '_' }
            },
        )
        .collect();
    let trimmed = cleaned.trim_matches('.').to_string();
    if trimmed.is_empty() { "background.bin".to_string() } else { trimmed }
}

pub fn import_background_file(data_dir: &Path, source: &Path) -> Result<BackgroundAsset, String> {
    if !source.is_file() {
        return Err("背景素材文件不存在".to_string());
    }
    if !is_allowed_background_file(source) {
        return Err("不支持该文件类型".to_string());
    }
    let metadata =
        std::fs::metadata(source).map_err(|error| format!("读取文件信息失败：{error}"))?;
    if metadata.len() > MAX_BACKGROUND_BYTES {
        return Err("背景素材超过 200 MB 上限".to_string());
    }
    let dir = data_dir.join(BACKGROUND_DIR);
    std::fs::create_dir_all(&dir).map_err(|error| format!("创建背景目录失败：{error}"))?;
    let raw_name = source.file_name().and_then(|value| value.to_str()).unwrap_or("background.bin");
    let mut name = sanitized_file_name(raw_name);
    let mut dest = dir.join(&name);
    if dest.exists() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let stem = Path::new(&name)
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("background")
            .to_string();
        let ext = Path::new(&name).extension().and_then(|value| value.to_str()).unwrap_or("");
        name = if ext.is_empty() {
            format!("{stem}-{stamp}")
        } else {
            format!("{stem}-{stamp}.{ext}")
        };
        dest = dir.join(&name);
    }
    std::fs::copy(source, &dest).map_err(|error| format!("复制背景素材失败：{error}"))?;
    Ok(BackgroundAsset {
        path: dest.to_string_lossy().into_owned(),
        file_name: name,
        bytes: metadata.len(),
    })
}

#[cfg(test)]
pub fn background_file_path(
    data_dir: &Path,
    file_name: &str,
) -> Result<std::path::PathBuf, String> {
    if file_name.is_empty()
        || file_name.contains('/')
        || file_name.contains('\\')
        || file_name == "."
        || file_name == ".."
    {
        return Err("非法背景素材文件名".to_string());
    }
    let path = data_dir.join(BACKGROUND_DIR).join(file_name);
    if !is_allowed_background_file(&path) {
        return Err("不支持的背景素材类型".to_string());
    }
    Ok(path)
}

#[cfg(test)]
pub fn read_background_file(data_dir: &Path, file_name: &str) -> Result<Vec<u8>, String> {
    let path = background_file_path(data_dir, file_name)?;
    std::fs::read(&path).map_err(|error| format!("读取背景素材失败：{error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_copies_allowed_media_and_rejects_bad_types() {
        let root = std::env::temp_dir().join(format!("adl-bg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("my background.png");
        let bad = root.join("notes.txt");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&src, b"png-bytes").unwrap();
        std::fs::write(&bad, b"text").unwrap();
        let data = root.join("data");
        let asset = import_background_file(&data, &src).unwrap();
        assert_eq!(asset.bytes, 9);
        assert!(Path::new(&asset.path).exists());
        assert_eq!(std::fs::read(&asset.path).unwrap(), b"png-bytes");
        assert_eq!(read_background_file(&data, &asset.file_name).unwrap(), b"png-bytes");
        assert!(import_background_file(&data, &bad).is_err());
        assert!(background_file_path(&data, "../escape.png").is_err());
        // Importing the same source again picks a distinct destination.
        let second = import_background_file(&data, &src).unwrap();
        assert_ne!(second.file_name, asset.file_name);
        let _ = std::fs::remove_dir_all(&root);
    }
}
