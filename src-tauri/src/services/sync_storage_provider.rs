use crate::error::CliplyError;
use crate::services::sync_control::{CancellableReader, SyncControl};
use base64::{engine::general_purpose, Engine as _};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Cursor, Read};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use suppaftp::native_tls::TlsConnector;
use suppaftp::{FtpStream, NativeTlsConnector, NativeTlsFtpStream};
use url::Url;

pub trait SyncStorageProvider {
    fn list(&self, path: &str) -> Result<Vec<SyncStorageEntry>, CliplyError>;
    fn read(&self, path: &str) -> Result<Vec<u8>, CliplyError>;
    fn write(&self, path: &str, data: &[u8]) -> Result<(), CliplyError>;
    fn delete(&self, path: &str) -> Result<(), CliplyError>;
    fn exists(&self, path: &str) -> Result<bool, CliplyError>;
}

pub(crate) struct ControlledProvider {
    pub(crate) inner: Box<dyn SyncStorageProvider>,
    pub(crate) control: SyncControl,
}

impl SyncStorageProvider for ControlledProvider {
    fn list(&self, path: &str) -> Result<Vec<SyncStorageEntry>, CliplyError> {
        self.control.check()?;
        let result = self.inner.list(path);
        self.control.check()?;
        result
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, CliplyError> {
        self.control.check()?;
        let result = self.inner.read(path);
        self.control.check()?;
        result
    }
    fn write(&self, path: &str, data: &[u8]) -> Result<(), CliplyError> {
        self.control.check()?;
        let result = self.inner.write(path, data);
        self.control.check()?;
        result
    }
    fn delete(&self, path: &str) -> Result<(), CliplyError> {
        self.control.check()?;
        let result = self.inner.delete(path);
        self.control.check()?;
        result
    }
    fn exists(&self, path: &str) -> Result<bool, CliplyError> {
        self.control.check()?;
        let result = self.inner.exists(path);
        self.control.check()?;
        result
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncStorageEntry {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
#[derive(Default)]
pub enum SyncProviderConfig {
    #[default]
    Disabled,
    LocalFolder {
        path: String,
    },
    Webdav {
        url: String,
        username: String,
        password: String,
        #[serde(alias = "remote_path")]
        remote_path: String,
    },
    Sftp {
        host: String,
        port: u16,
        username: String,
        auth_type: String,
        #[serde(alias = "remote_path")]
        remote_path: String,
    },
    Ftp {
        host: String,
        port: u16,
        username: String,
        password: String,
        secure: bool,
        #[serde(alias = "remote_path")]
        remote_path: String,
    },
    S3 {
        endpoint: String,
        bucket: String,
        #[serde(alias = "access_key_id")]
        access_key_id: String,
        #[serde(alias = "secret_access_key")]
        secret_access_key: String,
        region: String,
        prefix: String,
    },
}

#[derive(Debug, Clone)]
pub struct LocalFolderSyncProvider {
    root: PathBuf,
}

impl LocalFolderSyncProvider {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn resolve(&self, relative_path: &str) -> Result<PathBuf, CliplyError> {
        let normalized = relative_path.replace('\\', "/");
        let mut resolved = self.root.clone();
        for part in normalized.split('/') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                return Err(CliplyError::Sync("同步路径不允许访问上级目录".to_string()));
            }
            resolved.push(part);
        }
        Ok(resolved)
    }
}

impl SyncStorageProvider for LocalFolderSyncProvider {
    fn list(&self, path: &str) -> Result<Vec<SyncStorageEntry>, CliplyError> {
        let directory = self.resolve(path)?;
        if !directory.exists() {
            return Ok(Vec::new());
        }

        let mut entries = Vec::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let name = entry.file_name().to_string_lossy().to_string();
            let relative = if path.is_empty() {
                name.clone()
            } else {
                format!("{}/{}", path.trim_matches('/'), name)
            };
            entries.push(SyncStorageEntry {
                path: relative.replace('\\', "/"),
                name,
                is_dir: metadata.is_dir(),
                size_bytes: metadata.len(),
                modified_at: None,
            });
        }
        entries.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(entries)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, CliplyError> {
        Ok(fs::read(self.resolve(path)?)?)
    }

    fn write(&self, path: &str, data: &[u8]) -> Result<(), CliplyError> {
        let output_path = self.resolve(path)?;
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(output_path, data)?;
        Ok(())
    }

    fn delete(&self, path: &str) -> Result<(), CliplyError> {
        let target = self.resolve(path)?;
        if target.is_dir() {
            fs::remove_dir_all(target)?;
        } else if target.exists() {
            fs::remove_file(target)?;
        }
        Ok(())
    }

    fn exists(&self, path: &str) -> Result<bool, CliplyError> {
        Ok(self.resolve(path)?.exists())
    }
}

/// D3：WebDAV 的超时语义保持不变（连接 / 读 / 写各 15s）。
const WEBDAV_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone)]
pub struct WebdavSyncProvider {
    url: String,
    username: String,
    password: String,
    remote_path: String,
    /// D3：改为持有 Agent（连接池 + 15s 超时），不再每个请求重建。
    agent: ureq::Agent,
}

