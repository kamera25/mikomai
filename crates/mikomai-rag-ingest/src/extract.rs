//! Deterministic document text extractors for PDF, HTML, Markdown, and plain text.
//! Pure Rust implementation using `flate2` for PDF FlateDecode streams; zero
//! external binary dependencies (`pdftotext`, etc. are not required).

use crate::types::{ExtractedDocument, ExtractedSection, SourceFormat};
use flate2::read::ZlibDecoder;
use mikomai_core::error::{CoreError, CoreResult};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

pub fn extract_file(path: &Path) -> CoreResult<ExtractedDocument> {
    let ext = path.extension().and_then(|e| e.to_str()).ok_or_else(|| {
        CoreError::invalid_input(format!(
            "Unsupported file without extension: {}",
            path.display()
        ))
    })?;
    let format = SourceFormat::from_extension(ext).ok_or_else(|| {
        CoreError::invalid_input(format!(
            "Unsupported document format '.{ext}': {}",
            path.display()
        ))
    })?;
    let bytes = std::fs::read(path)
        .map_err(|e| CoreError::internal(format!("Failed to read {}: {e}", path.display())))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document")
        .to_owned();
    if format == SourceFormat::Pdf {
        return extract_pdf_document(&name, &bytes, Some(path));
    }
    extract_bytes(&name, &bytes, format)
}

pub fn extract_bytes(
    source_name: &str,
    bytes: &[u8],
    format: SourceFormat,
) -> CoreResult<ExtractedDocument> {
    if format == SourceFormat::Pdf {
        return extract_pdf_document(source_name, bytes, None);
    }
    let source_sha256 = sha256_hex(bytes);
    let (pages, text) = match format {
        SourceFormat::Pdf => unreachable!(),
        SourceFormat::Html => (1, extract_html_bytes(bytes)?),
        SourceFormat::Markdown | SourceFormat::PlainText => {
            let decoded = String::from_utf8(bytes.to_vec()).map_err(|e| {
                CoreError::internal(format!("{source_name}: invalid UTF-8 text ({e})"))
            })?;
            (1, normalize_text(&decoded))
        }
    };
    let title = infer_title(&text, source_name);
    Ok(ExtractedDocument {
        format,
        source_name: source_name.to_owned(),
        source_sha256,
        title,
        pages,
        text,
        sections: Vec::new(),
    })
}

