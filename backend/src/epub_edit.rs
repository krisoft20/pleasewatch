// Chapter level editing of epub files.
//
// The zip is spliced by hand: every entry that is not edited keeps its local
// header, data and central directory record byte for byte, only offsets move.
// Chapters are never parsed into a tree. Paragraphs are located by byte range
// and only the inner content of a changed paragraph is replaced.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};

const LOCAL_SIG: u32 = 0x0403_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const EOCD_SIG: u32 = 0x0605_4b50;
const DESCRIPTOR_SIG: u32 = 0x0807_4b50;
const MIMETYPE: &[u8] = b"application/epub+zip";

const BLOCKS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "dt",
    "dd",
    "blockquote",
    "div",
    "pre",
    "figcaption",
    "caption",
    "td",
    "th",
    "address",
];
const OPAQUE: &[&str] = &[
    "svg", "math", "object", "video", "audio", "iframe", "script", "style", "ruby", "table",
    "select", "textarea",
];
const VOID: &[&str] = &["br", "img", "hr", "wbr", "input", "source", "col", "area"];
const RICH_TAGS: &[&str] = &["em", "i", "strong", "b", "code"];
const XML_WS: [char; 4] = [' ', '\t', '\n', '\r'];
/// Blocks an <hr/> may sit in front of. A list item, for one, can't have one beside it.
const BREAK_OK: &[&str] = &[
    "p",
    "div",
    "pre",
    "blockquote",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
];
const BREAK_MD: &str = "* * *";

// ---------------------------------------------------------------- zip

struct ZipEntry {
    name: String,
    cd_start: usize,
    cd_end: usize,
    local_off: usize,
    local_len: usize,
    local_extra_len: usize,
    flags: u16,
    method: u16,
}

struct ZipLayout {
    entries: Vec<ZipEntry>,
    eocd: usize,
}

fn u16_at(b: &[u8], i: usize) -> Result<u16, String> {
    b.get(i..i + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| "zip truncated".to_string())
}

fn u32_at(b: &[u8], i: usize) -> Result<u32, String> {
    b.get(i..i + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "zip truncated".to_string())
}

