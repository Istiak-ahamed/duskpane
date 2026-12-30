//! Opt-in, rollback-safe GitHub Releases update checker (zero background telemetry).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate { current: String },
    UpdateAvailable { current: String, latest: String },
    Unavailable(String),
}

/// Parses a `vX.Y.Z` or `X.Y.Z` tag into a comparable tuple.
#[must_use]
pub fn parse_semver_tag(tag: &str) -> Option<(u32, u32, u32)> {
    let trimmed = tag.trim().trim_start_matches('v');
    let core = trimmed.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// Compares `latest_tag` against `current_version` cleanly.
#[must_use]
pub fn compare_versions(current: &str, latest_tag: &str) -> UpdateCheckResult {
    match (parse_semver_tag(current), parse_semver_tag(latest_tag)) {
        (Some(cur), Some(lat)) if lat > cur => UpdateCheckResult::UpdateAvailable {
            current: current.to_owned(),
            latest: latest_tag.trim_start_matches('v').to_owned(),
        },
        (Some(_), Some(_)) => UpdateCheckResult::UpToDate {
            current: current.to_owned(),
        },
        _ => UpdateCheckResult::Unavailable("invalid release version format".to_owned()),
    }
}

#[allow(unsafe_code)]
mod imp {
    use windows::core::w;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    };

    use super::{compare_versions, UpdateCheckResult};

    /// Queries the GitHub Releases API once via native WinHTTP (strictly opt-in).
    pub fn check_latest_release() -> UpdateCheckResult {
        let current = env!("CARGO_PKG_VERSION");
        match fetch_latest_tag_name() {
            Ok(tag) => compare_versions(current, &tag),
            Err(reason) => UpdateCheckResult::Unavailable(reason),
        }
    }

    fn fetch_latest_tag_name() -> Result<String, String> {
        let session = unsafe {
            WinHttpOpen(
                w!("Duskpane-Updater/0.3"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                windows::core::PCWSTR::null(),
                windows::core::PCWSTR::null(),
                0,
            )
        };
        if session.is_null() {
            return Err("WinHttpOpen failed".to_owned());
        }

        let result = (|| -> Result<String, String> {
            let connect = unsafe { WinHttpConnect(session, w!("api.github.com"), 443, 0) };
            if connect.is_null() {
                return Err("WinHttpConnect failed".to_owned());
            }

            let req = unsafe {
                WinHttpOpenRequest(
                    connect,
                    w!("GET"),
                    w!("/repos/Istiak-ahamed/duskpane/releases/latest"),
                    windows::core::PCWSTR::null(),
                    windows::core::PCWSTR::null(),
                    std::ptr::null(),
                    WINHTTP_FLAG_SECURE,
                )
            };
            if req.is_null() {
                let _ = unsafe { WinHttpCloseHandle(connect) };
                return Err("WinHttpOpenRequest failed".to_owned());
            }

            let body = (|| -> Result<String, String> {
                unsafe { WinHttpSendRequest(req, None, None, 0, 0, 0) }
                    .map_err(|_| "no release reachable yet".to_owned())?;
                unsafe { WinHttpReceiveResponse(req, std::ptr::null_mut()) }
                    .map_err(|_| "no response from GitHub".to_owned())?;

                let mut buf = Vec::new();
                loop {
                    let mut avail = 0u32;
                    if unsafe { WinHttpQueryDataAvailable(req, &mut avail) }.is_err() || avail == 0
                    {
                        break;
                    }
                    let chunk_len = (avail as usize).min(16 * 1024);
                    let mut chunk = vec![0u8; chunk_len];
                    let mut read = 0u32;
                    if unsafe {
                        WinHttpReadData(req, chunk.as_mut_ptr().cast(), chunk_len as u32, &mut read)
                    }
                    .is_err()
                        || read == 0
                    {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..read as usize]);
                    if buf.len() > 128 * 1024 {
                        break;
                    }
                }
                String::from_utf8(buf).map_err(|_| "invalid UTF-8 response".to_owned())
            })();

            let _ = unsafe { WinHttpCloseHandle(req) };
            let _ = unsafe { WinHttpCloseHandle(connect) };
            let json = body?;
            extract_tag_name(&json).ok_or_else(|| "no published releases yet".to_owned())
        })();

        let _ = unsafe { WinHttpCloseHandle(session) };
        result
    }

    fn extract_tag_name(json: &str) -> Option<String> {
        let marker = "\"tag_name\"";
        let pos = json.find(marker)?;
        let rest = &json[pos + marker.len()..];
        let colon = rest.find(':')?;
        let after = rest[colon + 1..].trim_start();
        let stripped = after.strip_prefix('"')?;
        let end = stripped.find('"')?;
        Some(stripped[..end].to_owned())
    }
}

pub use imp::check_latest_release;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_detects_newer_release() {
        assert_eq!(
            compare_versions("0.3.2", "v0.6.0"),
            UpdateCheckResult::UpdateAvailable {
                current: "0.3.2".to_owned(),
                latest: "0.6.0".to_owned()
            }
        );
        assert_eq!(
            compare_versions("0.3.2", "v0.3.2"),
            UpdateCheckResult::UpToDate {
                current: "0.3.2".to_owned()
            }
        );
        assert_eq!(
            compare_versions("0.8.3", "v0.2.0"),
            UpdateCheckResult::UpToDate {
                current: "0.8.3".to_owned()
            }
        );
    }
}