fn extract_pdf_document(
    source_name: &str,
    bytes: &[u8],
    file_path: Option<&Path>,
) -> CoreResult<ExtractedDocument> {
    if !bytes.starts_with(b"%PDF-") && !bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
        return Err(CoreError::invalid_input(
            "Invalid PDF header (%PDF- not found)",
        ));
    }
    let source_sha256 = sha256_hex(bytes);

    #[cfg(target_os = "macos")]
    {
        if bytes.len() >= 4096 {
            if let Ok(doc) = extract_pdf_via_pdfkit(source_name, &source_sha256, bytes, file_path) {
                if !doc.text.trim().is_empty() {
                    return Ok(doc);
                }
            }
        }
    }

    let _ = file_path;
    let (pages, text) = extract_pdf_bytes(bytes)?;
    let title = infer_title(&text, source_name);
    Ok(ExtractedDocument {
        format: SourceFormat::Pdf,
        source_name: source_name.to_owned(),
        source_sha256,
        title,
        pages,
        text,
        sections: Vec::new(),
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn normalize_text(input: &str) -> String {
    input
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .lines()
        .map(|line| line.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn infer_title(text: &str, source_name: &str) -> String {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix('#') {
            let heading = heading.trim_start_matches('#').trim();
            if !heading.is_empty() && heading.chars().count() <= 120 {
                return heading.to_owned();
            }
        }
    }
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("---") && line.chars().count() <= 120)
        .map(str::to_owned)
        .unwrap_or_else(|| {
            Path::new(source_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Document")
                .to_owned()
        })
}

// ============================================================================
// HTML Extraction
// ============================================================================

pub fn extract_html_bytes(bytes: &[u8]) -> CoreResult<String> {
    let raw = String::from_utf8_lossy(bytes);
    Ok(extract_html(&raw))
}

pub fn extract_html(html: &str) -> String {
    let mut work = html.to_owned();
    // Strip non-content elements (script, style, noscript, svg, comments).
    let strip_blocks = [
        r"(?is)<!--.*?-->",
        r"(?is)<script\b[^>]*>.*?</script>",
        r"(?is)<style\b[^>]*>.*?</style>",
        r"(?is)<noscript\b[^>]*>.*?</noscript>",
        r"(?is)<svg\b[^>]*>.*?</svg>",
        r"(?is)<nav\b[^>]*>.*?</nav>",
        r"(?is)<footer\b[^>]*>.*?</footer>",
    ];
    for pattern in strip_blocks {
        if let Ok(re) = Regex::new(pattern) {
            work = re.replace_all(&work, " ").into_owned();
        }
    }

    // Preserve <pre> code blocks cleanly.
    if let Ok(re_pre) = Regex::new(r"(?is)<pre\b[^>]*>(.*?)</pre>") {
        let re_tag = Regex::new(r"(?is)<[^>]+>").unwrap();
        work = re_pre
            .replace_all(&work, |caps: &regex::Captures<'_>| {
                let inner = re_tag.replace_all(&caps[1], "");
                let decoded = decode_html_entities(&inner);
                format!("\n\n```text\n{}\n```\n\n", decoded.trim())
            })
            .into_owned();
    }

    // Convert headings h1..h6 to Markdown headings.
    for level in 1..=6 {
        let pat = format!(r"(?is)<h{level}\b[^>]*>(.*?)</h{level}>");
        if let Ok(re) = Regex::new(&pat) {
            let hashes = "#".repeat(level);
            work = re
                .replace_all(&work, |caps: &regex::Captures<'_>| {
                    let inner = strip_tags(&caps[1]);
                    format!("\n\n{hashes} {}\n\n", decode_html_entities(inner.trim()))
                })
                .into_owned();
        }
    }

    // Convert inline <code> tags to backticks outside fenced blocks.
    if let Ok(re_code) = Regex::new(r"(?is)<code\b[^>]*>(.*?)</code>") {
        work = re_code
            .replace_all(&work, |caps: &regex::Captures<'_>| {
                let inner = strip_tags(&caps[1]);
                let clean = inner.trim();
                if clean.contains('\n') || clean.is_empty() {
                    clean.to_owned()
                } else {
                    format!("`{clean}`")
                }
            })
            .into_owned();
    }

    // Convert table rows to pipe-delimited Markdown rows.
    if let Ok(re_tr) = Regex::new(r"(?is)<tr\b[^>]*>(.*?)</tr>") {
        let re_cell = Regex::new(r"(?is)<t[hd]\b[^>]*>(.*?)</t[hd]>").unwrap();
        work = re_tr
            .replace_all(&work, |caps: &regex::Captures<'_>| {
                let cells: Vec<String> = re_cell
                    .captures_iter(&caps[1])
                    .map(|c| {
                        decode_html_entities(&strip_tags(&c[1]))
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect();
                if cells.is_empty() {
                    String::new()
                } else {
                    format!("\n| {} |", cells.join(" | "))
                }
            })
            .into_owned();
    }

    // Convert list items and block separators.
    for (pat, rep) in [
        (r"(?is)<li\b[^>]*>", "\n- "),
        (r"(?is)<br\s*/?>", "\n"),
        (
            r"(?is)</?(?:p|div|section|article|main|header|table|thead|tbody|ul|ol|dl|dt|dd|blockquote)\b[^>]*>",
            "\n",
        ),
    ] {
        if let Ok(re) = Regex::new(pat) {
            work = re.replace_all(&work, rep).into_owned();
        }
    }

    let stripped = strip_tags(&work);
    let decoded = decode_html_entities(&stripped);

    // Collapse excessive blank lines while preserving fenced code blocks.
    let mut out = Vec::new();
    let mut blank_run = 0usize;
    let mut in_fence = false;
    for line in decoded.replace("\r\n", "\n").lines() {
        let trimmed = line.trim_end();
        if trimmed.trim_start().starts_with("```") {
            in_fence = !in_fence;
            blank_run = 0;
            out.push(trimmed.to_owned());
            continue;
        }
        if in_fence {
            out.push(trimmed.to_owned());
            continue;
        }
        let cleaned = trimmed.trim();
        if cleaned.is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                out.push(String::new());
            }
        } else {
            blank_run = 0;
            out.push(cleaned.to_owned());
        }
    }
    out.join("\n").trim().to_owned()
}

fn strip_tags(input: &str) -> String {
    let re = Regex::new(r"(?is)<[^>]+>").unwrap();
    re.replace_all(input, "").into_owned()
}