fn put_u16(b: &mut [u8], i: usize, v: u16) {
    b[i..i + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(b: &mut [u8], i: usize, v: u32) {
    b[i..i + 4].copy_from_slice(&v.to_le_bytes());
}

fn zip_layout(b: &[u8]) -> Result<ZipLayout, String> {
    if b.len() < 22 {
        return Err("not a zip".into());
    }
    let floor = b.len().saturating_sub(22 + 65535);
    let mut eocd = None;
    let mut i = b.len() - 22;
    loop {
        if u32_at(b, i)? == EOCD_SIG {
            eocd = Some(i);
            break;
        }
        if i == floor {
            break;
        }
        i -= 1;
    }
    let eocd = eocd.ok_or("zip end record missing")?;
    let total = u16_at(b, eocd + 10)? as usize;
    let cd_size = u32_at(b, eocd + 12)?;
    let cd_off = u32_at(b, eocd + 16)?;
    if total == 0xffff || cd_size == u32::MAX || cd_off == u32::MAX {
        return Err("zip64 books can't be edited".into());
    }
    if u16_at(b, eocd + 4)? != 0 || u16_at(b, eocd + 6)? != 0 {
        return Err("multi-disk zip".into());
    }

    let mut entries = Vec::with_capacity(total);
    let mut p = cd_off as usize;
    for _ in 0..total {
        if u32_at(b, p)? != CENTRAL_SIG {
            return Err("bad central directory".into());
        }
        let flags = u16_at(b, p + 8)?;
        let method = u16_at(b, p + 10)?;
        let csize = u32_at(b, p + 20)? as usize;
        let n = u16_at(b, p + 28)? as usize;
        let e = u16_at(b, p + 30)? as usize;
        let c = u16_at(b, p + 32)? as usize;
        let local_off = u32_at(b, p + 42)? as usize;
        let name_bytes = b.get(p + 46..p + 46 + n).ok_or("zip truncated")?;
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        let cd_end = p + 46 + n + e + c;
        if csize == u32::MAX as usize || local_off == u32::MAX as usize {
            return Err("zip64 books can't be edited".into());
        }

        if u32_at(b, local_off)? != LOCAL_SIG {
            return Err(format!("bad local header for {name}"));
        }
        let ln = u16_at(b, local_off + 26)? as usize;
        let le = u16_at(b, local_off + 28)? as usize;
        let mut local_len = 30 + ln + le + csize;
        if flags & 0x08 != 0 {
            let d = local_off + local_len;
            local_len += if u32_at(b, d)? == DESCRIPTOR_SIG {
                16
            } else {
                12
            };
        }
        if local_off + local_len > b.len() {
            return Err(format!("entry {name} runs past the end"));
        }
        entries.push(ZipEntry {
            name,
            cd_start: p,
            cd_end,
            local_off,
            local_len,
            local_extra_len: le,
            flags,
            method,
        });
        p = cd_end;
    }
    Ok(ZipLayout { entries, eocd })
}

fn deflate(data: &[u8]) -> Result<(u32, Vec<u8>), String> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    w.start_file("x", opts).map_err(|e| e.to_string())?;
    w.write_all(data).map_err(|e| e.to_string())?;
    let cur = w.finish().map_err(|e| e.to_string())?;
    let mut a = zip::ZipArchive::new(cur).map_err(|e| e.to_string())?;
    let mut f = a.by_index_raw(0).map_err(|e| e.to_string())?;
    let crc = f.crc32();
    let mut out = Vec::new();
    f.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok((crc, out))
}

fn crc_of(data: &[u8]) -> Result<u32, String> {
    deflate(data).map(|(crc, _)| crc)
}

/// Rebuild the zip with some entries replaced. Everything else is copied as is.
/// The mimetype entry is moved first and rewritten stored if it isn't already.
pub fn splice_zip(src: &[u8], repl: &HashMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let layout = zip_layout(src)?;
    for name in repl.keys() {
        if !layout.entries.iter().any(|e| &e.name == name) {
            return Err(format!("{name} not in the book"));
        }
    }
    let mime = layout
        .entries
        .iter()
        .position(|e| e.name == "mimetype")
        .ok_or("no mimetype entry, not an epub")?;

    let mut order: Vec<usize> = (0..layout.entries.len()).filter(|&i| i != mime).collect();
    order.sort_by_key(|&i| layout.entries[i].local_off);
    order.insert(0, mime);

    let mut out = Vec::with_capacity(src.len() + 4096);
    let mut cd = Vec::new();
    for &idx in &order {
        let e = &layout.entries[idx];
        let off = out.len() as u32;
        let local = &src[e.local_off..e.local_off + e.local_len];
        let mut rec = src[e.cd_start..e.cd_end].to_vec();

        let clean_mime = e.method == 0 && e.local_extra_len == 0 && e.flags & 0x08 == 0;
        if e.name == "mimetype" && !clean_mime {
            let crc = crc_of(MIMETYPE)?;
            let mut h = vec![0u8; 30];
            put_u32(&mut h, 0, LOCAL_SIG);
            put_u16(&mut h, 4, 10);
            put_u16(&mut h, 6, 0);
            put_u16(&mut h, 8, 0);
            h[10..14].copy_from_slice(&local[10..14]);
            put_u32(&mut h, 14, crc);
            put_u32(&mut h, 18, MIMETYPE.len() as u32);
            put_u32(&mut h, 22, MIMETYPE.len() as u32);
            put_u16(&mut h, 26, 8);
            put_u16(&mut h, 28, 0);
            out.extend_from_slice(&h);
            out.extend_from_slice(b"mimetype");
            out.extend_from_slice(MIMETYPE);

            let n = u16_at(&rec, 28)? as usize;
            rec.truncate(46 + n);
            put_u16(&mut rec, 8, 0);
            put_u16(&mut rec, 10, 0);
            put_u32(&mut rec, 16, crc);
            put_u32(&mut rec, 20, MIMETYPE.len() as u32);
            put_u32(&mut rec, 24, MIMETYPE.len() as u32);
            put_u16(&mut rec, 30, 0);
            put_u16(&mut rec, 32, 0);
        } else if let Some(data) = repl.get(&e.name) {
            if e.flags & 0x01 != 0 {
                return Err(format!("{} is encrypted", e.name));
            }
            let (crc, comp) = deflate(data)?;
            let ln = u16_at(local, 26)? as usize;
            let mut h = local[..30 + ln + e.local_extra_len].to_vec();
            let flags = e.flags & !0x08;
            let need = u16_at(&h, 4)?.max(20);
            put_u16(&mut h, 4, need);
            put_u16(&mut h, 6, flags);
            put_u16(&mut h, 8, 8);
            put_u32(&mut h, 14, crc);
            put_u32(&mut h, 18, comp.len() as u32);
            put_u32(&mut h, 22, data.len() as u32);
            out.extend_from_slice(&h);
            out.extend_from_slice(&comp);

            let need = u16_at(&rec, 6)?.max(20);
            put_u16(&mut rec, 6, need);
            put_u16(&mut rec, 8, flags);
            put_u16(&mut rec, 10, 8);
            put_u32(&mut rec, 16, crc);
            put_u32(&mut rec, 20, comp.len() as u32);
            put_u32(&mut rec, 24, data.len() as u32);
        } else {
            out.extend_from_slice(local);
        }
        put_u32(&mut rec, 42, off);
        cd.extend_from_slice(&rec);
    }

    let cd_off = out.len() as u32;
    out.extend_from_slice(&cd);
    let mut end = src[layout.eocd..].to_vec();
    let comment_len = u16_at(&end, 20)? as usize;
    end.truncate(22 + comment_len);
    put_u32(&mut end, 12, cd.len() as u32);
    put_u32(&mut end, 16, cd_off);
    out.extend_from_slice(&end);
    Ok(out)
}

// ---------------------------------------------------------------- package

pub fn read_text(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

#[derive(Debug, Clone, Serialize)]
pub struct SpineItem {
    pub href: String,
    pub title: String,
}

pub struct Package {
    pub spine: Vec<SpineItem>,
    pub encrypted: HashSet<String>,
    pub signed: bool,
}

pub fn package(bytes: &[u8]) -> Result<Package, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("zip: {e}"))?;
    let container = read_text(&mut zip, "META-INF/container.xml").ok_or("container.xml missing")?;
    let opf_path = tokenize(&container)?
        .iter()
        .filter(|t| t.is_open() && t.local() == "rootfile")
        .find_map(|t| t.attr("full-path"))
        .ok_or("rootfile missing")?;
    let opf = read_text(&mut zip, &opf_path).ok_or("package document missing")?;
    let base = dir_of(&opf_path);

    let mut items: HashMap<String, (String, String)> = HashMap::new();
    let mut nav = None;
    let mut toc_id = None;
    let mut idrefs = Vec::new();
    for t in tokenize(&opf)? {
        if !t.is_open() {
            continue;
        }
        match t.local().as_str() {
            "item" => {
                let (Some(id), Some(href)) = (t.attr("id"), t.attr("href")) else {
                    continue;
                };
                let full = join_path(&base, &href);
                let mt = t.attr("media-type").unwrap_or_default();
                if t.attr("properties")
                    .is_some_and(|p| p.split_whitespace().any(|x| x == "nav"))
                {
                    nav = Some(full.clone());
                }
                items.insert(id, (full, mt));
            }
            "spine" => toc_id = t.attr("toc"),
            "itemref" => {
                if let Some(id) = t.attr("idref") {
                    idrefs.push(id);
                }
            }
            _ => {}
        }
    }

    let mut titles: HashMap<String, String> = HashMap::new();
    if let Some(p) = nav.as_ref() {
        if let Some(x) = read_text(&mut zip, p) {
            nav_map(&x, &dir_of(p), &mut titles);
        }
    }
    if titles.is_empty() {
        if let Some((p, _)) = toc_id.and_then(|id| items.get(&id)) {
            if let Some(x) = read_text(&mut zip, p) {
                ncx_map(&x, &dir_of(p), &mut titles);
            }
        }
    }

    let mut spine = Vec::new();
    for id in idrefs {
        let Some((href, mt)) = items.get(&id) else {
            continue;
        };
        if !(mt.contains("xhtml") || mt.contains("html")) {
            continue;
        }
        let title = titles.get(href).cloned().unwrap_or_default();
        spine.push(SpineItem {
            href: href.clone(),
            title,
        });
    }

    let mut encrypted = HashSet::new();
    if let Some(x) = read_text(&mut zip, "META-INF/encryption.xml") {
        for t in tokenize(&x)? {
            if t.is_open() && t.local() == "cipherreference" {
                if let Some(uri) = t.attr("URI") {
                    encrypted.insert(percent_decode(&uri));
                }
            }
        }
    }
    let signed = zip.by_name("META-INF/signatures.xml").is_ok();
    Ok(Package {
        spine,
        encrypted,
        signed,
    })
}

fn nav_map(x: &str, base: &str, out: &mut HashMap<String, String>) {
    let Ok(toks) = tokenize(x) else { return };
    let has_toc = toks.iter().any(|t| {
        t.kind == Kind::Start
            && t.local() == "nav"
            && t.attr("epub:type")
                .is_some_and(|v| v.split_whitespace().any(|v| v == "toc"))
    });
    let mut in_toc = false;
    let mut nav_depth = 0;
    let mut cur: Option<(String, String)> = None;
    for t in &toks {
        match t.kind {
            Kind::Start if t.local() == "nav" => {
                nav_depth += 1;
                if nav_depth == 1 {
                    let ty = t.attr("epub:type").unwrap_or_default();
                    in_toc = !has_toc || ty.split_whitespace().any(|v| v == "toc");
                }
            }
            Kind::End if t.local() == "nav" => {
                nav_depth -= 1;
                if nav_depth == 0 && in_toc && !out.is_empty() {
                    return;
                }
            }
            Kind::Start if in_toc && t.local() == "a" => {
                if let Some(h) = t.attr("href") {
                    cur = Some((join_path(base, &h), String::new()));
                }
            }
            Kind::Text => {
                if let Some((_, label)) = cur.as_mut() {
                    label.push_str(&decode(&x[t.start..t.end]).unwrap_or_default());
                }
            }
            Kind::End if t.local() == "a" => {
                if let Some((href, label)) = cur.take() {
                    let label = collapse(&label);
                    if !label.is_empty() {
                        out.entry(href).or_insert(label);
                    }
                }
            }
            _ => {}
        }
    }
}

