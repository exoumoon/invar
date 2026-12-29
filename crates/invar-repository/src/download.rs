//! Fetch metadata for components hosted at arbitrary download URLs.

use std::io::{self, Read};

use invar_component::Hashes;
use percent_encoding::percent_decode_str;
use reqwest::StatusCode;
use reqwest::blocking::Client;
use sha1::{Digest, Sha1};
use sha2::Sha512;
use url::Url;

#[derive(Debug, Clone)]
#[must_use]
pub struct DownloadMetadata {
    pub suggested_file_name: Option<String>,
    pub file_size: usize,
    pub hashes: Hashes,
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("Unsupported download URL scheme: {0:?}")]
    UnsupportedScheme(String),
    #[error("Failed to request the remote component")]
    Request(#[from] reqwest::Error),
    #[error("Unexpected HTTP status for a file download: {0}")]
    UnexpectedStatus(StatusCode),
    #[error("Failed to read the remote component")]
    Io(#[from] io::Error),
    #[error("The remote component is too large to represent its file size")]
    FileTooLarge,
}

/// Downloads a file and computes its size and hashes without persisting it.
///
/// The response is streamed through both hashers, so memory consumption is
/// independent of the file size. Redirects are followed by the HTTP client.
pub fn fetch_metadata(url: &Url) -> Result<DownloadMetadata, DownloadError> {
    let client = Client::builder().user_agent(crate::USER_AGENT).build()?;
    fetch_with_client(url, &client)
}

fn fetch_with_client(url: &Url, client: &Client) -> Result<DownloadMetadata, DownloadError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(DownloadError::UnsupportedScheme(url.scheme().into()));
    }

    let mut response = client.get(url.clone()).send()?.error_for_status()?;
    if response.status() != StatusCode::OK {
        return Err(DownloadError::UnexpectedStatus(response.status()));
    }
    let suggested_file_name = suggested_file_name(response.url());

    let mut sha1 = Sha1::new();
    let mut sha512 = Sha512::new();
    let mut file_size = 0usize;
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = response.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }

        file_size = file_size
            .checked_add(bytes_read)
            .ok_or(DownloadError::FileTooLarge)?;
        sha1.update(&buffer[..bytes_read]);
        sha512.update(&buffer[..bytes_read]);
    }

    let hashes = Hashes::new(sha1.finalize().into(), sha512.finalize().into());
    Ok(DownloadMetadata {
        suggested_file_name,
        file_size,
        hashes,
    })
}

fn suggested_file_name(url: &Url) -> Option<String> {
    let segment = url.path_segments()?.next_back()?;
    let file_name = percent_decode_str(segment).decode_utf8().ok()?;
    (!file_name.is_empty()).then(|| file_name.into_owned())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use reqwest::blocking::Client;
    use rstest::rstest;
    use url::Url;

    use super::{DownloadError, fetch_with_client, suggested_file_name};

    #[rstest]
    #[case("https://example.com/mod%20file.jar?version=1", Some("mod file.jar"))]
    #[case("https://example.com/download/", None)]
    fn file_name(#[case] url: &str, #[case] expected: Option<&str>) {
        assert_eq!(
            suggested_file_name(&Url::parse(url).unwrap()).as_deref(),
            expected
        );
    }

    /// Serve one HTTP response locally, without relying on third-party hosts.
    fn serve(response: Vec<u8>) -> (Url, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = vec![];
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            stream.write_all(&response).unwrap();
        });
        let url = Url::parse(&format!("http://{address}/example.jar")).unwrap();
        (url, handle)
    }

    #[test]
    fn hashes_and_size() {
        let body = b"invar\x00remote\n".repeat(2000);
        let mut response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len(),
        )
        .into_bytes();
        response.extend_from_slice(&body);
        let (url, server) = serve(response);
        let client = Client::builder().no_proxy().build().unwrap();
        let metadata = fetch_with_client(&url, &client).unwrap();
        server.join().unwrap();

        let expected = serde_yml::from_str(concat!(
            "sha1: 2c4c299cb8c813cebba52f1fb321c88a3944c3d7\n",
            "sha512: 25f7ebf451dd7f39dc07b863b00afb508c692d35c01dcfe20c99e126261b457cd665cf628c092e17565194d134008dd87395361c6d6e779ec28ae63516440063\n",
        )).unwrap();
        assert_eq!(metadata.hashes, expected);
        assert_eq!(metadata.file_size, body.len());
        assert_eq!(metadata.suggested_file_name.as_deref(), Some("example.jar"));
    }

    #[test]
    fn failed_download() {
        let (url, server) = serve(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
        );
        let client = Client::builder().no_proxy().build().unwrap();
        assert!(matches!(
            fetch_with_client(&url, &client),
            Err(DownloadError::Request(_))
        ));
        server.join().unwrap();
    }

    #[test]
    fn incomplete_download() {
        let (url, server) = serve(
            b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\npartial".to_vec(),
        );
        let client = Client::builder().no_proxy().build().unwrap();
        assert!(fetch_with_client(&url, &client).is_err());
        server.join().unwrap();
    }

    #[test]
    fn unsupported_scheme() {
        let url = Url::parse("file:///tmp/example.jar").unwrap();
        let client = Client::builder().no_proxy().build().unwrap();
        assert!(matches!(
            fetch_with_client(&url, &client),
            Err(DownloadError::UnsupportedScheme(_))
        ));
    }
}