fn decode_html_entities(input: &str) -> String {
    let mut s = input
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    if let Ok(re_num) = Regex::new(r"&#(x?[0-9a-fA-F]+);") {
        s = re_num
            .replace_all(&s, |caps: &regex::Captures<'_>| {
                let raw = &caps[1];
                let code =
                    if let Some(hex) = raw.strip_prefix('x').or_else(|| raw.strip_prefix('X')) {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        raw.parse::<u32>().ok()
                    };
                code.and_then(char::from_u32)
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| caps[0].to_owned())
            })
            .into_owned();
    }
    s
}

// ============================================================================
// Pure-Rust PDF Extraction (FlateDecode + ToUnicode CMap + BT/ET operators)
// ============================================================================

pub fn extract_pdf_bytes(bytes: &[u8]) -> CoreResult<(usize, String)> {
    if !bytes.starts_with(b"%PDF-") && !bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
        // Fallback: reject clearly binary non-PDF files.
        return Err(CoreError::invalid_input(
            "Invalid PDF header (%PDF- not found)",
        ));
    }

    let page_count = count_pdf_pages(bytes);
    let streams = collect_pdf_streams(bytes);

    // First pass: collect ToUnicode CMaps across all decompressed streams.
    let mut cmap: HashMap<u32, char> = HashMap::new();
    let mut cmap_4byte: HashMap<u32, String> = HashMap::new();
    for stream in &streams {
        let content = String::from_utf8_lossy(stream);
        if content.contains("beginbfchar") || content.contains("beginbfrange") {
            parse_tounicode_cmap(&content, &mut cmap, &mut cmap_4byte);
        }
    }

    // Second pass: extract text blocks from content streams.
    let mut extracted_chunks = Vec::new();
    for stream in &streams {
        if stream_looks_like_text(stream) {
            let text = extract_text_from_pdf_stream(stream, &cmap, &cmap_4byte);
            let cleaned = normalize_pdf_text(&text);
            if !cleaned.is_empty() {
                extracted_chunks.push(cleaned);
            }
        }
    }

    // Handle uncompressed inline BT...ET blocks outside streams if none found.
    if extracted_chunks.is_empty() {
        let fallback = extract_text_from_pdf_stream(bytes, &cmap, &cmap_4byte);
        let cleaned = normalize_pdf_text(&fallback);
        if !cleaned.is_empty() {
            extracted_chunks.push(cleaned);
        }
    }

    // Final fallback: recover readable printable runs for very simple/unusual PDFs.
    if extracted_chunks.is_empty() {
        return Err(CoreError::internal("PDFからテキストを抽出できませんでした（スキャン画像PDFまたは非対応エンコーディングの可能性があります）"));
    }

    Ok((page_count.max(1), extracted_chunks.join("\n\n")))
}

fn count_pdf_pages(bytes: &[u8]) -> usize {
    let re_page = Regex::new(r"/Type\s*/Page\b").unwrap();
    let text = String::from_utf8_lossy(bytes);
    re_page.find_iter(&text).count()
}

fn collect_pdf_streams(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut results = Vec::new();
    let mut cursor = 0usize;
    while let Some(stream_pos) = find_subslice(&bytes[cursor..], b"stream") {
        let abs_stream_kw = cursor + stream_pos;
        // Skip false matches inside identifiers like "endstream".
        if abs_stream_kw > 0 {
            let prev = bytes[abs_stream_kw - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' {
                cursor = abs_stream_kw + 6;
                continue;
            }
        }
        let after_kw = abs_stream_kw + 6;
        let data_start = if bytes.get(after_kw..after_kw + 2) == Some(b"\r\n") {
            after_kw + 2
        } else if bytes.get(after_kw) == Some(&b'\n') || bytes.get(after_kw) == Some(&b'\r') {
            after_kw + 1
        } else {
            cursor = after_kw;
            continue;
        };
        let Some(end_rel) = find_subslice(&bytes[data_start..], b"endstream") else {
            break;
        };
        let mut data_end = data_start + end_rel;
        // Trim trailing EOL before `endstream`.
        if data_end >= data_start + 2 && &bytes[data_end - 2..data_end] == b"\r\n" {
            data_end -= 2;
        } else if data_end > data_start
            && (bytes[data_end - 1] == b'\n' || bytes[data_end - 1] == b'\r')
        {
            data_end -= 1;
        }
        let dict_start = abs_stream_kw.saturating_sub(1024);
        let dict_slice = &bytes[dict_start..abs_stream_kw];
        let dict_text = String::from_utf8_lossy(dict_slice);
        let is_flate = dict_text.contains("/FlateDecode") || dict_text.contains("/Fl ");
        let raw_data = &bytes[data_start..data_end];
        if is_flate {
            if let Ok(decompressed) = inflate_zlib(raw_data) {
                // Skip pure image XObjects to avoid decoding pixel bytes.
                if !dict_text.contains("/Subtype /Image") && !dict_text.contains("/Subtype/Image") {
                    results.push(decompressed);
                }
            }
        } else if !dict_text.contains("/Subtype /Image") && !dict_text.contains("/Subtype/Image") {
            results.push(raw_data.to_vec());
        }
        cursor = data_start + end_rel + 9;
    }
    results
}