fn ncx_map(x: &str, base: &str, out: &mut HashMap<String, String>) {
    let Ok(toks) = tokenize(x) else { return };
    let mut label = String::new();
    let mut in_text = false;
    for t in &toks {
        match t.kind {
            Kind::Start if t.local() == "navpoint" => label.clear(),
            Kind::Start if t.local() == "text" => in_text = true,
            Kind::End if t.local() == "text" => in_text = false,
            Kind::Text if in_text => {
                label.push_str(&decode(&x[t.start..t.end]).unwrap_or_default())
            }
            Kind::Start | Kind::Empty if t.local() == "content" => {
                if let Some(src) = t.attr("src") {
                    let l = collapse(&label);
                    if !l.is_empty() {
                        out.entry(join_path(base, &src)).or_insert(l);
                    }
                }
                label.clear();
            }
            _ => {}
        }
    }
}

fn dir_of(path: &str) -> String {
    path.rfind('/')
        .map_or(String::new(), |i| path[..=i].to_string())
}

pub fn join_path(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or_default();
    let href = percent_decode(href);
    let mut parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    for seg in href.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|v| v as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

// ---------------------------------------------------------------- xml tokens

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Start,
    End,
    Empty,
    Comment,
    Cdata,
    Pi,
    Doctype,
}

#[derive(Debug, Clone)]
pub struct Tok {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    pub name: String,
    pub attrs: Vec<(String, String)>,
}

impl Tok {
    fn is_open(&self) -> bool {
        matches!(self.kind, Kind::Start | Kind::Empty)
    }

    pub fn local(&self) -> String {
        self.name
            .rsplit(':')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    pub fn attr(&self, name: &str) -> Option<String> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| decode(v).unwrap_or_else(|| v.clone()))
    }
}

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

fn find_from(s: &str, from: usize, pat: &str) -> Option<usize> {
    s.get(from..)?.find(pat).map(|i| i + from)
}

pub fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let tok = |kind, start, end| Tok {
        kind,
        start,
        end,
        name: String::new(),
        attrs: Vec::new(),
    };
    while i < b.len() {
        if b[i] != b'<' {
            let end = find_from(s, i, "<").unwrap_or(b.len());
            out.push(tok(Kind::Text, i, end));
            i = end;
            continue;
        }
        let rest = &s[i..];
        if rest.starts_with("<!--") {
            let end = find_from(s, i + 4, "-->").ok_or("unclosed comment")? + 3;
            out.push(tok(Kind::Comment, i, end));
            i = end;
        } else if rest.starts_with("<![CDATA[") {
            let end = find_from(s, i + 9, "]]>").ok_or("unclosed cdata")? + 3;
            out.push(tok(Kind::Cdata, i, end));
            i = end;
        } else if rest.starts_with("<?") {
            let end = find_from(s, i + 2, "?>").ok_or("unclosed processing instruction")? + 2;
            out.push(tok(Kind::Pi, i, end));
            i = end;
        } else if rest.starts_with("<!") {
            let mut j = i + 2;
            let mut quote = 0u8;
            let mut bracket = 0;
            while j < b.len() {
                let c = b[j];
                if quote != 0 {
                    if c == quote {
                        quote = 0;
                    }
                } else if c == b'"' || c == b'\'' {
                    quote = c;
                } else if c == b'[' {
                    bracket += 1;
                } else if c == b']' {
                    bracket -= 1;
                } else if c == b'>' && bracket <= 0 {
                    break;
                }
                j += 1;
            }
            if j >= b.len() {
                return Err("unclosed doctype".into());
            }
            out.push(tok(Kind::Doctype, i, j + 1));
            i = j + 1;
        } else if rest.starts_with("</") {
            let mut j = i + 2;
            while j < b.len() && !is_ws(b[j]) && b[j] != b'>' {
                j += 1;
            }
            let name = s[i + 2..j].to_string();
            while j < b.len() && is_ws(b[j]) {
                j += 1;
            }
            if name.is_empty() || j >= b.len() || b[j] != b'>' {
                return Err(format!("bad end tag at byte {i}"));
            }
            out.push(Tok {
                kind: Kind::End,
                start: i,
                end: j + 1,
                name,
                attrs: Vec::new(),
            });
            i = j + 1;
        } else {
            let mut j = i + 1;
            while j < b.len() && !is_ws(b[j]) && b[j] != b'>' && b[j] != b'/' {
                j += 1;
            }
            let name = s[i + 1..j].to_string();
            if name.is_empty() || name.contains(['<', '=', '"', '\'']) {
                return Err(format!("bad tag at byte {i}"));
            }
            let mut attrs = Vec::new();
            let kind;
            loop {
                while j < b.len() && is_ws(b[j]) {
                    j += 1;
                }
                if j >= b.len() {
                    return Err(format!("unclosed tag <{name}"));
                }
                if b[j] == b'>' {
                    kind = Kind::Start;
                    j += 1;
                    break;
                }
                if b[j] == b'/' {
                    if b.get(j + 1) != Some(&b'>') {
                        return Err(format!("bad tag <{name}"));
                    }
                    kind = Kind::Empty;
                    j += 2;
                    break;
                }
                let a0 = j;
                while j < b.len() && !is_ws(b[j]) && !matches!(b[j], b'=' | b'>' | b'/') {
                    j += 1;
                }
                let an = s[a0..j].to_string();
                while j < b.len() && is_ws(b[j]) {
                    j += 1;
                }
                if an.is_empty() || b.get(j) != Some(&b'=') {
                    return Err(format!("attribute without value in <{name}"));
                }
                j += 1;
                while j < b.len() && is_ws(b[j]) {
                    j += 1;
                }
                let q = *b.get(j).ok_or("unclosed tag")?;
                if q != b'"' && q != b'\'' {
                    return Err(format!("unquoted attribute in <{name}"));
                }
                let close = s[j + 1..]
                    .find(q as char)
                    .ok_or_else(|| format!("unclosed attribute in <{name}"))?
                    + j
                    + 1;
                attrs.push((an, s[j + 1..close].to_string()));
                j = close + 1;
            }
            out.push(Tok {
                kind,
                start: i,
                end: j,
                name,
                attrs,
            });
            i = j;
        }
    }
    Ok(out)
}

const XML_ENTITIES: &[(&str, &str)] = &[
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
];

const HTML_ENTITIES: &[(&str, char)] = &[
    ("nbsp", '\u{a0}'),
    ("ensp", '\u{2002}'),
    ("emsp", '\u{2003}'),
    ("thinsp", '\u{2009}'),
    ("ndash", '\u{2013}'),
    ("mdash", '\u{2014}'),
    ("hellip", '\u{2026}'),
    ("lsquo", '\u{2018}'),
    ("rsquo", '\u{2019}'),
    ("sbquo", '\u{201a}'),
    ("ldquo", '\u{201c}'),
    ("rdquo", '\u{201d}'),
    ("bdquo", '\u{201e}'),
    ("laquo", '\u{ab}'),
    ("raquo", '\u{bb}'),
    ("copy", '\u{a9}'),
    ("reg", '\u{ae}'),
    ("trade", '\u{2122}'),
    ("shy", '\u{ad}'),
    ("bull", '\u{2022}'),
    ("middot", '\u{b7}'),
    ("times", '\u{d7}'),
    ("deg", '\u{b0}'),
    ("sect", '\u{a7}'),
    ("para", '\u{b6}'),
    ("dagger", '\u{2020}'),
    ("prime", '\u{2032}'),
    ("zwj", '\u{200d}'),
    ("zwnj", '\u{200c}'),
];