impl WebdavSyncProvider {
    pub fn new(url: String, username: String, password: String, remote_path: String) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(WEBDAV_TIMEOUT)
            .timeout_read(WEBDAV_TIMEOUT)
            .timeout_write(WEBDAV_TIMEOUT)
            .build();

        Self {
            url,
            username,
            password,
            remote_path,
            agent,
        }
    }

    pub fn validate_url(url: &str) -> Result<(), CliplyError> {
        let parsed = Url::parse(url.trim())
            .map_err(|_| CliplyError::Sync("WebDAV 地址格式不正确".to_string()))?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(CliplyError::Sync(
                "WebDAV 地址必须以 http:// 或 https:// 开头".to_string(),
            ));
        }
        Ok(())
    }

    /// D3：Agent 在构造时创建一次，之后所有请求复用同一个连接池与超时配置。
    fn agent(&self) -> &ureq::Agent {
        &self.agent
    }

    fn parse_base_url(&self) -> Result<Url, CliplyError> {
        let mut url = Url::parse(self.url.trim())
            .map_err(|_| CliplyError::Sync("WebDAV 地址格式不正确".to_string()))?;
        if url.scheme() != "http" && url.scheme() != "https" {
            return Err(CliplyError::Sync(
                "WebDAV 地址必须以 http:// 或 https:// 开头".to_string(),
            ));
        }
        url.set_query(None);
        url.set_fragment(None);
        Ok(url)
    }

    fn request(&self, method: &str, relative_path: &str) -> Result<ureq::Request, CliplyError> {
        let url = self.resolve_url(relative_path, false)?;
        Ok(self
            .agent()
            .request(method, &url)
            .set("Authorization", &self.basic_auth_header())
            .set("User-Agent", "Cliply/0.1")
            .set("Accept", "*/*"))
    }

    fn basic_auth_header(&self) -> String {
        let credential = format!("{}:{}", self.username, self.password);
        format!(
            "Basic {}",
            general_purpose::STANDARD.encode(credential.as_bytes())
        )
    }

    fn resolve_url(
        &self,
        relative_path: &str,
        trailing_slash: bool,
    ) -> Result<String, CliplyError> {
        let mut url = self.parse_base_url()?;
        let base_parts = url
            .path_segments()
            .map(|segments| {
                segments
                    .filter(|part| !part.is_empty())
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let remote_parts = safe_path_parts(&self.remote_path)?;
        let relative_parts = safe_path_parts(relative_path)?;

        url.set_path("");
        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| CliplyError::Sync("WebDAV 地址不能作为目录使用".to_string()))?;
            for part in base_parts
                .iter()
                .chain(remote_parts.iter())
                .chain(relative_parts.iter())
            {
                segments.push(part);
            }
            if trailing_slash {
                segments.push("");
            }
        }

        Ok(url.to_string())
    }

    fn ensure_parent_dirs(&self, path: &str) -> Result<(), CliplyError> {
        let mut parent_parts = safe_path_parts(path)?;
        parent_parts.pop();

        let remote_parts = safe_path_parts(&self.remote_path)?;
        let mut current = Vec::new();
        for part in remote_parts.iter().chain(parent_parts.iter()) {
            current.push(part.clone());
            self.mkcol_for_remote_parts(&current)?;
        }
        Ok(())
    }

    fn mkcol_for_remote_parts(&self, parts: &[String]) -> Result<(), CliplyError> {
        let url = self.resolve_url_for_remote_parts(parts, true)?;
        let request = self
            .agent()
            .request("MKCOL", &url)
            .set("Authorization", &self.basic_auth_header())
            .set("User-Agent", "Cliply/0.1");
        match request.call() {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(405, _)) => Ok(()),
            Err(ureq::Error::Status(409, _)) => Err(CliplyError::Sync(
                "WebDAV 创建目录失败：父目录不存在或无权限".to_string(),
            )),
            Err(error) => Err(map_webdav_error("MKCOL", error)),
        }
    }

    fn resolve_url_for_remote_parts(
        &self,
        remote_relative_parts: &[String],
        trailing_slash: bool,
    ) -> Result<String, CliplyError> {
        let mut url = self.parse_base_url()?;
        let base_parts = url
            .path_segments()
            .map(|segments| {
                segments
                    .filter(|part| !part.is_empty())
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        url.set_path("");
        {
            let mut segments = url
                .path_segments_mut()
                .map_err(|_| CliplyError::Sync("WebDAV 地址不能作为目录使用".to_string()))?;
            for part in base_parts.iter().chain(remote_relative_parts.iter()) {
                segments.push(part);
            }
            if trailing_slash {
                segments.push("");
            }
        }

        Ok(url.to_string())
    }

    fn href_path(&self, href: &str) -> Result<String, CliplyError> {
        if let Ok(url) = Url::parse(href) {
            return Ok(url.path().to_string());
        }

        let base_url = self.parse_base_url()?;
        let joined = base_url
            .join(href)
            .map_err(|_| CliplyError::Sync("WebDAV 列表响应路径格式不正确".to_string()))?;
        Ok(joined.path().to_string())
    }
}

impl SyncStorageProvider for WebdavSyncProvider {
    fn list(&self, path: &str) -> Result<Vec<SyncStorageEntry>, CliplyError> {
        let url = self.resolve_url(path, true)?;
        let body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:">
  <d:prop>
    <d:displayname />
    <d:resourcetype />
    <d:getcontentlength />
    <d:getlastmodified />
  </d:prop>
</d:propfind>"#;
        let response = self
            .agent()
            .request("PROPFIND", &url)
            .set("Authorization", &self.basic_auth_header())
            .set("User-Agent", "Cliply/0.1")
            .set("Depth", "1")
            .set("Content-Type", "application/xml; charset=utf-8")
            .send_string(body);
        let xml = match response {
            Ok(response) => response
                .into_string()
                .map_err(|error| CliplyError::Sync(format!("WebDAV 列表读取失败：{error}")))?,
            Err(ureq::Error::Status(404, _)) => return Ok(Vec::new()),
            Err(error) => return Err(map_webdav_error("PROPFIND", error)),
        };

        let base_path = Url::parse(&url)
            .map_err(|_| CliplyError::Sync("WebDAV 列表路径格式不正确".to_string()))?
            .path()
            .trim_end_matches('/')
            .to_string()
            + "/";
        let self_path = base_path.trim_end_matches('/').to_string();
        let mut entries = Vec::new();

        for href in extract_webdav_hrefs(&xml) {
            let href_path = self.href_path(&href)?;
            if href_path.trim_end_matches('/') == self_path {
                continue;
            }
            if !href_path.starts_with(&base_path) {
                continue;
            }

            let remainder = href_path[base_path.len()..].trim_matches('/');
            if remainder.is_empty() || remainder.contains('/') {
                continue;
            }

            let child_path = if path.trim_matches('/').is_empty() {
                remainder.to_string()
            } else {
                format!("{}/{}", path.trim_matches('/'), remainder)
            };
            entries.push(SyncStorageEntry {
                path: child_path,
                name: remainder.to_string(),
                is_dir: href_path.ends_with('/'),
                size_bytes: 0,
                modified_at: None,
            });
        }

        entries.sort_by(|left, right| left.path.cmp(&right.path));
        entries.dedup_by(|left, right| left.path == right.path);
        Ok(entries)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, CliplyError> {
        let response = self
            .request("GET", path)?
            .call()
            .map_err(|error| map_webdav_error("GET", error))?;
        let mut reader = response.into_reader();
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .map_err(|error| CliplyError::Sync(format!("WebDAV 读取失败：{error}")))?;
        Ok(bytes)
    }

    fn write(&self, path: &str, data: &[u8]) -> Result<(), CliplyError> {
        self.ensure_parent_dirs(path)?;
        self.request("PUT", path)?
            .set("Content-Type", "application/octet-stream")
            .send_bytes(data)
            .map_err(|error| map_webdav_error("PUT", error))?;
        Ok(())
    }

    fn delete(&self, path: &str) -> Result<(), CliplyError> {
        match self.request("DELETE", path)?.call() {
            Ok(_) | Err(ureq::Error::Status(404, _)) => Ok(()),
            Err(error) => Err(map_webdav_error("DELETE", error)),
        }
    }

    fn exists(&self, path: &str) -> Result<bool, CliplyError> {
        match self.request("HEAD", path)?.call() {
            Ok(_) => Ok(true),
            Err(ureq::Error::Status(404, _)) => Ok(false),
            Err(ureq::Error::Status(405, _)) => Ok(!self.list(path)?.is_empty()),
            Err(error) => Err(map_webdav_error("HEAD", error)),
        }
    }
}

pub struct FtpSyncProvider {
    host: String,
    port: u16,
    username: String,
    password: String,
    secure: bool,
    remote_path: String,
    timeout: Duration,
    control: SyncControl,
    // One sync cycle issues dozens of small FTP operations; reusing the
    // logged-in control connection avoids a TCP connect + login + QUIT per
    // operation. The session is returned here only after a successful
    // operation — any error drops it so the next call reconnects cleanly.
    session: Mutex<Option<FtpConnection>>,
}

enum FtpStreamKind {
    Plain(FtpStream),
    Secure(NativeTlsFtpStream),
}

struct FtpConnection {
    stream: FtpStreamKind,
    control: SyncControl,
    timeout: Duration,
}

impl Drop for FtpConnection {
    fn drop(&mut self) {
        // QUIT waits for a reply and must not block error handling or shutdown.
        let _ = self.socket().shutdown(Shutdown::Both);
    }
}

impl FtpSyncProvider {
    pub fn new(
        host: String,
        port: u16,
        username: String,
        password: String,
        secure: bool,
        remote_path: String,
    ) -> Self {
        Self {
            host,
            port,
            username,
            password,
            secure,
            remote_path,
            timeout: Duration::from_secs(12),
            control: SyncControl::default(),
            session: Mutex::new(None),
        }
    }

    pub(crate) fn with_control(mut self, control: SyncControl) -> Self {
        self.control = control;
        self
    }

    fn take_session(&self) -> Result<FtpConnection, CliplyError> {
        self.control.check()?;
        if let Ok(mut session) = self.session.lock() {
            if let Some(mut connection) = session.take() {
                // NOOP verifies the cached connection is still alive.
                if connection.noop().is_ok() {
                    return Ok(connection);
                }
                drop(connection);
                self.control.check()?;
            }
        }

        self.connect()
    }

    fn store_session(&self, connection: FtpConnection) {
        if let Ok(mut session) = self.session.lock() {
            *session = Some(connection);
        }
    }

    fn connect(&self) -> Result<FtpConnection, CliplyError> {
        let address = self
            .socket_addr()
            .map_err(|error| CliplyError::Sync(format!("FTP 地址解析失败：{error}")))?;

        let socket = connect_ftp_socket(address, self.timeout, &self.control)
            .map_err(|error| CliplyError::Sync(format!("FTP 连接失败：{error}")))?;
        let timeout = self.timeout;
        let passive_control = self.control.clone();
        let passive = move |address| {
            connect_ftp_socket(address, timeout, &passive_control)
                .map_err(suppaftp::FtpError::ConnectionError)
        };
        let stream = if self.secure {
            let connector = TlsConnector::new()
                .map(NativeTlsConnector::from)
                .map_err(|error| CliplyError::Sync(format!("FTPS 初始化失败：{error}")))?;
            FtpStreamKind::Secure(
                NativeTlsFtpStream::connect_with_stream(socket)
                    .map_err(|error| CliplyError::Sync(format!("FTPS 连接失败：{error}")))?
                    .passive_stream_builder(passive)
                    .into_secure(connector, &self.host)
                    .map_err(|error| CliplyError::Sync(format!("FTPS 握手失败：{error}")))?,
            )
        } else {
            FtpStreamKind::Plain(
                FtpStream::connect_with_stream(socket)
                    .map_err(|error| CliplyError::Sync(format!("FTP 连接失败：{error}")))?
                    .passive_stream_builder(passive),
            )
        };
        let mut connection = FtpConnection {
            stream,
            control: self.control.clone(),
            timeout,
        };
        connection.login(&self.username, &self.password)?;
        Ok(connection)
    }

    fn socket_addr(&self) -> Result<SocketAddr, std::io::Error> {
        if let Ok(ip) = self.host.trim().parse::<std::net::IpAddr>() {
            return Ok(SocketAddr::new(ip, self.port));
        }
        // OS DNS resolution has no socket deadline. Bound our wait, and check
        // cancellation while the resolver finishes on its own worker.
        let host = self.host.trim().to_string();
        let port = self.port;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("cliply-ftp-dns".into())
            .spawn(move || {
                let result = (host.as_str(), port)
                    .to_socket_addrs()
                    .and_then(|mut addresses| {
                        addresses.next().ok_or_else(|| {
                            std::io::Error::new(std::io::ErrorKind::NotFound, "no address found")
                        })
                    });
                let _ = sender.send(result);
            })?;
        let deadline = std::time::Instant::now() + self.control.io_timeout(self.timeout)?;
        loop {
            self.control.io_timeout(self.timeout)?;
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "FTP 地址解析超时",
                ));
            }
            match receiver.recv_timeout(remaining.min(Duration::from_millis(100))) {
                Ok(result) => return result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return Err(std::io::Error::other("FTP 地址解析任务失败")),
            }
        }
    }

    fn connect_with_path(
        &self,
        relative_path: &str,
    ) -> Result<(FtpConnection, String), CliplyError> {
        let connection = self.take_session()?;
        let remote_path = self.resolve(relative_path)?;
        Ok((connection, remote_path))
    }

    fn resolve(&self, relative_path: &str) -> Result<String, CliplyError> {
        self.resolve_with_initial_dir(relative_path, None)
    }

    fn resolve_with_initial_dir(
        &self,
        relative_path: &str,
        _initial_directory: Option<&str>,
    ) -> Result<String, CliplyError> {
        let remote_path = normalize_ftp_remote_root(&self.remote_path);
        let is_absolute = remote_path.trim_start().starts_with('/');
        let mut parts = Vec::new();
        for part in remote_path.split('/') {
            push_safe_path_part(&mut parts, part)?;
        }
        for part in relative_path.replace('\\', "/").split('/') {
            push_safe_path_part(&mut parts, part)?;
        }
        let resolved = parts.join("/");
        if is_absolute {
            Ok(format!("/{resolved}"))
        } else {
            Ok(resolved)
        }
    }

    fn ensure_parent_dirs(
        &self,
        connection: &mut FtpConnection,
        path: &str,
    ) -> Result<(), CliplyError> {
        let mut parts = path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        if parts.is_empty() {
            return Ok(());
        }
        parts.pop();
        if parts.is_empty() {
            return Ok(());
        }

        let mut current = if path.starts_with('/') {
            "/".to_string()
        } else {
            String::new()
        };
        for part in parts {
            if current == "/" {
                current.push_str(part);
            } else if !current.is_empty() {
                current.push('/');
                current.push_str(part);
            } else {
                current.push_str(part);
            }
            if !connection.exists(&current)? {
                connection.mkdir(&current)?;
            }
        }
        Ok(())
    }
}

