use crate::types::{NoteList, NoteParagraph, NoteRun, RawSlide};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::sync::OnceLock;
use zip::ZipArchive;

fn decode_xml_entities(raw: &str) -> String {
    static HEX_RE: OnceLock<Regex> = OnceLock::new();
    static DEC_RE: OnceLock<Regex> = OnceLock::new();

    let hex_re = HEX_RE.get_or_init(|| Regex::new(r"&#x([0-9a-fA-F]+);").unwrap());
    let dec_re = DEC_RE.get_or_init(|| Regex::new(r"&#([0-9]+);").unwrap());

    let step1 = hex_re.replace_all(raw, |caps: &regex::Captures| {
        u32::from_str_radix(&caps[1], 16)
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string())
            .unwrap_or_default()
    });
    let step2 = dec_re.replace_all(&step1, |caps: &regex::Captures| {
        caps[1]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string())
            .unwrap_or_default()
    });

    step2
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

pub(crate) fn parse_relationships(rels_xml: &str) -> HashMap<String, String> {
    static REL_RE: OnceLock<Regex> = OnceLock::new();
    static ID_RE: OnceLock<Regex> = OnceLock::new();
    static TARGET_RE: OnceLock<Regex> = OnceLock::new();

    let rel_re = REL_RE.get_or_init(|| Regex::new(r"<Relationship\b([^>]*?)/?>").unwrap());
    let id_re = ID_RE.get_or_init(|| Regex::new(r#"\bId="([^"]+)""#).unwrap());
    let target_re = TARGET_RE.get_or_init(|| Regex::new(r#"\bTarget="([^"]+)""#).unwrap());

    let mut map = HashMap::new();
    for caps in rel_re.captures_iter(rels_xml) {
        let attrs = &caps[1];
        if let (Some(id), Some(target)) = (id_re.captures(attrs), target_re.captures(attrs)) {
            map.insert(id[1].to_string(), target[1].to_string());
        }
    }
    map
}

pub(crate) fn find_relationship_by_type_suffix(rels_xml: &str, type_suffix: &str) -> Option<String> {
    static REL_RE: OnceLock<Regex> = OnceLock::new();
    static TYPE_RE: OnceLock<Regex> = OnceLock::new();
    static TARGET_RE: OnceLock<Regex> = OnceLock::new();

    let rel_re = REL_RE.get_or_init(|| Regex::new(r"<Relationship\b([^>]*?)/?>").unwrap());
    let type_re = TYPE_RE.get_or_init(|| Regex::new(r#"\bType="([^"]+)""#).unwrap());
    let target_re = TARGET_RE.get_or_init(|| Regex::new(r#"\bTarget="([^"]+)""#).unwrap());

    for caps in rel_re.captures_iter(rels_xml) {
        let attrs = &caps[1];
        if let (Some(ty), Some(target)) = (type_re.captures(attrs), target_re.captures(attrs)) {
            if ty[1].ends_with(type_suffix) {
                return Some(target[1].to_string());
            }
        }
    }
    None
}

fn normalize_posix_path(path: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            seg => stack.push(seg),
        }
    }
    stack.join("/")
}

pub(crate) fn posix_dirname(file_path: &str) -> &str {
    match file_path.rfind('/') {
        Some(idx) => &file_path[..idx],
        None => "",
    }
}

pub(crate) fn posix_basename(file_path: &str) -> &str {
    match file_path.rfind('/') {
        Some(idx) => &file_path[idx + 1..],
        None => file_path,
    }
}

pub(crate) fn resolve_zip_path(base_file: &str, relative_target: &str) -> String {
    if let Some(stripped) = relative_target.strip_prefix('/') {
        return normalize_posix_path(stripped);
    }
    let dir = posix_dirname(base_file);
    if dir.is_empty() {
        normalize_posix_path(relative_target)
    } else {
        normalize_posix_path(&format!("{}/{}", dir, relative_target))
    }
}

struct ExtractedShape {
    placeholder_type: Option<String>,
    paragraphs: Vec<NoteParagraph>,
}

fn paragraph_text(paragraph: &NoteParagraph) -> String {
    paragraph.runs.iter().map(|r| r.text.as_str()).collect()
}

/// Gộp khoảng trắng liên tiếp (kể cả khi nằm ở hai run kề nhau) và cắt hai đầu đoạn.
#[derive(Default)]
struct RunBuilder {
    runs: Vec<NoteRun>,
    pending_space: bool,
}

impl RunBuilder {
    fn push(&mut self, text: &str, bold: bool) {
        for c in text.chars() {
            if matches!(c, ' ' | '\t' | '\r' | '\n') {
                self.pending_space = !self.runs.is_empty();
                continue;
            }
            if self.runs.last().map(|r| r.bold) != Some(bold) {
                self.runs.push(NoteRun {
                    text: String::new(),
                    bold,
                });
            }
            if let Some(run) = self.runs.last_mut() {
                if std::mem::take(&mut self.pending_space) {
                    run.text.push(' ');
                }
                run.text.push(c);
            }
        }
    }
}

fn xml_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    attrs.split_ascii_whitespace().find_map(|pair| {
        let value = pair.strip_prefix(name)?.strip_prefix('=')?;
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        value[1..].split(quote).next()
    })
}

fn numbered_list(attrs: &str) -> NoteList {
    let scheme = xml_attr(attrs, "type").unwrap_or("");
    let format = match scheme {
        s if s.starts_with("alphaLc") => 'a',
        s if s.starts_with("alphaUc") => 'A',
        s if s.starts_with("romanLc") => 'i',
        s if s.starts_with("romanUc") => 'I',
        _ => '1',
    };
    NoteList::Number {
        start: xml_attr(attrs, "startAt")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1),
        format,
    }
}

fn extract_paragraphs_from_tx_body(tx_body_xml: &str) -> Vec<NoteParagraph> {
    static P_RE: OnceLock<Regex> = OnceLock::new();
    static TOK_RE: OnceLock<Regex> = OnceLock::new();

    let p_re = P_RE.get_or_init(|| Regex::new(r"(?s)<a:p\b[^>]*>(.*?)</a:p>").unwrap());
    let tok_re = TOK_RE.get_or_init(|| {
        Regex::new(
            r"(?s)<a:t\s*/>|<a:t\b[^>]*>(?P<text>.*?)</a:t>|<a:(?P<tag>br|r|fld|rPr|pPr|buChar|buBlip|buAutoNum)\b(?P<attrs>[^>]*)>",
        )
        .unwrap()
    });

    let mut paragraphs = Vec::new();
    for p_cap in p_re.captures_iter(tx_body_xml) {
        let mut builder = RunBuilder::default();
        let mut bold = false;
        let mut list = None;
        let mut level = 0;
        for tok in tok_re.captures_iter(&p_cap[1]) {
            if let Some(text) = tok.name("text") {
                builder.push(&decode_xml_entities(text.as_str()), bold);
                continue;
            }
            let attrs = tok.name("attrs").map_or("", |m| m.as_str());
            match tok.name("tag").map_or("", |m| m.as_str()) {
                "br" => builder.push(" ", bold),
                // Run không có rPr thì không được kế thừa chữ đậm của run trước
                "r" | "fld" => bold = false,
                "rPr" => bold = matches!(xml_attr(attrs, "b"), Some("1" | "true")),
                "pPr" => level = xml_attr(attrs, "lvl").and_then(|v| v.parse().ok()).unwrap_or(0),
                "buChar" | "buBlip" => list = Some(NoteList::Bullet),
                "buAutoNum" => list = Some(numbered_list(attrs)),
                _ => {}
            }
        }
        if !builder.runs.is_empty() {
            paragraphs.push(NoteParagraph {
                runs: builder.runs,
                list,
                level,
            });
        }
    }
    paragraphs
}

fn extract_shapes(xml: &str) -> Vec<ExtractedShape> {
    static SP_RE: OnceLock<Regex> = OnceLock::new();
    static PH_RE: OnceLock<Regex> = OnceLock::new();
    static PH_TYPE_RE: OnceLock<Regex> = OnceLock::new();
    static TX_RE: OnceLock<Regex> = OnceLock::new();

    let sp_re = SP_RE.get_or_init(|| Regex::new(r"(?s)<p:sp\b[^>]*>(.*?)</p:sp>").unwrap());
    let ph_re = PH_RE.get_or_init(|| Regex::new(r"<p:ph\b([^>]*?)/?>").unwrap());
    let ph_type_re = PH_TYPE_RE.get_or_init(|| Regex::new(r#"\btype="([^"]+)""#).unwrap());
    let tx_re =
        TX_RE.get_or_init(|| Regex::new(r"(?s)<p:txBody\b[^>]*>(.*?)</p:txBody>").unwrap());

    let mut shapes = Vec::new();
    for sp_cap in sp_re.captures_iter(xml) {
        let sp_xml = &sp_cap[1];
        let placeholder_type = ph_re.captures(sp_xml).map(|ph_cap| {
            ph_type_re
                .captures(&ph_cap[1])
                .map(|c| c[1].to_string())
                .unwrap_or_else(|| "body".to_string())
        });

        let Some(tx_cap) = tx_re.captures(sp_xml) else {
            continue;
        };
        let paragraphs = extract_paragraphs_from_tx_body(&tx_cap[1]);
        if !paragraphs.is_empty() {
            shapes.push(ExtractedShape {
                placeholder_type,
                paragraphs,
            });
        }
    }
    shapes
}

fn is_counter_badge(text: &str) -> bool {
    static BADGE_RE: OnceLock<Regex> = OnceLock::new();
    let re = BADGE_RE.get_or_init(|| Regex::new(r"^(?:#|0)?\d{1,2}[.)]?$").unwrap());
    re.is_match(text.trim())
}

/// Đường dẫn các slide theo đúng thứ tự trình chiếu trong presentation.xml.
pub(crate) fn ordered_slide_paths<'a>(
    pres_xml: &str,
    pres_rels: &str,
    entry_names: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut ordered_slide_paths: Vec<String> = Vec::new();
    {
        static SLD_LST_RE: OnceLock<Regex> = OnceLock::new();
        static SLD_ID_RE: OnceLock<Regex> = OnceLock::new();
        let sld_lst_re = SLD_LST_RE
            .get_or_init(|| Regex::new(r"(?s)<p:sldIdLst\b[^>]*>(.*?)</p:sldIdLst>").unwrap());
        let sld_id_re =
            SLD_ID_RE.get_or_init(|| Regex::new(r#"<p:sldId\b[^>]*?\br:id="([^"]+)"[^>]*/?>"#).unwrap());

        let rel_map = parse_relationships(pres_rels);
        if let Some(lst_cap) = sld_lst_re.captures(pres_xml) {
            for id_cap in sld_id_re.captures_iter(&lst_cap[1]) {
                if let Some(target) = rel_map.get(&id_cap[1]) {
                    ordered_slide_paths.push(resolve_zip_path("ppt/presentation.xml", target));
                }
            }
        }
    }

    if ordered_slide_paths.is_empty() {
        static SLIDE_FILE_RE: OnceLock<Regex> = OnceLock::new();
        let slide_re =
            SLIDE_FILE_RE.get_or_init(|| Regex::new(r"^ppt/slides/slide(\d+)\.xml$").unwrap());

        let mut numbered: Vec<(usize, String)> = entry_names
            .filter_map(|k| {
                slide_re.captures(k).and_then(|c| {
                    c[1].parse::<usize>()
                        .ok()
                        .map(|num| (num, k.to_string()))
                })
            })
            .collect();
        numbered.sort_by_key(|(num, _)| *num);
        ordered_slide_paths = numbered.into_iter().map(|(_, p)| p).collect();
    }
    ordered_slide_paths
}

pub fn parse_pptx_bytes(bytes: &[u8]) -> Result<Vec<RawSlide>, String> {
    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader).map_err(|e| format!("INVALID_PPTX_ZIP: {}", e))?;

    let mut entries: HashMap<String, String> = HashMap::new();
    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let name = file.name().to_string();
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let mut content = String::new();
            if file.read_to_string(&mut content).is_ok() {
                entries.insert(name, content);
            }
        }
    }

    let ordered_slide_paths = ordered_slide_paths(
        entries.get("ppt/presentation.xml").map_or("", String::as_str),
        entries
            .get("ppt/_rels/presentation.xml.rels")
            .map_or("", String::as_str),
        entries.keys().map(String::as_str),
    );

    let ignored_slide_ph: HashSet<&str> = ["sldNum", "dt", "ftr", "hdr"].into_iter().collect();
    let ignored_notes_ph: HashSet<&str> =
        ["sldImg", "sldNum", "dt", "ftr", "hdr"].into_iter().collect();

    let mut slides = Vec::with_capacity(ordered_slide_paths.len());
    for (idx, slide_path) in ordered_slide_paths.iter().enumerate() {
        let slide_index = idx + 1;
        let slide_xml = entries
            .get(slide_path)
            .map(String::as_str)
            .unwrap_or_default();
        let slide_shapes = extract_shapes(slide_xml);

        let mut title = String::new();
        let mut raw_body_lines: Vec<String> = Vec::new();

        for shape in slide_shapes {
            let paragraphs: Vec<String> = shape.paragraphs.iter().map(paragraph_text).collect();
            if let Some(ref ph) = shape.placeholder_type {
                if ignored_slide_ph.contains(ph.as_str()) {
                    continue;
                }
            }
            let is_title_ph = matches!(
                shape.placeholder_type.as_deref(),
                Some("title") | Some("ctrTitle")
            );
            if title.is_empty() && is_title_ph {
                let candidate = paragraphs.join(" ").trim().to_string();
                if !candidate.is_empty() && !is_counter_badge(&candidate) {
                    title = candidate;
                }
            } else {
                raw_body_lines.extend(paragraphs);
            }
        }

        let substantive: Vec<String> = raw_body_lines
            .iter()
            .filter(|l| !is_counter_badge(l))
            .cloned()
            .collect();
        let mut body_lines = if !substantive.is_empty() {
            substantive
        } else {
            raw_body_lines
        };

        if title.is_empty() && !body_lines.is_empty() {
            title = body_lines.remove(0);
        }
        if title.is_empty() {
            title = format!("Slide {}", slide_index);
        }
        body_lines.truncate(6);

        let slide_file_name = posix_basename(slide_path);
        let slide_dir = posix_dirname(slide_path);
        let slide_rels_path = if slide_dir.is_empty() {
            format!("_rels/{}.rels", slide_file_name)
        } else {
            format!("{}/_rels/{}.rels", slide_dir, slide_file_name)
        };

        let mut notes = String::new();
        let mut note_paragraphs = Vec::new();
        if let Some(slide_rels_xml) = entries.get(&slide_rels_path) {
            if let Some(notes_target) =
                find_relationship_by_type_suffix(slide_rels_xml, "/notesSlide")
            {
                let notes_path = resolve_zip_path(slide_path, &notes_target);
                if let Some(notes_xml) = entries.get(&notes_path) {
                    let note_shapes = extract_shapes(notes_xml);
                    for shape in note_shapes {
                        if let Some(ref ph) = shape.placeholder_type {
                            if ignored_notes_ph.contains(ph.as_str()) {
                                continue;
                            }
                        }
                        note_paragraphs.extend(shape.paragraphs);
                    }
                    notes = note_paragraphs
                        .iter()
                        .map(paragraph_text)
                        .collect::<Vec<_>>()
                        .join("\n\n");
                }
            }
        }

        // Trạng thái được phát lại mỗi lần chuyển slide nên không gửi kèm bản trùng với `notes`
        let has_formatting = note_paragraphs
            .iter()
            .any(|p| p.list.is_some() || p.runs.iter().any(|r| r.bold));
        if !has_formatting {
            note_paragraphs.clear();
        }

        slides.push(RawSlide {
            index: slide_index,
            title,
            body_lines,
            notes,
            note_paragraphs,
        });
    }

    Ok(slides)
}
