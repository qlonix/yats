use std::collections::HashSet;
use std::thread;
use std::time::Duration;

pub fn parse_version(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

pub fn fetch_latest() -> Option<(String, String)> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        html_url: String,
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let body = agent
        .get("https://api.github.com/repos/qlonix/yats/releases/latest")
        .header(
            "User-Agent",
            concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    let release: Release = serde_json::from_str(&body).ok()?;
    let version = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    Some((version.to_owned(), release.html_url))
}

pub fn spawn_checker(
    enabled: impl Fn() -> bool + Send + 'static,
    on_update: impl Fn(String, String, Option<String>) + Send + 'static,
) {
    let mut seen_versions = HashSet::new();
    thread::spawn(move || loop {
        if enabled() {
            if let Some((version, url)) = fetch_latest() {
                if is_newer(&version, env!("CARGO_PKG_VERSION")) && enabled() {
                    let notification_body = seen_versions
                        .insert(parse_version(&version))
                        .then(|| format!("A new version of YATS (v{version}) is available."));
                    on_update(version, url, notification_body);
                }
            }
        }
        thread::sleep(Duration::from_secs(24 * 60 * 60));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_with_optional_prefix_and_patch() {
        assert_eq!(parse_version("v1.4.4"), Some((1, 4, 4)));
        assert_eq!(parse_version("1.4.3"), Some((1, 4, 3)));
        assert_eq!(parse_version("1.4"), Some((1, 4, 0)));
    }

    #[test]
    fn rejects_invalid_versions() {
        for version in ["garbage", "v1", "1.4.", "1.4.4.0"] {
            assert_eq!(parse_version(version), None);
        }
    }

    #[test]
    fn compares_valid_versions_numerically() {
        assert!(is_newer("v1.4.4", "1.4.3"));
        assert!(is_newer("1.10", "1.9.9"));
        assert!(!is_newer("v1.4.4", "1.4.4"));
        assert!(!is_newer("1.4", "1.4.0"));
        assert!(!is_newer("1.4.3", "1.4.4"));
        assert!(!is_newer("garbage", "1.4.3"));
        assert!(!is_newer("v1.4.4", "garbage"));
    }
}