impl SyncStorageProvider for FtpSyncProvider {
    fn list(&self, path: &str) -> Result<Vec<SyncStorageEntry>, CliplyError> {
        let (mut connection, remote_path) = self.connect_with_path(path)?;
        let original_directory = ftp_path_probe(connection.pwd())?;
        let names = match connection.nlst(Some(&remote_path)) {
            Ok(names) => names,
            Err(error) if ftp_response_is_unavailable(&error) => {
                self.store_session(connection);
                return Ok(Vec::new());
            }
            Err(error) => return Err(CliplyError::Sync(format!("FTP 列表读取失败：{error}"))),
        };

        let mut entries = Vec::new();
        for raw_name in names {
            let name = raw_name
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(raw_name.as_str())
                .to_string();
            if name.is_empty() || name == "." || name == ".." {
                continue;
            }

            let child_path = if path.trim_matches('/').is_empty() {
                name.clone()
            } else {
                format!("{}/{}", path.trim_matches('/'), name)
            };
            let remote_child = self.resolve(&child_path)?;
            let is_dir = ftp_path_probe(connection.cwd(&remote_child))?.is_some();
            if is_dir {
                connection.restore_working_dir(original_directory.as_deref())?;
            }
            let size_bytes = if is_dir {
                0
            } else {
                ftp_path_probe(connection.size(&remote_child))?.unwrap_or(0) as u64
            };
            entries.push(SyncStorageEntry {
                path: child_path.replace('\\', "/"),
                name,
                is_dir,
                size_bytes,
                modified_at: None,
            });
        }
        self.store_session(connection);
        entries.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(entries)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>, CliplyError> {
        let (mut connection, remote_path) = self.connect_with_path(path)?;
        let bytes = connection
            .retr_as_buffer(&remote_path)
            .map_err(|error| CliplyError::Sync(format!("FTP 读取失败：{error}")))?
            .into_inner();
        self.store_session(connection);
        Ok(bytes)
    }

    fn write(&self, path: &str, data: &[u8]) -> Result<(), CliplyError> {
        let (mut connection, remote_path) = self.connect_with_path(path)?;
        self.ensure_parent_dirs(&mut connection, &remote_path)?;
        let mut cursor = Cursor::new(data);
        connection
            .put_file(&remote_path, &mut cursor)
            .map_err(|error| CliplyError::Sync(format!("FTP 写入失败：{error}")))?;
        self.store_session(connection);
        Ok(())
    }

    fn delete(&self, path: &str) -> Result<(), CliplyError> {
        let (mut connection, remote_path) = self.connect_with_path(path)?;
        if connection.is_dir(&remote_path)? {
            connection
                .rmdir(&remote_path)
                .map_err(|error| CliplyError::Sync(error.to_string()))?;
            self.store_session(connection);
            return Ok(());
        }
        if connection.file_exists(&remote_path)? {
            connection
                .rm(&remote_path)
                .map_err(|error| CliplyError::Sync(error.to_string()))?;
        }
        self.store_session(connection);
        Ok(())
    }

    fn exists(&self, path: &str) -> Result<bool, CliplyError> {
        let (mut connection, remote_path) = self.connect_with_path(path)?;
        let exists = connection.exists(&remote_path)?;
        self.store_session(connection);
        Ok(exists)
    }
}

impl FtpConnection {
    fn socket(&self) -> &TcpStream {
        match &self.stream {
            FtpStreamKind::Plain(stream) => stream.get_ref(),
            FtpStreamKind::Secure(stream) => stream.get_ref(),
        }
    }

