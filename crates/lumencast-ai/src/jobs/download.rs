//! Download generated media to disk. Media URLs from providers expire, so
//! this runs right after a job completes. No auth header is ever sent here:
//! media lives on CDNs that must not receive the provider key.

use std::path::{Path, PathBuf};

use base64::Engine as _;
use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::http::map_reqwest;
use crate::AiError;

/// Refuse single files larger than this.
pub const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

/// Download every URL into `dest_dir` as `<stem>_<n>.<ext>`.
pub async fn download_all(
    client: &reqwest::Client,
    urls: &[String],
    dest_dir: &Path,
    stem: &str,
) -> Result<Vec<PathBuf>, AiError> {
    tokio::fs::create_dir_all(dest_dir).await?;
    let stem = sanitize(stem);
    let mut out = Vec::with_capacity(urls.len());
    for (i, url) in urls.iter().enumerate() {
        let base = dest_dir.join(format!("{stem}_{i}"));
        out.push(download_one(client, url, &base).await?);
    }
    Ok(out)
}

async fn download_one(client: &reqwest::Client, url: &str, base: &Path) -> Result<PathBuf, AiError> {
    if let Some(rest) = url.strip_prefix("data:") {
        return write_data_uri(rest, base).await;
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(AiError::Provider(format!(
            "refusing to download unsupported URL scheme: {}",
            crate::error::truncate(url, 80)
        )));
    }
    let resp = client.get(url).send().await.map_err(map_reqwest)?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AiError::from_status(status.as_u16(), &body, None));
    }
    if resp.content_length().is_some_and(|n| n > MAX_DOWNLOAD_BYTES) {
        return Err(AiError::Provider("generated file is too large to download".into()));
    }
    let mime = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(str::to_string);
    let ext = mime.as_deref().and_then(ext_for_mime).or_else(|| ext_from_url(url)).unwrap_or("bin");
    let path = base.with_extension(ext);
    let tmp = base.with_extension(format!("{ext}.part"));
    let mut file = tokio::fs::File::create(&tmp).await?;
    let mut written: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(map_reqwest)?;
        written += chunk.len() as u64;
        if written > MAX_DOWNLOAD_BYTES {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(AiError::Provider("generated file is too large to download".into()));
        }
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    tokio::fs::rename(&tmp, &path).await?;
    Ok(path)
}

/// `rest` is everything after `data:`, e.g. `image/png;base64,iVBOR...`.
async fn write_data_uri(rest: &str, base: &Path) -> Result<PathBuf, AiError> {
    let (meta, payload) = rest.split_once(',').ok_or_else(|| AiError::Provider("malformed data URI".into()))?;
    if !meta.ends_with(";base64") {
        return Err(AiError::Provider("only base64 data URIs are supported".into()));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| AiError::Provider(format!("bad base64 image data: {e}")))?;
    let ext = ext_for_mime(meta.trim_end_matches(";base64")).unwrap_or("bin");
    let path = base.with_extension(ext);
    tokio::fs::write(&path, bytes).await?;
    Ok(path)
}

pub(crate) fn ext_for_mime(mime: &str) -> Option<&'static str> {
    let essence = mime.split(';').next()?.trim().to_ascii_lowercase();
    Some(match essence.as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/avif" => "avif",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "model/gltf-binary" => "glb",
        _ => return None,
    })
}

fn ext_from_url(url: &str) -> Option<&'static str> {
    let path = url.split(['?', '#']).next()?;
    let ext = path.rsplit('/').next()?.rsplit_once('.')?.1.to_ascii_lowercase();
    ["png", "jpg", "jpeg", "webp", "gif", "avif", "mp4", "webm", "glb"].into_iter().find(|e| *e == ext)
}

fn sanitize(stem: &str) -> String {
    let s: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(80)
        .collect();
    if s.is_empty() {
        "output".into()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions() {
        assert_eq!(ext_for_mime("image/jpeg; charset=binary"), Some("jpg"));
        assert_eq!(ext_from_url("https://x/y/z.PNG?sig=1"), Some("png"));
        assert_eq!(ext_from_url("https://x/y/z"), None);
        assert_eq!(sanitize("../../etc"), "______etc");
    }
}