fn inflate_zlib(data: &[u8]) -> CoreResult<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| CoreError::internal(e.to_string()))?;
    Ok(out)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn stream_looks_like_text(data: &[u8]) -> bool {
    find_subslice(data, b"BT").is_some()
        && (find_subslice(data, b"Tj").is_some()
            || find_subslice(data, b"TJ").is_some()
            || find_subslice(data, b"'\n").is_some()
            || find_subslice(data, b"'\r").is_some()
            || find_subslice(data, b")'").is_some())
}

fn parse_tounicode_cmap(
    cmap_text: &str,
    cmap: &mut HashMap<u32, char>,
    cmap_multi: &mut HashMap<u32, String>,
) {
    let re_bfchar = Regex::new(r"(?s)beginbfchar\s*(.*?)\s*endbfchar").unwrap();
    let re_hex = Regex::new(r"<([0-9a-fA-F]+)>").unwrap();
    for block in re_bfchar.captures_iter(cmap_text) {
        let tokens: Vec<&str> = re_hex
            .captures_iter(&block[1])
            .map(|c| c.get(1).unwrap().as_str())
            .collect();
        for pair in tokens.as_chunks::<2>().0 {
            if let Ok(code) = u32::from_str_radix(pair[0], 16) {
                let decoded = decode_utf16be_hex(pair[1]);
                let mut chars = decoded.chars();
                if let (Some(ch), None) = (chars.next(), chars.next()) {
                    cmap.insert(code, ch);
                } else if !decoded.is_empty() {
                    cmap_multi.insert(code, decoded);
                }
            }
        }
    }

    let re_bfrange = Regex::new(r"(?s)beginbfrange\s*(.*?)\s*endbfrange").unwrap();
    let re_range_line =
        Regex::new(r"<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]+)>\s*(?:<([0-9a-fA-F]+)>|\[([^\]]+)\])")
            .unwrap();
    for block in re_bfrange.captures_iter(cmap_text) {
        for cap in re_range_line.captures_iter(&block[1]) {
            let Ok(start) = u32::from_str_radix(&cap[1], 16) else {
                continue;
            };
            let Ok(end) = u32::from_str_radix(&cap[2], 16) else {
                continue;
            };
            if end < start || end - start > 4096 {
                continue;
            }
            if let Some(dst_match) = cap.get(3) {
                let Ok(mut dst) = u32::from_str_radix(dst_match.as_str(), 16) else {
                    continue;
                };
                for code in start..=end {
                    if let Some(ch) = char::from_u32(dst) {
                        cmap.insert(code, ch);
                    }
                    dst = dst.saturating_add(1);
                }
            } else if let Some(arr_match) = cap.get(4) {
                for (offset, hex_cap) in re_hex.captures_iter(arr_match.as_str()).enumerate() {
                    let code = start.saturating_add(offset as u32);
                    let decoded = decode_utf16be_hex(&hex_cap[1]);
                    let mut chars = decoded.chars();
                    if let (Some(ch), None) = (chars.next(), chars.next()) {
                        cmap.insert(code, ch);
                    } else if !decoded.is_empty() {
                        cmap_multi.insert(code, decoded);
                    }
                }
            }
        }
    }
}

fn decode_utf16be_hex(hex: &str) -> String {
    let bytes = hex_to_bytes(hex);
    if !bytes.len().is_multiple_of(2) {
        return bytes.iter().map(|&b| b as char).collect();
    }
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn hex_to_bytes(hex: &str) -> Vec<u8> {
    let clean: Vec<u8> = hex.bytes().filter(|b| b.is_ascii_hexdigit()).collect();
    let mut out = Vec::with_capacity(clean.len().div_ceil(2));
    for pair in clean.chunks(2) {
        let hi = hex_nibble(pair[0]);
        let lo = if pair.len() == 2 {
            hex_nibble(pair[1])
        } else {
            0
        };
        out.push((hi << 4) | lo);
    }
    out
}

fn hex_nibble(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        b'A'..=b'F' => b - b'A' + 10,
        _ => 0,
    }
}