    fn before_command(&self) -> Result<(), suppaftp::FtpError> {
        let timeout = self
            .control
            .io_timeout(self.timeout)
            .map_err(suppaftp::FtpError::ConnectionError)?;
        set_ftp_socket_timeouts(self.socket(), timeout).map_err(suppaftp::FtpError::ConnectionError)
    }

    fn login(&mut self, username: &str, password: &str) -> Result<(), CliplyError> {
        self.before_command()
            .map_err(|error| CliplyError::Sync(error.to_string()))?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.login(username, password),
            FtpStreamKind::Secure(stream) => stream.login(username, password),
        }
        .map_err(|error| CliplyError::Sync(format!("FTP 登录失败：{error}")))
    }

    fn nlst(&mut self, path: Option<&str>) -> Result<Vec<String>, suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.nlst(path),
            FtpStreamKind::Secure(stream) => stream.nlst(path),
        }
    }

    fn retr_as_buffer(&mut self, path: &str) -> Result<Cursor<Vec<u8>>, suppaftp::FtpError> {
        self.before_command()?;
        let control = &self.control;
        let read = |reader: &mut dyn Read| {
            let mut bytes = Vec::new();
            CancellableReader {
                inner: reader,
                control,
            }
            .read_to_end(&mut bytes)
            .map_err(suppaftp::FtpError::ConnectionError)?;
            Ok(Cursor::new(bytes))
        };
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.retr(path, read),
            FtpStreamKind::Secure(stream) => stream.retr(path, read),
        }
    }

    fn put_file(
        &mut self,
        path: &str,
        data: &mut Cursor<&[u8]>,
    ) -> Result<u64, suppaftp::FtpError> {
        self.before_command()?;
        let mut reader = CancellableReader {
            inner: data,
            control: &self.control,
        };
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.put_file(path, &mut reader),
            FtpStreamKind::Secure(stream) => stream.put_file(path, &mut reader),
        }
    }

    fn mkdir(&mut self, path: &str) -> Result<(), CliplyError> {
        self.before_command()
            .map_err(|error| CliplyError::Sync(error.to_string()))?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.mkdir(path),
            FtpStreamKind::Secure(stream) => stream.mkdir(path),
        }
        .map_err(|error| CliplyError::Sync(format!("FTP 创建目录失败：{error}")))
    }

    fn cwd(&mut self, path: &str) -> Result<(), suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.cwd(path),
            FtpStreamKind::Secure(stream) => stream.cwd(path),
        }
    }

    fn cdup(&mut self) -> Result<(), suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.cdup(),
            FtpStreamKind::Secure(stream) => stream.cdup(),
        }
    }

    fn pwd(&mut self) -> Result<String, suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.pwd(),
            FtpStreamKind::Secure(stream) => stream.pwd(),
        }
    }

    fn restore_working_dir(&mut self, path: Option<&str>) -> Result<(), CliplyError> {
        let result = if let Some(path) = path {
            self.cwd(path)
        } else {
            self.cdup()
        };
        result.map_err(|error| CliplyError::Sync(error.to_string()))
    }

    fn size(&mut self, path: &str) -> Result<usize, suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.size(path),
            FtpStreamKind::Secure(stream) => stream.size(path),
        }
    }

    fn rm(&mut self, path: &str) -> Result<(), suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.rm(path),
            FtpStreamKind::Secure(stream) => stream.rm(path),
        }
    }

    fn rmdir(&mut self, path: &str) -> Result<(), suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.rmdir(path),
            FtpStreamKind::Secure(stream) => stream.rmdir(path),
        }
    }

    fn exists(&mut self, path: &str) -> Result<bool, CliplyError> {
        if self.file_exists(path)? {
            return Ok(true);
        }
        self.is_dir(path)
    }

    fn file_exists(&mut self, path: &str) -> Result<bool, CliplyError> {
        Ok(ftp_path_probe(self.size(path))?.is_some())
    }

    fn is_dir(&mut self, path: &str) -> Result<bool, CliplyError> {
        let original_directory = ftp_path_probe(self.pwd())?;
        if ftp_path_probe(self.cwd(path))?.is_some() {
            self.restore_working_dir(original_directory.as_deref())?;
            return Ok(true);
        }
        Ok(false)
    }

    fn noop(&mut self) -> Result<(), suppaftp::FtpError> {
        self.before_command()?;
        match &mut self.stream {
            FtpStreamKind::Plain(stream) => stream.noop(),
            FtpStreamKind::Secure(stream) => stream.noop(),
        }
    }
}