/// Decode character references. None when a named entity is unknown, so the
/// caller can keep the original bytes instead of guessing.
pub fn decode(raw: &str) -> Option<String> {
    if !raw.contains('&') {
        return Some(raw.to_string());
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let semi = rest.find(';')?;
        let name = &rest[..semi];
        if let Some(num) = name.strip_prefix('#') {
            let v = if let Some(h) = num.strip_prefix(['x', 'X']) {
                u32::from_str_radix(h, 16).ok()?
            } else {
                num.parse().ok()?
            };
            out.push(char::from_u32(v)?);
        } else if let Some((_, v)) = XML_ENTITIES.iter().find(|(k, _)| *k == name) {
            out.push_str(v);
        } else if let Some((_, v)) = HTML_ENTITIES.iter().find(|(k, _)| *k == name) {
            out.push(*v);
        } else {
            return None;
        }
        rest = &rest[semi + 1..];
    }
    out.push_str(rest);
    Some(out)
}

pub fn escape(text: &str, pre: bool) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' if pre => out.push(c),
            '\t' | '\n' | '\r' => out.push(' '),
            c if (c as u32) < 0x20 || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

fn valid_refs(raw: &str, html_names: bool) -> Result<(), String> {
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        rest = &rest[i + 1..];
        let semi = rest.find(';').ok_or("bare & in text")?;
        let name = &rest[..semi];
        if let Some(num) = name.strip_prefix('#') {
            let v = match num.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => num.parse().ok(),
            };
            let ok = v
                .and_then(char::from_u32)
                .is_some_and(|c| matches!(c, '\t' | '\n' | '\r') || (c as u32) >= 0x20);
            if !ok {
                return Err(format!("bad character reference &{name};"));
            }
        } else if XML_ENTITIES.iter().any(|(k, _)| *k == name) {
        } else if html_names && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())
        {
        } else {
            return Err(format!("undeclared entity &{name};"));
        }
        rest = &rest[semi + 1..];
    }
    Ok(())
}