fn extract_text_from_pdf_stream(
    stream: &[u8],
    cmap: &HashMap<u32, char>,
    cmap_multi: &HashMap<u32, String>,
) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    let mut in_text_obj = false;
    let mut current_tokens: Vec<PdfToken> = Vec::new();
    let mut pending_newline = false;

    while i < stream.len() {
        skip_ws_and_comments(stream, &mut i);
        if i >= stream.len() {
            break;
        }
        let b = stream[i];
        if b == b'(' {
            let raw = read_pdf_literal_string(stream, &mut i);
            current_tokens.push(PdfToken::Str(raw));
        } else if b == b'<' && stream.get(i + 1) != Some(&b'<') {
            let hex = read_pdf_hex_string(stream, &mut i);
            current_tokens.push(PdfToken::Hex(hex));
        } else if b == b'[' {
            let arr = read_pdf_array(stream, &mut i);
            current_tokens.push(PdfToken::Array(arr));
        } else if b == b'<' && stream.get(i + 1) == Some(&b'<') {
            // Skip inline dictionary
            i += 2;
        } else if b == b'>' && stream.get(i + 1) == Some(&b'>') {
            i += 2;
        } else if b == b'/' || b == b'+' || b == b'-' || b == b'.' || b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < stream.len() && !is_pdf_delim_or_ws(stream[i]) {
                i += 1;
            }
            if let Ok(num) = std::str::from_utf8(&stream[start..i]) {
                if let Ok(val) = num.parse::<f32>() {
                    current_tokens.push(PdfToken::Num(val));
                }
            }
        } else {
            // Read operator word
            let start = i;
            if b == b'\'' || b == b'"' {
                i += 1;
            } else {
                while i < stream.len() && !is_pdf_delim_or_ws(stream[i]) {
                    i += 1;
                }
                if i == start {
                    i += 1;
                    continue;
                }
            }
            let op = &stream[start..i];
            match op {
                b"BT" => {
                    in_text_obj = true;
                    current_tokens.clear();
                }
                b"ET" => {
                    if in_text_obj && !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    in_text_obj = false;
                    current_tokens.clear();
                }
                b"Tj" if in_text_obj => {
                    if pending_newline {
                        out.push('\n');
                        pending_newline = false;
                    }
                    for tok in current_tokens.drain(..) {
                        append_pdf_token(&tok, cmap, cmap_multi, &mut out);
                    }
                }
                b"TJ" if in_text_obj => {
                    if pending_newline {
                        out.push('\n');
                        pending_newline = false;
                    }
                    for tok in current_tokens.drain(..) {
                        if let PdfToken::Array(items) = tok {
                            for item in items {
                                match item {
                                    PdfToken::Num(adj) if adj < -120.0 => {
                                        if !out.ends_with(' ') && !out.ends_with('\n') {
                                            out.push(' ');
                                        }
                                    }
                                    other => append_pdf_token(&other, cmap, cmap_multi, &mut out),
                                }
                            }
                        } else {
                            append_pdf_token(&tok, cmap, cmap_multi, &mut out);
                        }
                    }
                }
                b"'" | b"\"" if in_text_obj => {
                    out.push('\n');
                    pending_newline = false;
                    for tok in current_tokens.drain(..) {
                        append_pdf_token(&tok, cmap, cmap_multi, &mut out);
                    }
                }
                b"T*" if in_text_obj => {
                    pending_newline = true;
                    current_tokens.clear();
                }
                b"Td" | b"TD" | b"Tm" if in_text_obj => {
                    // Check vertical displacement if available.
                    if op == b"Td" || op == b"TD" {
                        if let Some(PdfToken::Num(ty)) = current_tokens.last() {
                            if ty.abs() > 2.0 {
                                pending_newline = true;
                            } else if !out.ends_with(' ') && !out.ends_with('\n') && !out.is_empty()
                            {
                                out.push(' ');
                            }
                        }
                    } else if op == b"Tm" {
                        pending_newline = true;
                    }
                    current_tokens.clear();
                }
                _ => {
                    current_tokens.clear();
                }
            }
        }
    }
    out
}

#[derive(Debug)]
enum PdfToken {
    Str(Vec<u8>),
    Hex(Vec<u8>),
    Num(f32),
    Array(Vec<PdfToken>),
}