fn set_ftp_socket_timeouts(socket: &TcpStream, timeout: Duration) -> std::io::Result<()> {
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))
}

fn ftp_response_is_unavailable(error: &suppaftp::FtpError) -> bool {
    matches!(error, suppaftp::FtpError::UnexpectedResponse(response)
        if matches!(response.status as u32, 500 | 501 | 502 | 504 | 550))
}

fn ftp_path_probe<T>(result: Result<T, suppaftp::FtpError>) -> Result<Option<T>, CliplyError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if ftp_response_is_unavailable(&error) => Ok(None),
        Err(error) => Err(CliplyError::Sync(format!("FTP 请求失败：{error}"))),
    }
}

fn connect_ftp_socket(
    address: SocketAddr,
    timeout: Duration,
    control: &SyncControl,
) -> std::io::Result<TcpStream> {
    let socket = TcpStream::connect_timeout(&address, control.io_timeout(timeout)?)?;
    // This must precede FTP's greeting read and any TLS negotiation.
    set_ftp_socket_timeouts(&socket, control.io_timeout(timeout)?)?;
    Ok(socket)
}

fn push_safe_path_part(parts: &mut Vec<String>, part: &str) -> Result<(), CliplyError> {
    let part = part.trim();
    if part.is_empty() || part == "." {
        return Ok(());
    }
    if part == ".." || part.contains('\\') {
        return Err(CliplyError::Sync("同步路径不允许访问上级目录".to_string()));
    }
    parts.push(part.to_string());
    Ok(())
}

