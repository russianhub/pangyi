//! 词书下载。只在设置程序里用 HTTP 取回正文，再交给书架写到本机。
//! 输入法 DLL 不链接这里。不打开浏览器，也不把网址交给系统。
//!
//! 根地址先读本机 `wordbook-source.txt`，没有再读 `wordbooks/download.txt`。
//! 仓库里的地址指向 main 上的词书文件，合并进 main 之后才能下载。
//! 这次请求内部可以跟随仍然是 https 的重定向。转到别的协议就停止。
//! 取回的如果是网页，报错，不把正文交出去。
//! 占位主机 `example.invalid` 直接返回说明，不发起连接。

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

#[allow(dead_code)]
#[path = "../../shared/wordbook_format.rs"]
mod format;
use format::{is_book_id, MAX_BOOK_BYTES};

const SHIPPED: &str = include_str!("../../wordbooks/download.txt");
const SOURCE_FILE: &str = "wordbook-source.txt";

pub const PLACEHOLDER_HINT: &str = "词书下载地址还是占位。请把维护者提供的 https 根地址写到本机的 wordbook-source.txt（不要把密钥提交进仓库）。程序会下载 <id>.tsv。";

pub(crate) fn download_url(dir: &Path, id: &str) -> Result<String, String> {
    book_url(&resolve_base(dir), id)
}

pub(crate) fn is_placeholder(url: &str) -> bool {
    matches!(host_of(url), Some(host) if host.eq_ignore_ascii_case("example.invalid") || host.to_ascii_lowercase().ends_with(".example.invalid"))
}

pub(crate) fn http_get(url: &str) -> Result<Vec<u8>, String> {
    if is_placeholder(url) {
        return Err(PLACEHOLDER_HINT.to_string());
    }
    if !url.starts_with("https://") {
        return Err("词书地址需要以 https:// 开头".to_string());
    }
    let host = host_of(url).unwrap_or("下载地址");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .https_only(true)
        .build();
    let response = match agent.get(url).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _)) => {
            return Err(format!("词书下载失败（HTTP {code}）"));
        }
        Err(ureq::Error::Transport(err))
            if err.kind() == ureq::ErrorKind::InsecureRequestHttpsOnly =>
        {
            return Err("词书下载被转到了非 https 地址，已在程序内停止".to_string());
        }
        Err(ureq::Error::Transport(_)) => {
            return Err(format!("没能从 {host} 下载词书"));
        }
    };
    if !response.get_url().starts_with("https://") {
        return Err("词书下载被转到了非 https 地址，已在程序内停止".to_string());
    }
    let content_type = response.header("content-type").map(str::to_string);
    let mut buf = Vec::new();
    response
        .into_reader()
        .take((MAX_BOOK_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| format!("没能从 {host} 下载词书"))?;
    if buf.len() > MAX_BOOK_BYTES {
        return Err("词书太大".to_string());
    }
    reject_page(content_type.as_deref(), &buf)?;
    Ok(buf)
}

/// 书架在写入前再查一次。测试里的假下载不经过 `http_get`，也要拦住网页。
pub(crate) fn book_text_from_download(body: &[u8]) -> Result<String, String> {
    reject_page(None, body)?;
    String::from_utf8(body.to_vec()).map_err(|_| "下载的词书不是 UTF-8".to_string())
}

fn reject_page(content_type: Option<&str>, body: &[u8]) -> Result<(), String> {
    if let Some(kind) = content_type {
        let kind = kind.split(';').next().unwrap_or(kind).trim();
        if kind.eq_ignore_ascii_case("text/html")
            || kind.eq_ignore_ascii_case("application/xhtml+xml")
        {
            return Err("下载到的是网页，不是词书".to_string());
        }
    }
    let sample = &body[..body.len().min(512)];
    let text = String::from_utf8_lossy(sample);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    let head = trimmed.get(..32).unwrap_or(trimmed).to_ascii_lowercase();
    if head.starts_with("<!doctype html")
        || head.starts_with("<html")
        || head.starts_with("<head")
        || head.starts_with("<body")
    {
        return Err("下载到的是网页，不是词书".to_string());
    }
    Ok(())
}

fn resolve_base(dir: &Path) -> String {
    if let Ok(text) = fs::read_to_string(dir.join(SOURCE_FILE)) {
        if let Some(line) = first_url(&text) {
            return line;
        }
    }
    first_url(SHIPPED).unwrap_or_else(|| "https://wordbooks.example.invalid/pangyi/v1".to_string())
}

fn book_url(base: &str, id: &str) -> Result<String, String> {
    if !is_book_id(id) {
        return Err("词书编号不正确".to_string());
    }
    let base = base.trim().trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err("词书地址需要以 https:// 开头".to_string());
    }
    let authority = base[8..].split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("词书地址里不要写账号或密钥".to_string());
    }
    Ok(format!("{base}/{id}.tsv"))
}

fn first_url(text: &str) -> Option<String> {
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        return Some(line.to_string());
    }
    None
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.trim().split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_is_not_contacted() {
        let url = "https://wordbooks.example.invalid/pangyi/v1/a1.tsv";
        assert!(is_placeholder(url));
        let err = http_get(url).unwrap_err();
        assert!(err.contains("占位"));
        assert!(!is_placeholder("https://files.example.com/pangyi/a1.tsv"));
    }

    #[test]
    fn url_is_https_path_without_secrets() {
        assert_eq!(
            book_url("https://files.example.com/pangyi/", "a1").unwrap(),
            "https://files.example.com/pangyi/a1.tsv"
        );
        assert!(book_url("http://files.example.com/pangyi", "a1").is_err());
        assert!(book_url("https://token@files.example.com/pangyi", "a1").is_err());
        assert!(book_url("https://files.example.com/pangyi", "A1").is_err());
    }

    #[test]
    fn local_source_file_overrides_the_placeholder() {
        let dir = std::env::temp_dir().join(format!("pangyi-src-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            download_url(&dir, "a1").unwrap(),
            "https://raw.githubusercontent.com/russianhub/pangyi/main/wordbooks/a1.tsv"
        );
        fs::write(
            dir.join(SOURCE_FILE),
            "# 本地\nhttps://files.example.com/pangyi\n",
        )
        .unwrap();
        assert_eq!(
            download_url(&dir, "traffic").unwrap(),
            "https://files.example.com/pangyi/traffic.tsv"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn html_page_is_not_a_wordbook() {
        assert!(reject_page(
            Some("text/html; charset=utf-8"),
            b"\xe4\xbd\xa0\xe5\xa5\xbd"
        )
        .is_err());
        assert!(reject_page(None, b"<!DOCTYPE html><html></html>").is_err());
        assert!(book_text_from_download(b"<html><body>x</body></html>").is_err());
        assert!(reject_page(Some("text/plain"), "你好\tnihao\tпривет\n".as_bytes()).is_ok());
    }
}