fn append_pdf_token(
    tok: &PdfToken,
    cmap: &HashMap<u32, char>,
    cmap_multi: &HashMap<u32, String>,
    out: &mut String,
) {
    match tok {
        PdfToken::Str(bytes) => {
            if !cmap.is_empty() && bytes.len() >= 2 && bytes.len() % 2 == 0 {
                let mut mapped = String::new();
                let mut hits = 0usize;
                for pair in bytes.as_chunks::<2>().0 {
                    let code = u16::from_be_bytes([pair[0], pair[1]]) as u32;
                    if let Some(s) = cmap_multi.get(&code) {
                        mapped.push_str(s);
                        hits += 1;
                    } else if let Some(&ch) = cmap.get(&code) {
                        mapped.push(ch);
                        hits += 1;
                    }
                }
                if hits * 2 >= bytes.len() / 2 && !mapped.is_empty() {
                    out.push_str(&mapped);
                    return;
                }
            }
            if bytes.starts_with(&[0xfe, 0xff]) && bytes.len() >= 4 {
                let units: Vec<u16> = bytes[2..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                out.push_str(&String::from_utf16_lossy(&units));
            } else {
                for &byte in bytes {
                    if let Some(&ch) = cmap.get(&(byte as u32)) {
                        out.push(ch);
                    } else if (0x20..=0x7e).contains(&byte)
                        || byte == b'\n'
                        || byte == b'\t'
                        || byte >= 0xa0
                    {
                        out.push(byte as char);
                    }
                }
            }
        }
        PdfToken::Hex(bytes) => {
            if !cmap.is_empty() && bytes.len() >= 2 && bytes.len() % 2 == 0 {
                for pair in bytes.as_chunks::<2>().0 {
                    let code = u16::from_be_bytes([pair[0], pair[1]]) as u32;
                    if let Some(s) = cmap_multi.get(&code) {
                        out.push_str(s);
                    } else if let Some(&ch) = cmap.get(&code) {
                        out.push(ch);
                    } else if (0x20..=0x7e).contains(&(code as u8)) && pair[0] == 0 {
                        out.push(pair[1] as char);
                    }
                }
            } else if bytes.starts_with(&[0xfe, 0xff]) && bytes.len() >= 4 {
                let units: Vec<u16> = bytes[2..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                out.push_str(&String::from_utf16_lossy(&units));
            } else {
                for &byte in bytes {
                    if let Some(&ch) = cmap.get(&(byte as u32)) {
                        out.push(ch);
                    } else if (0x20..=0x7e).contains(&byte) || byte == b'\n' || byte == b'\t' {
                        out.push(byte as char);
                    }
                }
            }
        }
        PdfToken::Num(_) | PdfToken::Array(_) => {}
    }
}

fn is_pdf_delim_or_ws(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t'
            | b'\r'
            | b'\n'
            | 0x0c
            | 0x00
            | b'('
            | b')'
            | b'<'
            | b'>'
            | b'['
            | b']'
            | b'{'
            | b'}'
            | b'/'
            | b'%'
    )
}

fn skip_ws_and_comments(stream: &[u8], i: &mut usize) {
    while *i < stream.len() {
        let b = stream[*i];
        if matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x00) {
            *i += 1;
        } else if b == b'%' {
            while *i < stream.len() && stream[*i] != b'\n' && stream[*i] != b'\r' {
                *i += 1;
            }
        } else {
            break;
        }
    }
}