/// Well-formedness check, close to what a browser's XML parser rejects.
pub fn check_xml(s: &str) -> Result<(), String> {
    let toks = tokenize(s)?;
    let html_names = toks.iter().any(|t| {
        t.kind == Kind::Doctype && s[t.start..t.end].to_ascii_uppercase().contains("XHTML")
    });
    let mut stack: Vec<&str> = Vec::new();
    let mut roots = 0;
    for t in &toks {
        match t.kind {
            Kind::Text => {
                let raw = &s[t.start..t.end];
                if stack.is_empty() && !raw.trim().is_empty() {
                    return Err("text outside the root element".into());
                }
                valid_refs(raw, html_names)?;
            }
            Kind::Start | Kind::Empty => {
                if stack.is_empty() {
                    roots += 1;
                }
                let mut seen = HashSet::new();
                for (k, v) in &t.attrs {
                    if !seen.insert(k.as_str()) {
                        return Err(format!("duplicate attribute {k} on <{}>", t.name));
                    }
                    if v.contains('<') {
                        return Err(format!("< in attribute {k}"));
                    }
                    valid_refs(v, html_names)?;
                }
                if t.kind == Kind::Start {
                    stack.push(&t.name);
                }
            }
            Kind::End => match stack.pop() {
                Some(open) if open == t.name => {}
                Some(open) => {
                    return Err(format!("</{}> closes <{open}>", t.name));
                }
                None => return Err(format!("stray </{}>", t.name)),
            },
            _ => {}
        }
    }
    if let Some(open) = stack.last() {
        return Err(format!("<{open}> never closed"));
    }
    if roots != 1 {
        return Err("document needs exactly one root element".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- styles

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Fx {
    pub i: bool,
    pub b: bool,
    pub m: bool,
    pub pre: bool,
}

impl std::ops::BitOrAssign for Fx {
    fn bitor_assign(&mut self, o: Self) {
        self.i |= o.i;
        self.b |= o.b;
        self.m |= o.m;
        self.pre |= o.pre;
    }
}

#[derive(Default)]
pub struct Styles {
    classes: HashMap<String, Fx>,
    /// Classes that only dress text up: case changes or small caps.
    deco: HashSet<String>,
}

fn decorative(decls: &str) -> bool {
    let d = decls.to_ascii_lowercase();
    d.contains("text-transform") || (d.contains("font-variant") && d.contains("small-caps"))
}

fn decl_fx(decls: &str) -> Fx {
    let mut fx = Fx::default();
    for d in decls.split(';') {
        let Some((k, v)) = d.split_once(':') else {
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        let v = v.trim().to_ascii_lowercase();
        match k.as_str() {
            "font-family" | "font" => {
                if [
                    "mono",
                    "courier",
                    "consolas",
                    "menlo",
                    "monaco",
                    "lucida console",
                ]
                .iter()
                .any(|m| v.contains(m))
                {
                    fx.m = true;
                }
                if k == "font" && (v.contains("italic") || v.contains("oblique")) {
                    fx.i = true;
                }
            }
            "font-style" => fx.i = v.starts_with("italic") || v.starts_with("oblique"),
            "font-weight" => {
                fx.b = v.starts_with("bold") || ["600", "700", "800", "900"].contains(&v.as_str())
            }
            "white-space" => fx.pre = v.starts_with("pre"),
            _ => {}
        }
    }
    fx
}

impl Styles {
    pub fn add_css(&mut self, css: &str) {
        let mut clean = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(i) = rest.find("/*") {
            clean.push_str(&rest[..i]);
            rest = rest[i + 2..]
                .find("*/")
                .map_or("", |e| &rest[i + 2 + e + 2..]);
        }
        clean.push_str(rest);

        let mut rest = clean.as_str();
        while let Some(open) = rest.find('{') {
            let sel = rest[..open].rsplit(['}', ';']).next().unwrap_or("").trim();
            if sel.starts_with("@media") || sel.starts_with("@supports") {
                rest = &rest[open + 1..];
                continue;
            }
            let Some(close) = rest[open..].find('}') else {
                break;
            };
            let decls = &rest[open + 1..open + close];
            if !sel.starts_with('@') {
                if decorative(decls) {
                    for part in sel.split(',') {
                        self.deco.extend(selector_classes(part));
                    }
                }
                let fx = decl_fx(decls);
                if fx != Fx::default() {
                    for part in sel.split(',') {
                        for class in selector_classes(part) {
                            *self.classes.entry(class).or_default() |= fx;
                        }
                    }
                }
            }
            rest = &rest[open + close + 1..];
        }
    }

    fn decorative(&self, t: &Tok) -> bool {
        t.attr("class")
            .is_some_and(|c| c.split_whitespace().any(|c| self.deco.contains(c)))
    }

    fn of(&self, t: &Tok) -> Fx {
        let mut fx = Fx::default();
        if let Some(c) = t.attr("class") {
            for c in c.split_whitespace() {
                if let Some(f) = self.classes.get(c) {
                    fx |= *f;
                }
            }
        }
        if let Some(st) = t.attr("style") {
            fx |= decl_fx(&st);
        }
        match t.local().as_str() {
            "em" | "i" | "cite" | "dfn" | "var" => fx.i = true,
            "strong" | "b" => fx.b = true,
            "code" | "tt" | "kbd" | "samp" => fx.m = true,
            "pre" => {
                fx.m = true;
                fx.pre = true;
            }
            _ => {}
        }
        fx
    }
}

fn selector_classes(sel: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = sel;
    while let Some(i) = rest.find('.') {
        rest = &rest[i + 1..];
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(rest.len());
        if end > 0 {
            out.push(rest[..end].to_string());
        }
        rest = &rest[end..];
    }
    out
}

/// Stylesheets linked from or embedded in a chapter.
pub fn chapter_styles(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, href: &str, xhtml: &str) -> Styles {
    let mut st = Styles::default();
    let Ok(toks) = tokenize(xhtml) else { return st };
    let base = dir_of(href);
    let mut in_style = false;
    for t in &toks {
        match t.kind {
            Kind::Start | Kind::Empty if t.local() == "link" => {
                let rel = t.attr("rel").unwrap_or_default().to_ascii_lowercase();
                if rel.contains("stylesheet") {
                    if let Some(h) = t.attr("href") {
                        if let Some(css) = read_text(zip, &join_path(&base, &h)) {
                            st.add_css(&css);
                        }
                    }
                }
            }
            Kind::Start if t.local() == "style" => in_style = true,
            Kind::End if t.local() == "style" => in_style = false,
            Kind::Text | Kind::Cdata if in_style => {
                let raw = &xhtml[t.start..t.end];
                let raw = raw
                    .strip_prefix("<![CDATA[")
                    .and_then(|r| r.strip_suffix("]]>"))
                    .unwrap_or(raw);
                st.add_css(raw);
            }
            _ => {}
        }
    }
    st
}

// ---------------------------------------------------------------- blocks

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Seg {
    #[serde(default)]
    pub t: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub i: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub b: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub m: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub br: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ro: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize)]
pub struct Block {
    pub i: usize,
    pub tag: String,
    /// "rich": text and em/strong/code only, formatting can change.
    /// "runs": other inline markup stays fixed, only its text changes.
    pub kind: &'static str,
    pub fx: Fx,
    pub segs: Vec<Seg>,
    /// A scene break (<hr/>) sits right before this paragraph.
    #[serde(skip_serializing_if = "is_false")]
    pub sep: bool,
    #[serde(skip)]
    pub outer: (usize, usize),
    #[serde(skip)]
    pub inner: (usize, usize),
    #[serde(skip)]
    refs: Vec<Option<(usize, usize)>>,
    /// The <hr/> tags behind `sep`.
    #[serde(skip)]
    hrs: Vec<(usize, usize)>,
}

pub struct Chapter {
    pub blocks: Vec<Block>,
    /// Markup for a new scene break, with the class of the ones already in the chapter.
    hr: String,
    pub italic_tag: &'static str,
    pub bold_tag: &'static str,
}

struct Frame {
    tok: usize,
    fx: Fx,
    block: bool,
    has_block: bool,
}

pub fn parse_chapter(x: &str, styles: &Styles) -> Result<Chapter, String> {
    let toks = tokenize(x)?;
    let mut stack: Vec<Frame> = Vec::new();
    let mut body_depth: Option<usize> = None;
    let mut blocks: Vec<Block> = Vec::new();
    let (mut n_i, mut n_em, mut n_b, mut n_strong) = (0, 0, 0, 0);
    let mut hrs: Vec<(usize, usize)> = Vec::new();
    let mut hr: Option<String> = None;
    let mut prefix = String::new();

    for (k, t) in toks.iter().enumerate() {
        if body_depth.is_some() && t.local() == "hr" {
            match t.kind {
                Kind::Start | Kind::Empty => {
                    hrs.push((t.start, t.end));
                    hr.get_or_insert_with(|| match t.attr("class") {
                        Some(c) => format!(
                            "<{} class=\"{}\"/>",
                            t.name,
                            escape(&c, false).replace('"', "&quot;")
                        ),
                        None => format!("<{}/>", t.name),
                    });
                }
                Kind::End => {
                    if let Some(h) = hrs.last_mut() {
                        h.1 = t.end;
                    }
                }
                _ => {}
            }
        }
        match t.kind {
            Kind::Start => {
                let name = t.local();
                match name.as_str() {
                    "i" => n_i += 1,
                    "em" => n_em += 1,
                    "b" => n_b += 1,
                    "strong" => n_strong += 1,
                    _ => {}
                }
                if body_depth.is_none() && name == "body" {
                    body_depth = Some(stack.len());
                    prefix = t.name[..t.name.len() - name.len()].to_string();
                }
                let block = body_depth.is_some() && BLOCKS.contains(&name.as_str());
                if block {
                    for f in stack.iter_mut().filter(|f| f.block) {
                        f.has_block = true;
                    }
                }
                stack.push(Frame {
                    tok: k,
                    fx: styles.of(t),
                    block,
                    has_block: false,
                });
            }
            Kind::End => {
                let f = stack.pop().ok_or("stray end tag")?;
                if toks[f.tok].name != t.name {
                    return Err(format!("</{}> closes <{}>", t.name, toks[f.tok].name));
                }
                if body_depth == Some(stack.len()) {
                    body_depth = None;
                }
                if f.block && !f.has_block {
                    let mut fx = f.fx;
                    for a in &stack {
                        fx |= a.fx;
                    }
                    let open = &toks[f.tok];
                    let mut b = build_block(
                        x,
                        &toks[f.tok + 1..k],
                        blocks.len(),
                        open.local(),
                        fx,
                        (open.end, t.start),
                        styles,
                    );
                    b.hrs = std::mem::take(&mut hrs);
                    b.hrs.retain(|h| h.1 <= open.start);
                    b.sep = !b.hrs.is_empty();
                    b.outer = (open.start, t.end);
                    blocks.push(b);
                }
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err("unclosed elements".into());
    }
    Ok(Chapter {
        blocks,
        hr: hr.unwrap_or_else(|| format!("<{prefix}hr/>")),
        italic_tag: if n_i > n_em { "i" } else { "em" },
        bold_tag: if n_b > n_strong { "b" } else { "strong" },
    })
}

fn build_block(
    x: &str,
    toks: &[Tok],
    index: usize,
    tag: String,
    fx: Fx,
    inner: (usize, usize),
    styles: &Styles,
) -> Block {
    let mut rich = true;
    let mut segs: Vec<Seg> = Vec::new();
    let mut refs = Vec::new();
    let mut stack: Vec<(String, Fx)> = Vec::new();
    let mut skip: Option<(String, usize)> = None;

    for t in toks {
        if let Some((name, depth)) = skip.as_mut() {
            match t.kind {
                Kind::Start if &t.name == name => *depth += 1,
                Kind::End if &t.name == name => {
                    *depth -= 1;
                    if *depth == 0 {
                        skip = None;
                    }
                }
                _ => {}
            }
            continue;
        }
        let cur = stack.iter().fold(Fx::default(), |mut a, (_, f)| {
            a |= *f;
            a
        });
        match t.kind {
            Kind::Text => {
                let raw = &x[t.start..t.end];
                let (text, ro) = match decode(raw) {
                    Some(s) => (s, false),
                    None => (raw.to_string(), true),
                };
                rich &= !ro;
                segs.push(Seg {
                    t: text,
                    i: cur.i,
                    b: cur.b,
                    m: cur.m,
                    ro,
                    ..Seg::default()
                });
                refs.push(Some((t.start, t.end)));
            }
            Kind::Start | Kind::Empty => {
                let name = t.local();
                let rich_tag = RICH_TAGS.contains(&name.as_str()) && t.attrs.is_empty();
                // A class-only span before any text whose class only changes case or sets small
                // caps is a decorative lead-in (a chapter's first words). It does not lock the
                // paragraph: its look is not carried into the segments, and an edit that
                // rewrites the paragraph drops the span.
                let lead_in = name == "span"
                    && t.kind == Kind::Start
                    && stack.is_empty()
                    && t.attrs.len() == 1
                    && t.attrs[0].0 == "class"
                    && styles.decorative(t)
                    && segs
                        .iter()
                        .all(|s| !s.br && s.x.is_none() && s.t.trim().is_empty());
                if VOID.contains(&name.as_str()) || OPAQUE.contains(&name.as_str()) {
                    if name == "br" {
                        rich &= t.attrs.is_empty();
                        segs.push(Seg {
                            br: true,
                            ..Seg::default()
                        });
                    } else {
                        rich = false;
                        let label = match name.as_str() {
                            "img" => t
                                .attr("alt")
                                .filter(|a| !a.trim().is_empty())
                                .unwrap_or_else(|| "image".into()),
                            other => other.to_string(),
                        };
                        segs.push(Seg {
                            x: Some(label),
                            ..Seg::default()
                        });
                    }
                    refs.push(None);
                    if t.kind == Kind::Start {
                        skip = Some((t.name.clone(), 1));
                    }
                    continue;
                }
                rich &= rich_tag || lead_in;
                if t.kind == Kind::Start {
                    let fx = if lead_in { Fx::default() } else { styles.of(t) };
                    stack.push((t.name.clone(), fx));
                }
            }
            Kind::End => {
                if stack.last().is_some_and(|(n, _)| n == &t.name) {
                    stack.pop();
                }
            }
            Kind::Cdata => {
                rich = false;
                segs.push(Seg {
                    t: x[t.start + 9..t.end - 3].to_string(),
                    ro: true,
                    ..Seg::default()
                });
                refs.push(None);
            }
            _ => rich = false,
        }
    }

    if !fx.pre {
        collapse_segs(&mut segs);
    }
    Block {
        i: index,
        tag,
        kind: if rich { "rich" } else { "runs" },
        fx,
        segs,
        sep: false,
        outer: (0, 0),
        inner,
        refs,
        hrs: Vec::new(),
    }
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn collapse_segs(segs: &mut [Seg]) {
    let mut prev_space = true;
    for s in segs.iter_mut() {
        if s.br {
            prev_space = true;
            continue;
        }
        if s.x.is_some() {
            prev_space = false;
            continue;
        }
        let mut out = String::with_capacity(s.t.len());
        for c in s.t.chars() {
            if matches!(c, ' ' | '\t' | '\n' | '\r') {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            } else {
                out.push(c);
                prev_space = false;
            }
        }
        s.t = out;
    }
    for s in segs.iter_mut().rev() {
        if s.br || s.x.is_some() {
            break;
        }
        let trimmed = s.t.trim_end_matches(' ');
        let done = !trimmed.is_empty();
        s.t = trimmed.to_string();
        if done {
            break;
        }
    }
}

/// Merge neighbours with the same formatting and drop empty text.
pub fn normalize(segs: &[Seg]) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::new();
    for s in segs {
        if !s.br && s.x.is_none() && s.t.is_empty() {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if !s.br
                && !last.br
                && s.x.is_none()
                && last.x.is_none()
                && !s.ro
                && !last.ro
                && (s.i, s.b, s.m) == (last.i, last.b, last.m)
            {
                last.t.push_str(&s.t);
                continue;
            }
        }
        out.push(s.clone());
    }
    out
}

pub fn plain(segs: &[Seg]) -> String {
    let mut s = String::new();
    for g in segs {
        if g.br {
            s.push('\n');
        } else if g.x.is_none() {
            s.push_str(&g.t);
        }
    }
    s
}

/// Inline markdown, for merging into the master copy.
pub fn markdown(segs: &[Seg]) -> String {
    let mut out = String::new();
    for g in normalize(segs) {
        if g.br {
            out.push('\n');
            continue;
        }
        if g.x.is_some() {
            continue;
        }
        let core = g.t.trim_matches(' ');
        if core.is_empty() {
            out.push_str(&g.t);
            continue;
        }
        let lead = &g.t[..g.t.len() - g.t.trim_start_matches(' ').len()];
        let trail = &g.t[g.t.trim_end_matches(' ').len()..];
        let mark = match (g.i, g.b) {
            (true, true) => "***",
            (true, false) => "*",
            (false, true) => "**",
            _ => "",
        };
        let tick = if g.m { "`" } else { "" };
        out.push_str(lead);
        out.push_str(mark);
        out.push_str(tick);
        out.push_str(core);
        out.push_str(tick);
        out.push_str(mark);
        out.push_str(trail);
    }
    out
}

pub fn words(segs: &[Seg]) -> usize {
    plain(segs).split_whitespace().count()
}

pub struct Change {
    pub index: usize,
    pub tag: String,
    pub old_xml: String,
    pub new_xml: String,
    pub old_segs: Vec<Seg>,
    pub new_segs: Vec<Seg>,
}

/// Work out the new inner xhtml of one paragraph. Ok(None) means no change.
/// Inner xhtml for a paragraph made only of text, italics, bold, monospace
/// and line breaks. `raw` is the old inner content. Its outer whitespace is kept
/// and replaces that of `want`, except in preformatted text, where `want` has it all.
fn rich_xml(raw: &str, ch: &Chapter, fx: Fx, want: &[Seg]) -> String {
    let core = if fx.pre { "" } else { raw.trim_matches(XML_WS) };
    let lead = &raw[..raw.len() - raw.trim_start_matches(XML_WS).len()];
    let trail = &raw[raw.trim_end_matches(XML_WS).len()..];
    let want = if fx.pre {
        want.to_vec()
    } else {
        trim_edges(want)
    };
    let mut xml = String::from(if core.is_empty() { "" } else { lead });
    for s in want {
        if s.br {
            xml.push_str("<br/>");
            continue;
        }
        let i = s.i && !fx.i;
        let b = s.b && !fx.b;
        let m = s.m && !fx.m;
        if b {
            xml.push_str(&format!("<{}>", ch.bold_tag));
        }
        if i {
            xml.push_str(&format!("<{}>", ch.italic_tag));
        }
        if m {
            xml.push_str("<code>");
        }
        xml.push_str(&escape(&s.t, fx.pre));
        if m {
            xml.push_str("</code>");
        }
        if i {
            xml.push_str(&format!("</{}>", ch.italic_tag));
        }
        if b {
            xml.push_str(&format!("</{}>", ch.bold_tag));
        }
    }
    if !core.is_empty() {
        xml.push_str(trail);
    }
    xml
}

fn trim_edges(segs: &[Seg]) -> Vec<Seg> {
    let mut out = segs.to_vec();
    while let Some(s) = out.first_mut().filter(|s| !s.br) {
        s.t = s.t.trim_start_matches(XML_WS).to_string();
        if !s.t.is_empty() {
            break;
        }
        out.remove(0);
    }
    while let Some(s) = out.last_mut().filter(|s| !s.br) {
        s.t = s.t.trim_end_matches(XML_WS).to_string();
        if !s.t.is_empty() {
            break;
        }
        out.pop();
    }
    out
}

fn rich_segs(segs: &[Seg], at: usize) -> Result<Vec<Seg>, String> {
    let want = normalize(segs);
    if want.iter().any(|s| s.x.is_some() || s.ro) {
        return Err(format!("paragraph {at} has formatting it can't take"));
    }
    Ok(want)
}

#[derive(Debug, Clone, Deserialize)]
pub struct DocItem {
    /// Index of the paragraph this came from, None for a new one.
    pub src: Option<usize>,
    /// Paragraph whose tag and attributes a new paragraph copies.
    #[serde(default)]
    pub tpl: Option<usize>,
    pub segs: Vec<Seg>,
    /// Whether a scene break goes right before it. None leaves breaks as they are.
    #[serde(default)]
    pub sep: Option<bool>,
}

pub struct StructChange {
    pub index: usize,
    pub tag: String,
    pub old_xml: String,
    pub new_xml: String,
    pub old_md: String,
    pub new_md: String,
    pub old_plain: String,
    pub new_plain: String,
}

fn collapse_ws(s: &str) -> String {
    s.split([' ', '\t', '\n', '\r'])
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Plain text a paragraph should read back as, for checking a rewrite.
pub fn expected_plain(segs: &[Seg], pre: bool) -> String {
    let p = plain(&normalize(segs));
    if pre {
        p
    } else {
        p.split('\n')
            .map(collapse_ws)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub fn block_plain(b: &Block) -> String {
    expected_plain(&b.segs, b.fx.pre)
}

/// Rebuild a chapter from a new paragraph list: paragraphs can be split,
/// merged, added or removed, and scene breaks put in or taken out. Kept
/// paragraphs keep their tags; a new one copies the tag of its template. Only plain paragraphs (text, italics,
/// bold, line breaks) can be removed, added or used as a template.
pub fn restructure(
    x: &str,
    ch: &Chapter,
    doc: &[DocItem],
) -> Result<(String, Vec<StructChange>), String> {
    let n = ch.blocks.len();
    let mut last: Option<usize> = None;
    for it in doc {
        if let Some(s) = it.src {
            if s >= n || last.is_some_and(|l| s <= l) {
                return Err("paragraph order is not valid".into());
            }
            last = Some(s);
        }
    }
    if !doc.iter().any(|d| d.src.is_some()) {
        return Err("a chapter can't lose every paragraph".into());
    }
    let kept: Vec<bool> = (0..n)
        .map(|i| doc.iter().any(|d| d.src == Some(i)))
        .collect();
    for (i, b) in ch.blocks.iter().enumerate() {
        if !kept[i] && b.kind != "rich" {
            return Err(format!("paragraph {i} has formatting that would be lost"));
        }
    }

    // inner xhtml for every doc item, and the paragraph it hangs off
    let mut inner: Vec<String> = Vec::with_capacity(doc.len());
    let mut texts: Vec<(String, String)> = Vec::with_capacity(doc.len());
    for (p, it) in doc.iter().enumerate() {
        match it.src {
            Some(i) => {
                let b = &ch.blocks[i];
                let raw = &x[b.inner.0..b.inner.1];
                match rewrite_block(x, ch, b, &it.segs)? {
                    Some(c) => {
                        texts.push((markdown(&c.new_segs), plain(&c.new_segs)));
                        inner.push(c.new_xml);
                    }
                    None => {
                        texts.push((markdown(&b.segs), plain(&b.segs)));
                        inner.push(raw.to_string());
                    }
                }
            }
            None => {
                let t = it
                    .tpl
                    .and_then(|t| ch.blocks.get(t))
                    .ok_or_else(|| format!("new paragraph {p} needs a template"))?;
                if t.kind != "rich" {
                    return Err("new paragraphs can only copy a plain paragraph".into());
                }
                let want = rich_segs(&it.segs, p)?;
                texts.push((markdown(&want), plain(&want)));
                inner.push(rich_xml("", ch, t.fx, &want));
            }
        }
    }
    let first_kept = doc.iter().find_map(|d| d.src).expect("checked");
    let anchor: Vec<usize> = (0..doc.len())
        .map(|p| {
            doc[..=p]
                .iter()
                .rev()
                .find_map(|d| d.src)
                .unwrap_or(first_kept)
        })
        .collect();

    let element = |p: usize| -> String {
        let t = &ch.blocks[doc[p].src.or(doc[p].tpl).expect("checked")];
        format!(
            "{}{}{}",
            &x[t.outer.0..t.inner.0],
            inner[p],
            &x[t.inner.1..t.outer.1]
        )
    };

    // A break already in the file sits in the gap before a kept paragraph, after any new
    // ones that follow the paragraph above. `add` marks breaks to write, `gone` marks
    // paragraphs whose own break is cut.
    let mut add: Vec<bool> = doc.iter().map(|d| d.sep == Some(true)).collect();
    let mut gone = vec![false; n];
    let mut from = 0;
    for i in (0..n).filter(|&i| kept[i]) {
        let p = anchor.iter().position(|&a| a == i).expect("kept");
        let owners: Vec<usize> = (from..=i).filter(|&k| ch.blocks[k].sep).collect();
        match (doc[p].sep, owners.split_last()) {
            (Some(true), Some((_, extra))) => {
                add[p] = false;
                extra.iter().for_each(|&k| gone[k] = true);
            }
            (Some(false), _) => owners.iter().for_each(|&k| gone[k] = true),
            _ => {}
        }
        from = i + 1;
    }
    if doc.iter().any(|d| d.sep.is_some()) {
        (from..n).for_each(|k| gone[k] = ch.blocks[k].sep);
    }
    for (p, it) in doc.iter().enumerate().filter(|&(p, _)| add[p]) {
        let tag = &ch.blocks[it.src.or(it.tpl).expect("checked")].tag;
        if !BREAK_OK.contains(&tag.as_str()) {
            return Err(format!("a scene break can't go before paragraph {}", p + 1));
        }
    }
    let with_break = |on: bool, text: &str| match (on, text) {
        (false, t) => t.to_string(),
        (true, "") => BREAK_MD.to_string(),
        (true, t) => format!("{BREAK_MD}\n\n{t}"),
    };

    let mut cuts: Vec<(usize, usize, String)> = Vec::new();
    let mut changes = Vec::new();
    for (i, b) in ch.blocks.iter().enumerate() {
        let mut old_xml = x[b.outer.0..b.outer.1].to_string();
        let (start, new_xml, parts) = if kept[i] {
            let line = x[..b.outer.0].rfind('\n').map_or(0, |l| l + 1);
            let indent = &x[line..b.outer.0];
            let sep = if indent.chars().all(|c| c == ' ' || c == '\t') {
                format!("\n{indent}")
            } else {
                "\n".to_string()
            };
            let parts: Vec<usize> = (0..doc.len()).filter(|&p| anchor[p] == i).collect();
            let xml = parts
                .iter()
                .map(|&p| match add[p] {
                    true => format!("{}{sep}{}", ch.hr, element(p)),
                    false => element(p),
                })
                .collect::<Vec<_>>()
                .join(&sep);
            (b.outer.0, xml, parts)
        } else {
            let ws = x[..b.outer.0].trim_end_matches(XML_WS).len();
            (ws, String::new(), Vec::new())
        };
        cuts.push((start, b.outer.1, new_xml.clone()));
        if gone[i] {
            for &(a, z) in b.hrs.iter().rev() {
                let ws = x[..a].trim_end_matches(XML_WS).len();
                cuts.push((ws, z, String::new()));
                old_xml = format!("{}\n{old_xml}", &x[a..z]);
            }
        }
        if new_xml == old_xml {
            continue;
        }
        changes.push(StructChange {
            index: i,
            tag: b.tag.clone(),
            old_xml,
            new_xml,
            old_md: with_break(gone[i], &markdown(&b.segs)),
            new_md: parts
                .iter()
                .map(|&p| with_break(add[p], &texts[p].0))
                .collect::<Vec<_>>()
                .join("\n\n"),
            old_plain: with_break(gone[i], &plain(&b.segs)),
            new_plain: parts
                .iter()
                .map(|&p| with_break(add[p], &texts[p].1))
                .collect::<Vec<_>>()
                .join("\n\n"),
        });
    }

    cuts.sort_by_key(|c| c.0);
    let mut out = String::with_capacity(x.len() + 256);
    let mut at = 0;
    for (a, b, rep) in cuts {
        if a < at {
            return Err("overlapping paragraphs".into());
        }
        out.push_str(&x[at..a]);
        out.push_str(&rep);
        at = b;
    }
    out.push_str(&x[at..]);
    Ok((out, changes))
}

pub fn rewrite_block(
    x: &str,
    ch: &Chapter,
    blk: &Block,
    segs: &[Seg],
) -> Result<Option<Change>, String> {
    let raw = &x[blk.inner.0..blk.inner.1];
    let (new_xml, new_segs) = if blk.kind == "rich" {
        let want = normalize(segs);
        if want.iter().any(|s| s.x.is_some() || s.ro) {
            return Err(format!("paragraph {} has formatting it can't take", blk.i));
        }
        if want == normalize(&blk.segs) {
            return Ok(None);
        }
        (rich_xml(raw, ch, blk.fx, &want), want)
    } else {
        if segs.len() != blk.segs.len() {
            return Err(format!("paragraph {} changed shape", blk.i));
        }
        let mut cuts: Vec<(usize, usize, String)> = Vec::new();
        let mut new_segs = blk.segs.clone();
        for (k, (old, new)) in blk.segs.iter().zip(segs).enumerate() {
            if old.t == new.t {
                continue;
            }
            match blk.refs[k] {
                Some((a, b)) if !old.ro && !old.br && old.x.is_none() => {
                    cuts.push((a, b, escape(&new.t, blk.fx.pre)));
                    new_segs[k].t = new.t.clone();
                }
                _ => return Err(format!("paragraph {} part {k} can't be edited", blk.i)),
            }
        }
        if cuts.is_empty() {
            return Ok(None);
        }
        let mut xml = String::with_capacity(raw.len() + 16);
        let mut at = blk.inner.0;
        for (a, b, rep) in cuts {
            xml.push_str(&x[at..a]);
            xml.push_str(&rep);
            at = b;
        }
        xml.push_str(&x[at..blk.inner.1]);
        (xml, new_segs)
    };
    if new_xml == raw {
        return Ok(None);
    }
    Ok(Some(Change {
        index: blk.i,
        tag: blk.tag.clone(),
        old_xml: raw.to_string(),
        new_xml,
        old_segs: blk.segs.clone(),
        new_segs,
    }))
}

/// Replace inner content of the given paragraphs. `inners` is (index, xml).
pub fn apply_inners(x: &str, ch: &Chapter, inners: &[(usize, String)]) -> Result<String, String> {
    let mut cuts: Vec<(usize, usize, &str)> = Vec::new();
    for (i, xml) in inners {
        let b = ch.blocks.get(*i).ok_or(format!("no paragraph {i}"))?;
        cuts.push((b.inner.0, b.inner.1, xml));
    }
    cuts.sort_by_key(|c| c.0);
    let mut out = String::with_capacity(x.len() + 64);
    let mut at = 0;
    for (a, b, rep) in cuts {
        if a < at {
            return Err("overlapping paragraphs".into());
        }
        out.push_str(&x[at..a]);
        out.push_str(rep);
        at = b;
    }
    out.push_str(&x[at..]);
    Ok(out)
}

pub fn xml_encoding_ok(x: &str) -> bool {
    let head = &x[..x.len().min(200)];
    let Some(decl) = head.strip_prefix("<?xml") else {
        return true;
    };
    let decl = &decl[..decl.find("?>").unwrap_or(decl.len())].to_ascii_lowercase();
    match decl.find("encoding") {
        None => true,
        Some(i) => decl[i..].contains("utf-8") || decl[i..].contains("utf8"),
    }
}

/// Check a rebuilt epub before it replaces the old one.
pub fn validate(
    bytes: &[u8],
    expect: &HashMap<String, Vec<u8>>,
    entries: usize,
) -> Result<(), String> {
    if bytes.len() < 58
        || u32_at(bytes, 0)? != LOCAL_SIG
        || u16_at(bytes, 8)? != 0
        || u16_at(bytes, 26)? != 8
        || u16_at(bytes, 28)? != 0
        || &bytes[30..38] != b"mimetype"
        || &bytes[38..58] != MIMETYPE
    {
        return Err("mimetype entry is not first and stored".into());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("zip: {e}"))?;
    if zip.len() != entries {
        return Err(format!("entry count {} != {entries}", zip.len()));
    }
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| format!("entry {i}: {e}"))?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)
            .map_err(|e| format!("entry {}: {e}", f.name()))?;
        if let Some(want) = expect.get(f.name()) {
            if &buf != want {
                return Err(format!("{} differs after repack", f.name()));
            }
            let s = std::str::from_utf8(&buf).map_err(|_| "chapter is not utf-8")?;
            check_xml(s).map_err(|e| format!("{}: {e}", f.name()))?;
        }
    }
    drop(zip);
    let pkg = package(bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("zip: {e}"))?;
    for item in &pkg.spine {
        if zip.by_name(&item.href).is_err() {
            return Err(format!("spine item {} missing", item.href));
        }
    }
    Ok(())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn first_heading(ch: &Chapter) -> Option<String> {
    ch.blocks
        .iter()
        .find(|b| b.tag.len() == 2 && b.tag.starts_with('h'))
        .map(|b| collapse(&plain(&b.segs)))
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
#[path = "epub_edit_tests.rs"]
pub(crate) mod tests;
