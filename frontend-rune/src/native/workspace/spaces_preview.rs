//! FilePreview and repositoryFile.ts. The renderer accepts only inline raster
//! bytes from the current local review and never opens a URL or file.
use super::{Preview, Value, val};
use base64::prelude::*;
use rune::{ImageCache, ImageLimits, RasterFormat};

pub fn language(path: &str) -> &'static str {
    let name = path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name.starts_with("dockerfile.") {
        return "Dockerfile";
    }
    match name.rsplit('.').next().unwrap_or_default() {
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "sh" | "bash" | "zsh" => "Shell",
        "yaml" | "yml" => "YAML",
        "json" | "jsonc" => "JSON",
        "go" => "Go",
        "rs" => "Rust",
        "css" => "CSS",
        "html" => "HTML",
        "xml" | "svg" => "XML",
        "sql" => "SQL",
        "ini" | "gitignore" => "INI",
        "md" | "markdown" => "Markdown",
        "dockerfile" => "Dockerfile",
        _ => "Plain text",
    }
}

pub fn size_label(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let tenth = (u128::from(n) * 10 + 512) / 1024;
    let digits = (tenth / 10).to_string();
    let mut kb = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            kb.push(',');
        }
        kb.push(c);
    }
    if tenth % 10 != 0 {
        kb.push_str(&format!(".{}", tenth % 10));
    }
    format!("{kb} KB")
}

const MAX_BYTES: usize = 5 << 20;
const LIMITS: ImageLimits = ImageLimits::new()
    .with_max_side(8192)
    .with_max_pixels(12 * 1024 * 1024)
    .with_max_alloc(64 << 20)
    .with_max_encoded_bytes(MAX_BYTES as u64)
    .with_stream_animations_over(8 << 20);

fn raster(value: &Value) -> Option<Vec<u8>> {
    let (mime, payload) = val(value, "image").split_once(";base64,")?;
    let format = match mime {
        "data:image/png" => RasterFormat::Png,
        "data:image/jpeg" => RasterFormat::Jpeg,
        "data:image/gif" => RasterFormat::Gif,
        "data:image/webp" => RasterFormat::Webp,
        _ => return None,
    };
    if payload.len() > MAX_BYTES.div_ceil(3) * 4 {
        return None;
    }
    let bytes = BASE64_STANDARD.decode(payload).ok()?;
    if bytes.len() > MAX_BYTES || value["size"].as_u64()? != bytes.len() as u64 {
        return None;
    }
    let (_, actual) = rune::probe_raster_with_format(&bytes, LIMITS).ok()?;
    (actual == format).then_some(bytes)
}

impl Preview {
    pub(super) fn load_image(
        &mut self,
        cache: Option<&ImageCache>,
        address: &str,
        path: &str,
        v: &Value,
    ) {
        *self = Self::default();
        if address.is_empty()
            || address.contains('/')
            || val(v, "address") != address
            || val(v, "file") != path
            || path.len() > 4096
            || path.contains(['\\', ':', '\0'])
            || path
                .split('/')
                .any(|p| matches!(p, "" | "." | "..") || p.eq_ignore_ascii_case(".git"))
        {
            self.notice = "File changed. Refresh Files.".into();
            return;
        }
        self.size = v["size"].as_u64();
        if let Some(cache) = cache
            && let Some(bytes) = raster(v)
        {
            self.image = Some(cache.load_with_limits(bytes, LIMITS));
        } else {
            self.notice = "Unable to decode this image.".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn raster_preview_rejects_mismatched_metadata_sources_and_oversize() {
        let png = rune::encode_png_rgba8(2, 1, &[120, 20, 20, 255, 0, 0, 0, 0]).unwrap();
        let data = json!({"file":"x.png","address":"t1","size":png.len(),
            "image":format!("data:image/png;base64,{}", BASE64_STANDARD.encode(&png))});
        let cache = ImageCache::new(Arc::new(|| {}));
        let mut v = Preview::default();
        v.load_image(Some(&cache), "t1", "x.png", &data);
        assert_eq!(v.image.as_ref().unwrap().wait().unwrap(), [2, 1]);
        for (addr, path) in [
            ("t2", "x.png"),
            ("t1", "y.png"),
            ("host/t1", "x.png"),
            ("t1", "../a.png"),
            ("t1", ".git/config"),
        ] {
            let mut d = data.clone();
            if addr.contains('/') {
                d["address"] = addr.into();
            }
            if path.contains('/') {
                d["file"] = path.into();
            }
            v.load_image(Some(&cache), addr, path, &d);
            assert!(v.image.is_none() && v.notice.contains("changed"));
        }
        for image in [
            "https://example.invalid/no.png".to_owned(),
            "file:///unused".to_owned(),
            "data:image/svg+xml;base64,PHN2Zy8+".to_owned(),
            "data:image/png;base64,bm90LWFuLWltYWdl".to_owned(),
            format!("data:image/jpeg;base64,{}", BASE64_STANDARD.encode(&png)),
            format!(
                "data:image/png;base64,{}",
                "A".repeat(MAX_BYTES.div_ceil(3) * 4 + 4)
            ),
        ] {
            let mut d = data.clone();
            d["image"] = image.into();
            v.load_image(Some(&cache), "t1", "x.png", &d);
            assert!(v.image.is_none() && v.notice.contains("decode"));
        }
        let mut d = data;
        d["size"] = 1.into();
        assert!(raster(&d).is_none());
    }

    #[test]
    fn file_language_status_and_wrapping_follow_electron() {
        for (name, language_label, wrap) in [
            ("src/index.CTS", "TypeScript", false),
            ("Dockerfile.prod", "Dockerfile", false),
            (".gitignore", "INI", false),
            ("diagram.svg", "XML", false),
            ("notes.MARKDOWN", "Markdown", true),
            ("LICENSE", "Plain text", true),
        ] {
            let mut v = Preview::default();
            v.load(
                super::super::View::Files,
                name,
                &json!({"text":"hello"}),
                false,
            );
            assert_eq!(language(name), language_label);
            assert_eq!(v.wrap, wrap);
        }
        for (size, label) in [
            (0, "0 B"),
            (1023, "1023 B"),
            (1024, "1 KB"),
            (1536, "1.5 KB"),
            (5 << 20, "5,120 KB"),
        ] {
            assert_eq!(size_label(size), label);
        }
    }
}