fn read_pdf_literal_string(stream: &[u8], i: &mut usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut depth = 1usize;
    *i += 1; // skip opening '('
    while *i < stream.len() && depth > 0 {
        let b = stream[*i];
        *i += 1;
        match b {
            b'\\' if *i < stream.len() => {
                let next = stream[*i];
                *i += 1;
                match next {
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'b' => out.push(0x08),
                    b'f' => out.push(0x0c),
                    b'(' => out.push(b'('),
                    b')' => out.push(b')'),
                    b'\\' => out.push(b'\\'),
                    b'\n' => {}
                    b'\r' => {
                        if stream.get(*i) == Some(&b'\n') {
                            *i += 1;
                        }
                    }
                    b'0'..=b'7' => {
                        let mut oct = (next - b'0') as u16;
                        for _ in 0..2 {
                            if let Some(&d) = stream.get(*i) {
                                if (b'0'..=b'7').contains(&d) {
                                    oct = oct * 8 + (d - b'0') as u16;
                                    *i += 1;
                                    continue;
                                }
                            }
                            break;
                        }
                        out.push((oct & 0xff) as u8);
                    }
                    other => out.push(other),
                }
            }
            b'(' => {
                depth += 1;
                out.push(b'(');
            }
            b')' => {
                depth -= 1;
                if depth > 0 {
                    out.push(b')');
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn read_pdf_hex_string(stream: &[u8], i: &mut usize) -> Vec<u8> {
    *i += 1; // skip '<'
    let start = *i;
    while *i < stream.len() && stream[*i] != b'>' {
        *i += 1;
    }
    let hex = String::from_utf8_lossy(&stream[start..*i]).into_owned();
    if *i < stream.len() {
        *i += 1;
    }
    hex_to_bytes(&hex)
}

fn read_pdf_array(stream: &[u8], i: &mut usize) -> Vec<PdfToken> {
    let mut items = Vec::new();
    *i += 1; // skip '['
    while *i < stream.len() {
        skip_ws_and_comments(stream, i);
        if *i >= stream.len() {
            break;
        }
        match stream[*i] {
            b']' => {
                *i += 1;
                break;
            }
            b'(' => items.push(PdfToken::Str(read_pdf_literal_string(stream, i))),
            b'<' if stream.get(*i + 1) != Some(&b'<') => {
                items.push(PdfToken::Hex(read_pdf_hex_string(stream, i)));
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                let start = *i;
                *i += 1;
                while *i < stream.len() && !is_pdf_delim_or_ws(stream[*i]) {
                    *i += 1;
                }
                if let Ok(s) = std::str::from_utf8(&stream[start..*i]) {
                    if let Ok(v) = s.parse::<f32>() {
                        items.push(PdfToken::Num(v));
                    }
                }
            }
            _ => {
                *i += 1;
            }
        }
    }
    items
}

fn normalize_pdf_text(text: &str) -> String {
    text.lines()
        .map(|l| normalize_cjk_spacing(l.trim()))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Remove PDF kerning-induced single spaces between Japanese (CJK) characters
/// while preserving ASCII command syntax spaces (e.g. `ip route default gateway`).
pub fn normalize_cjk_spacing(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() < 3 {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == ' ' && i > 0 && i + 1 < chars.len() {
            let prev = chars[i - 1];
            let next = chars[i + 1];
            let prev_cjk = is_cjk_or_jp_punct(prev);
            let next_cjk = is_cjk_or_jp_punct(next);
            if prev_cjk && next_cjk {
                i += 1;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn is_cjk_or_jp_punct(c: char) -> bool {
    matches!(
        c,
        '\u{3000}'..='\u{303f}' // CJK symbols and punctuation
            | '\u{3040}'..='\u{309f}' // Hiragana
            | '\u{30a0}'..='\u{30ff}' // Katakana
            | '\u{3400}'..='\u{4dbf}' // CJK Extension A
            | '\u{4e00}'..='\u{9fff}' // CJK Unified Ideographs
            | '\u{ff01}'..='\u{ff60}' // Fullwidth forms
            | '\u{ff65}'..='\u{ff9f}' // Halfwidth Katakana
    )
}

#[cfg(target_os = "macos")]
#[derive(serde::Deserialize)]
struct PdfKitPayload {
    pages: usize,
    title: String,
    text: String,
    sections: Vec<ExtractedSection>,
}

#[cfg(target_os = "macos")]
fn extract_pdf_via_pdfkit(
    source_name: &str,
    source_sha256: &str,
    bytes: &[u8],
    existing_path: Option<&Path>,
) -> CoreResult<ExtractedDocument> {
    use std::process::Command;

    let temp_pdf = if existing_path.is_none() {
        let p = std::env::temp_dir().join(format!(
            "mikomai-pdfkit-{}-{}.pdf",
            std::process::id(),
            &source_sha256[..source_sha256.len().min(12)]
        ));
        std::fs::write(&p, bytes).map_err(|e| CoreError::internal(e.to_string()))?;
        Some(p)
    } else {
        None
    };
    let target_pdf = existing_path
        .map(Path::to_path_buf)
        .or_else(|| temp_pdf.clone())
        .ok_or_else(|| CoreError::invalid_input("missing PDF path"))?;

    let out_json = std::env::temp_dir().join(format!(
        "mikomai-pdfkit-out-{}-{}.json",
        std::process::id(),
        &source_sha256[..source_sha256.len().min(12)]
    ));

    let swift_script = r#"
import Foundation
import PDFKit

struct SectionOut: Codable {
    let title: String
    let start_page: Int
    let end_page: Int
    let text: String
}
struct DocOut: Codable {
    let pages: Int
    let title: String
    let text: String
    let sections: [SectionOut]
}

let args = CommandLine.arguments
guard args.count >= 3 else { exit(2) }
let pdfUrl = URL(fileURLWithPath: args[1])
let outUrl = URL(fileURLWithPath: args[2])

guard let doc = PDFDocument(url: pdfUrl), !doc.isLocked else { exit(3) }
let pageCount = doc.pageCount
var pageTexts: [String] = []
pageTexts.reserveCapacity(pageCount)
for i in 0..<pageCount {
    pageTexts.append(doc.page(at: i)?.string ?? "")
}

var rawChapters: [(String, Int)] = []
if let root = doc.outlineRoot {
    for i in 0..<root.numberOfChildren {
        if let child = root.child(at: i) {
            let childLabel = (child.label ?? "")
                .replacingOccurrences(of: "\r\n", with: " ")
                .replacingOccurrences(of: "\n", with: " ")
                .trimmingCharacters(in: .whitespacesAndNewlines)
            if child.numberOfChildren >= 2 {
                for j in 0..<child.numberOfChildren {
                    if let sub = child.child(at: j),
                       let page = sub.destination?.page {
                        let idx = doc.index(for: page)
                        let subLabel = (sub.label ?? "")
                            .replacingOccurrences(of: "\r\n", with: " ")
                            .replacingOccurrences(of: "\n", with: " ")
                            .trimmingCharacters(in: .whitespacesAndNewlines)
                        if !subLabel.isEmpty && idx >= 0 && idx < pageCount {
                            rawChapters.append((subLabel, idx))
                        }
                    }
                }
            } else if let page = child.destination?.page {
                let idx = doc.index(for: page)
                if !childLabel.isEmpty && idx >= 0 && idx < pageCount {
                    rawChapters.append((childLabel, idx))
                }
            }
        }
    }
}

var sections: [SectionOut] = []
if rawChapters.count >= 3 {
    for i in 0..<rawChapters.count {
        let (title, startIdx) = rawChapters[i]
        let nextStart = (i + 1 < rawChapters.count) ? rawChapters[i + 1].1 : pageCount
        let endIdx = max(startIdx, min(pageCount - 1, nextStart > startIdx ? nextStart - 1 : startIdx))
        let body = pageTexts[startIdx...endIdx].joined(separator: "\n")
        sections.append(SectionOut(
            title: title,
            start_page: startIdx + 1,
            end_page: endIdx + 1,
            text: body
        ))
    }
}

let attrTitle = (doc.documentAttributes?[PDFDocumentAttribute.titleAttribute] as? String ?? "")
    .trimmingCharacters(in: .whitespacesAndNewlines)
let payload = DocOut(
    pages: max(1, pageCount),
    title: attrTitle,
    text: pageTexts.joined(separator: "\n\n"),
    sections: sections
)
let data = try JSONEncoder().encode(payload)
try data.write(to: outUrl)
"#;

    let status = Command::new("swift")
        .arg("-e")
        .arg(swift_script)
        .arg(&target_pdf)
        .arg(&out_json)
        .output()
        .map_err(|e| {
            CoreError::internal(format!("Failed to launch swift PDFKit extractor: {e}"))
        })?;

    if let Some(tmp) = temp_pdf {
        let _ = std::fs::remove_file(tmp);
    }

    if !status.status.success() {
        let _ = std::fs::remove_file(&out_json);
        return Err(CoreError::internal(format!(
            "PDFKit extractor exited with {}: {}",
            status.status,
            String::from_utf8_lossy(&status.stderr)
        )));
    }

    let raw_json =
        std::fs::read_to_string(&out_json).map_err(|e| CoreError::internal(e.to_string()))?;
    let _ = std::fs::remove_file(&out_json);

    let parsed: PdfKitPayload =
        serde_json::from_str(&raw_json).map_err(|e| CoreError::internal(e.to_string()))?;
    let normalized_text = normalize_pdf_text(&parsed.text);
    let normalized_sections: Vec<ExtractedSection> = parsed
        .sections
        .into_iter()
        .map(|s| ExtractedSection {
            title: normalize_cjk_spacing(s.title.trim()),
            start_page: s.start_page,
            end_page: s.end_page,
            text: normalize_pdf_text(&s.text),
        })
        .collect();
    let title = if !parsed.title.is_empty() {
        normalize_cjk_spacing(&parsed.title)
    } else {
        infer_title(&normalized_text, source_name)
    };

    Ok(ExtractedDocument {
        format: SourceFormat::Pdf,
        source_name: source_name.to_owned(),
        source_sha256: source_sha256.to_owned(),
        title,
        pages: parsed.pages.max(1),
        text: normalized_text,
        sections: normalized_sections,
    })
}
