/// Resolves a relative URI against a base URL.
pub fn resolve_url(base_url: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        uri.to_string()
    } else if uri.starts_with('/') {
        if let Some(pos) = base_url.find("://") {
            let after_scheme = &base_url[pos + 3..];
            let origin = match after_scheme.find('/') {
                Some(slash_pos) => &base_url[..pos + 3 + slash_pos],
                None => base_url,
            };
            format!("{origin}{uri}")
        } else {
            uri.to_string()
        }
    } else {
        let dir = match base_url.rfind('/') {
            Some(pos) => &base_url[..=pos],
            None => base_url,
        };
        format!("{dir}{uri}")
    }
}

/// Percent-encodes a URI for safe inclusion in a carry query parameter.
pub fn url_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Returns whether a playlist URI names another HLS playlist rather than a media segment.
fn is_playlist_uri(uri: &str) -> bool {
    let path = uri.split('?').next().unwrap_or(uri);
    path.to_ascii_lowercase().ends_with(".m3u8")
}

/// Returns the Vesper API route that carries one URI of a playlist.
fn carry_route(base_url: &str, uri: &str) -> String {
    let full_url = resolve_url(base_url, uri);
    if is_playlist_uri(uri) {
        format!("/api/v1/carry/playlist?url={}", url_encode(&full_url))
    } else {
        format!("/api/v1/carry/segment?url={}", url_encode(&full_url))
    }
}

/// Returns the content type a relayed media file may be served as, rejecting active document types.
///
/// Preserves ADR 0002's security boundary: upstream HTML, SVG, or script responses are never
/// relayed under Vesper's local origin.
pub fn relay_media_type(upstream: &str) -> Option<String> {
    let kind = upstream
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let (family, subtype) = kind.split_once('/')?;
    if subtype.is_empty()
        || !kind
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'+' | b'.'))
    {
        return None;
    }
    match family {
        "video" | "audio" => Some(kind),
        "application" if subtype == "octet-stream" || subtype == "vnd.apple.mpegurl" => Some(kind),
        _ => None,
    }
}

/// Returns the content type of a carried media chunk.
pub fn segment_content_type(url: &str) -> &'static str {
    let path = url.split('?').next().unwrap_or(url);
    if path.to_ascii_lowercase().ends_with(".ts") {
        "video/MP2T"
    } else {
        "application/octet-stream"
    }
}

/// Rewrites an HLS `.m3u8` playlist so segment and sub-playlist URIs route through Vesper's local carry API.
pub fn rewrite_playlist(playlist: &str, base_url: &str) -> String {
    let mut rewritten = String::new();

    for line in playlist.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            rewritten.push('\n');
            continue;
        }

        if trimmed.starts_with('#') {
            if let Some((prefix, rest)) = trimmed.split_once("URI=\"") {
                rewritten.push_str(prefix);
                rewritten.push_str("URI=\"");
                if let Some(quote_idx) = rest.find('"') {
                    let uri = &rest[..quote_idx];
                    rewritten.push_str(&carry_route(base_url, uri));
                    rewritten.push_str(&rest[quote_idx..]);
                } else {
                    rewritten.push_str(rest);
                }
            } else {
                rewritten.push_str(trimmed);
            }
            rewritten.push('\n');
        } else {
            rewritten.push_str(&carry_route(base_url, trimmed));
            rewritten.push('\n');
        }
    }

    rewritten
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_media_type_blocks_html_and_svg_and_allows_video() {
        assert_eq!(
            relay_media_type("video/mp4; codecs=avc1"),
            Some("video/mp4".to_string())
        );
        assert_eq!(relay_media_type("text/html; charset=utf-8"), None);
        assert_eq!(relay_media_type("image/svg+xml"), None);
        assert_eq!(relay_media_type("application/javascript"), None);
    }

    #[test]
    fn rewrite_playlist_routes_subplaylists_and_segments_to_v1_carry() {
        let playlist = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\nvariant.m3u8\nseg01.ts\n";
        let out = rewrite_playlist(playlist, "https://cdn.example.com/hls/master.m3u8");
        assert!(out.contains("/api/v1/carry/segment?url=https%3A%2F%2Fcdn.example.com%2Fhls%2Finit.mp4"));
        assert!(out.contains("/api/v1/carry/playlist?url=https%3A%2F%2Fcdn.example.com%2Fhls%2Fvariant.m3u8"));
        assert!(out.contains("/api/v1/carry/segment?url=https%3A%2F%2Fcdn.example.com%2Fhls%2Fseg01.ts"));
    }
}