fn safe_path_parts(path: &str) -> Result<Vec<String>, CliplyError> {
    let mut parts = Vec::new();
    for part in path.replace('\\', "/").split('/') {
        push_safe_path_part(&mut parts, part)?;
    }
    Ok(parts)
}

fn map_webdav_error(method: &str, error: ureq::Error) -> CliplyError {
    match error {
        ureq::Error::Status(status, _) => {
            CliplyError::Sync(format!("WebDAV {method} 失败：HTTP {status}"))
        }
        ureq::Error::Transport(error) => {
            CliplyError::Sync(format!("WebDAV {method} 连接失败：{error}"))
        }
    }
}

fn extract_webdav_hrefs(xml: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let mut hrefs = Vec::new();
    let mut cursor = 0;

    while let Some(open_offset) = lower[cursor..].find('<') {
        let open = cursor + open_offset;
        let Some(close_offset) = lower[open..].find('>') else {
            break;
        };
        let close = open + close_offset;
        let tag = lower[open + 1..close]
            .split_whitespace()
            .next()
            .unwrap_or("");
        if !tag.starts_with('/') && (tag == "href" || tag.ends_with(":href")) {
            let value_start = close + 1;
            let Some(end_offset) = lower[value_start..].find("</") else {
                break;
            };
            let value_end = value_start + end_offset;
            hrefs.push(decode_xml_entities(xml[value_start..value_end].trim()));
            cursor = value_end;
        } else {
            cursor = close + 1;
        }
    }

    hrefs
}

fn decode_xml_entities(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn normalize_ftp_remote_root(path: &str) -> String {
    let normalized = path.replace('\\', "/").trim().to_string();
    if let Some(path) = normalized.strip_prefix("mnt/") {
        return format!("/mnt/{path}");
    }
    normalized
}

#[cfg(test)]
#[path = "ftp_deadline_tests.rs"]
mod ftp_deadline_tests;

#[cfg(test)]
mod tests {
    use super::{
        extract_webdav_hrefs, FtpSyncProvider, LocalFolderSyncProvider, SyncProviderConfig,
        SyncStorageProvider, WebdavSyncProvider, WEBDAV_TIMEOUT,
    };
    use std::fs;
    use std::time::Duration;

    #[test]
    fn webdav_provider_reuses_a_single_agent_with_unchanged_timeouts() {
        let provider = WebdavSyncProvider::new(
            "https://dav.example.com/remote".to_string(),
            "user".to_string(),
            "secret".to_string(),
            "/cliply".to_string(),
        );

        // 同一个 provider 的所有请求走同一个 Agent（连接池随之复用）。
        let first: *const ureq::Agent = provider.agent();
        let second: *const ureq::Agent = provider.agent();
        assert_eq!(first, second, "Agent 必须是同一个实例");

        // 15s 超时语义保持不变。
        assert_eq!(WEBDAV_TIMEOUT, Duration::from_secs(15));

        // 机械判据：AgentBuilder 只应出现在构造路径里一次（只看生产代码，
        // 本测试自身的字符串不算）。
        let source = include_str!("sync_storage_provider.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("source is never empty");
        assert_eq!(
            production.matches("AgentBuilder::new()").count(),
            1,
            "AgentBuilder 只应在构造 Agent 的地方出现一次，不能在每个请求里重建"
        );
    }

    #[test]
    fn local_folder_provider_roundtrips_data() {
        let root = std::env::temp_dir().join(format!(
            "cliply-sync-provider-test-{}",
            uuid::Uuid::new_v4()
        ));
        let provider = LocalFolderSyncProvider::new(&root);

        provider
            .write("CliplySync/snapshots/test.cliply-sync", b"encrypted")
            .expect("write should succeed");
        assert!(provider
            .exists("CliplySync/snapshots/test.cliply-sync")
            .expect("exists should run"));
        assert_eq!(
            provider
                .read("CliplySync/snapshots/test.cliply-sync")
                .expect("read should succeed"),
            b"encrypted"
        );
        assert_eq!(
            provider
                .list("CliplySync/snapshots")
                .expect("list should succeed")
                .len(),
            1
        );
        provider
            .delete("CliplySync/snapshots/test.cliply-sync")
            .expect("delete should succeed");
        assert!(!provider
            .exists("CliplySync/snapshots/test.cliply-sync")
            .expect("exists should run"));

        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn local_folder_rejects_parent_traversal() {
        let provider = LocalFolderSyncProvider::new(std::env::temp_dir());
        let error = provider
            .write("../outside.cliply-sync", b"bad")
            .expect_err("parent traversal should fail");
        assert!(error.to_string().contains("上级目录"));
    }

    #[test]
    fn ftp_provider_normalizes_remote_paths() {
        let provider = FtpSyncProvider::new(
            "example.com".to_string(),
            21,
            "user".to_string(),
            "password".to_string(),
            false,
            "/cliply/./remote/".to_string(),
        );

        assert_eq!(
            provider
                .resolve("CliplySync\\snapshots/test.cliply-sync")
                .expect("path should resolve"),
            "/cliply/remote/CliplySync/snapshots/test.cliply-sync"
        );
    }

    #[test]
    fn ftp_provider_resolves_absolute_remote_paths() {
        let provider = FtpSyncProvider::new(
            "example.com".to_string(),
            21,
            "user".to_string(),
            "password".to_string(),
            false,
            "/user/sync/cliply".to_string(),
        );

        assert_eq!(
            provider
                .resolve("CliplySync/snapshots/test.cliply-sync")
                .expect("path should resolve"),
            "/user/sync/cliply/CliplySync/snapshots/test.cliply-sync"
        );
    }

    #[test]
    fn ftp_provider_keeps_absolute_mnt_paths() {
        let provider = FtpSyncProvider::new(
            "example.com".to_string(),
            21,
            "user".to_string(),
            "password".to_string(),
            false,
            "/mnt/user/sync/cliply".to_string(),
        );

        assert_eq!(
            provider
                .resolve_with_initial_dir("CliplySync/snapshots/test.cliply-sync", Some("/mnt"))
                .expect("path should resolve"),
            "/mnt/user/sync/cliply/CliplySync/snapshots/test.cliply-sync"
        );
    }

    #[test]
    fn ftp_provider_repairs_common_mnt_paths_without_leading_slash() {
        let provider = FtpSyncProvider::new(
            "example.com".to_string(),
            21,
            "user".to_string(),
            "password".to_string(),
            false,
            "mnt/user/sync/cliply".to_string(),
        );

        assert_eq!(
            provider
                .resolve_with_initial_dir("CliplySync/snapshots/test.cliply-sync", Some("/"))
                .expect("path should resolve"),
            "/mnt/user/sync/cliply/CliplySync/snapshots/test.cliply-sync"
        );
    }

    #[test]
    fn ftp_provider_rejects_parent_traversal() {
        let provider = FtpSyncProvider::new(
            "example.com".to_string(),
            21,
            "user".to_string(),
            "password".to_string(),
            false,
            "cliply".to_string(),
        );

        let error = provider
            .resolve("CliplySync/../manifest.json")
            .expect_err("parent traversal should fail");
        assert!(error.to_string().contains("上级目录"));
    }

    #[test]
    fn webdav_provider_resolves_urls_under_remote_path() {
        let provider = WebdavSyncProvider::new(
            "https://dav.example.com/remote.php/dav/files/earl/".to_string(),
            "earl".to_string(),
            "secret".to_string(),
            "cliply".to_string(),
        );

        assert_eq!(
            provider
                .resolve_url("CliplySync/snapshots/test.cliply-sync", false)
                .expect("path should resolve"),
            "https://dav.example.com/remote.php/dav/files/earl/cliply/CliplySync/snapshots/test.cliply-sync"
        );
    }

    #[test]
    fn webdav_provider_rejects_parent_traversal() {
        let provider = WebdavSyncProvider::new(
            "https://dav.example.com/remote.php/dav/files/earl/".to_string(),
            "earl".to_string(),
            "secret".to_string(),
            "cliply".to_string(),
        );

        let error = provider
            .resolve_url("CliplySync/../manifest.json", false)
            .expect_err("parent traversal should fail");
        assert!(error.to_string().contains("上级目录"));
    }

    #[test]
    fn webdav_href_parser_accepts_namespaced_href_tags() {
        let xml = r#"
            <d:multistatus xmlns:d="DAV:">
              <d:response><d:href>/dav/cliply/CliplySync/snapshots/</d:href></d:response>
              <d:response><d:href>/dav/cliply/CliplySync/snapshots/a.cliply-sync</d:href></d:response>
            </d:multistatus>
        "#;

        assert_eq!(
            extract_webdav_hrefs(xml),
            vec![
                "/dav/cliply/CliplySync/snapshots/",
                "/dav/cliply/CliplySync/snapshots/a.cliply-sync"
            ]
        );
    }

    #[test]
    fn ftp_provider_config_uses_camel_case_json_and_accepts_legacy_snake_case() {
        let config = SyncProviderConfig::Ftp {
            host: "192.0.2.10".to_string(),
            port: 21,
            username: "root".to_string(),
            password: "secret".to_string(),
            secure: false,
            remote_path: "/mnt/user/sync/cliply".to_string(),
        };

        let json = serde_json::to_string(&config).expect("config should serialize");
        assert!(json.contains("\"remotePath\""));
        assert!(!json.contains("\"remote_path\""));

        let parsed: SyncProviderConfig = serde_json::from_str(
            r#"{
                "type": "ftp",
                "host": "192.0.2.10",
                "port": 21,
                "username": "root",
                "password": "secret",
                "secure": false,
                "remotePath": "/mnt/user/sync/cliply"
            }"#,
        )
        .expect("camelCase config should deserialize");
        assert_eq!(parsed, config);

        let legacy: SyncProviderConfig = serde_json::from_str(
            r#"{
                "type": "ftp",
                "host": "192.0.2.10",
                "port": 21,
                "username": "root",
                "password": "secret",
                "secure": false,
                "remote_path": "/mnt/user/sync/cliply"
            }"#,
        )
        .expect("snake_case config should deserialize");
        assert_eq!(legacy, config);
    }

    #[test]
    #[ignore = "requires a real FTP server configured with CLIPLY_TEST_FTP_* env vars"]
    fn ftp_provider_roundtrips_against_configured_server() {
        let host = std::env::var("CLIPLY_TEST_FTP_HOST").expect("CLIPLY_TEST_FTP_HOST is required");
        let port = std::env::var("CLIPLY_TEST_FTP_PORT")
            .ok()
            .and_then(|value| value.parse::<u16>().ok())
            .unwrap_or(21);
        let username =
            std::env::var("CLIPLY_TEST_FTP_USER").expect("CLIPLY_TEST_FTP_USER is required");
        let password = std::env::var("CLIPLY_TEST_FTP_PASSWORD")
            .expect("CLIPLY_TEST_FTP_PASSWORD is required");
        let secure = std::env::var("CLIPLY_TEST_FTP_SECURE")
            .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let remote_path =
            std::env::var("CLIPLY_TEST_FTP_REMOTE_PATH").unwrap_or_else(|_| "cliply".to_string());
        let provider = FtpSyncProvider::new(host, port, username, password, secure, remote_path);
        let file_name = format!("CliplySync/ftp-provider-test-{}.tmp", uuid::Uuid::new_v4());
        let payload = b"cliply ftp provider test";

        provider
            .write(&file_name, payload)
            .expect("write should succeed");
        assert!(provider.exists(&file_name).expect("exists should run"));
        assert_eq!(
            provider.read(&file_name).expect("read should succeed"),
            payload
        );
        assert!(provider
            .list("CliplySync")
            .expect("list should succeed")
            .iter()
            .any(|entry| entry.path == file_name));
        provider.delete(&file_name).expect("delete should succeed");
        assert!(!provider.exists(&file_name).expect("exists should run"));
    }
}
