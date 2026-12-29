//! Dựng slide .pptx thành SVG gần với bản gốc (nền, hình, ảnh, bảng, chữ) mà không cần PowerPoint.
//! Hiệu ứng, biểu đồ và SmartArt không được dựng; biểu đồ/SmartArt hiện thành khung có nhãn.

use crate::i18n::Lang;
use crate::pptx_parser::{
    find_relationship_by_type_suffix, ordered_slide_paths, parse_relationships, posix_basename,
    posix_dirname, resolve_zip_path,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::io::{Read, Seek};
use zip::ZipArchive;

const EMU_PER_PT: f64 = 12700.0;
const MAX_XML_BYTES: u64 = 24 * 1024 * 1024;
const MAX_MEDIA_BYTES: u64 = 16 * 1024 * 1024;
const MAX_GROUP_DEPTH: usize = 24;

type N<'a> = Node<'a, 'a>;

fn child<'a>(n: N<'a>, name: &str) -> Option<N<'a>> {
    n.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn path<'a>(n: N<'a>, names: &[&str]) -> Option<N<'a>> {
    names.iter().try_fold(n, |cur, name| child(cur, name))
}

fn num(n: N, attr: &str) -> Option<f64> {
    n.attribute(attr)?.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn flag(n: N, attr: &str) -> Option<bool> {
    n.attribute(attr).map(|v| v == "1" || v == "true")
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' => {}
            c => out.push(c),
        }
    }
    out
}

fn read_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, cap: u64) -> Option<Vec<u8>> {
    let file = zip.by_name(name).ok()?;
    let mut buf = Vec::new();
    file.take(cap + 1).read_to_end(&mut buf).ok()?;
    (buf.len() as u64 <= cap).then_some(buf)
}

fn read_xml<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<String> {
    String::from_utf8(read_entry(zip, name, MAX_XML_BYTES)?).ok()
}

fn rels_path(part: &str) -> String {
    format!("{}/_rels/{}.rels", posix_dirname(part), posix_basename(part))
}

/// Một part XML (slide / layout / master) kèm ảnh mà nó tham chiếu, đã mã hóa thành data URI.
#[derive(Default)]
struct Part {
    path: String,
    xml: String,
    rels_xml: String,
    media: HashMap<String, String>,
}

fn load_part<R: Read + Seek>(zip: &mut ZipArchive<R>, part_path: &str) -> Option<Part> {
    let xml = read_xml(zip, part_path)?;
    let rels_xml = read_xml(zip, &rels_path(part_path)).unwrap_or_default();
    let mut media = HashMap::new();
    for (id, target) in parse_relationships(&rels_xml) {
        let mime = match target.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("gif") => "image/gif",
            Some("webp") => "image/webp",
            Some("bmp") => "image/bmp",
            Some("svg") => "image/svg+xml",
            _ => continue,
        };
        if !xml.contains(&format!("\"{}\"", id)) {
            continue;
        }
        if let Some(bytes) = read_entry(zip, &resolve_zip_path(part_path, &target), MAX_MEDIA_BYTES) {
            media.insert(id, format!("data:{};base64,{}", mime, STANDARD.encode(bytes)));
        }
    }
    Some(Part {
        path: part_path.to_string(),
        xml,
        rels_xml,
        media,
    })
}

fn load_related<R: Read + Seek>(zip: &mut ZipArchive<R>, from: &Part, kind: &str) -> Option<Part> {
    let target = find_relationship_by_type_suffix(&from.rels_xml, kind)?;
    load_part(zip, &resolve_zip_path(&from.path, &target))
}

// ---------------------------------------------------------------------------
// Màu
// ---------------------------------------------------------------------------
#[derive(Clone, Copy)]
struct Rgba(f64, f64, f64, f64);

impl Rgba {
    fn hex(s: &str) -> Option<Self> {
        if s.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Rgba(
            ((v >> 16) & 255) as f64 / 255.0,
            ((v >> 8) & 255) as f64 / 255.0,
            (v & 255) as f64 / 255.0,
            1.0,
        ))
    }

    fn css(self) -> String {
        let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        if self.3 >= 0.999 {
            format!("#{:02x}{:02x}{:02x}", c(self.0), c(self.1), c(self.2))
        } else {
            format!("rgba({},{},{},{:.3})", c(self.0), c(self.1), c(self.2), self.3.max(0.0))
        }
    }

    fn map_luminance(self, f: impl Fn(f64) -> f64) -> Self {
        let (r, g, b) = (self.0, self.1, self.2);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let l = (max + min) / 2.0;
        let d = max - min;
        let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        let l2 = f(l).clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l2 - 1.0).abs()) * s;
        let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
        let m = l2 - c / 2.0;
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Rgba(r + m, g + m, b + m, self.3)
    }
}

#[derive(Clone, Copy)]
struct Map {
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
}

#[derive(Clone, Copy)]
struct Frame {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rot: f64,
    flip_h: bool,
    flip_v: bool,
}

fn frame_of(xfrm: N, m: Map) -> Option<Frame> {
    let off = child(xfrm, "off")?;
    let ext = child(xfrm, "ext")?;
    Some(Frame {
        x: num(off, "x")? * m.sx + m.tx,
        y: num(off, "y")? * m.sy + m.ty,
        w: (num(ext, "cx")? * m.sx).abs(),
        h: (num(ext, "cy")? * m.sy).abs(),
        rot: num(xfrm, "rot").unwrap_or(0.0) / 60000.0,
        flip_h: flag(xfrm, "flipH").unwrap_or(false),
        flip_v: flag(xfrm, "flipV").unwrap_or(false),
    })
}

struct Ctx<'a> {
    slide: N<'a>,
    layout: Option<N<'a>>,
    master: Option<N<'a>>,
    theme: Option<N<'a>>,
    presentation: Option<N<'a>>,
    lang: Lang,
    defs: String,
    next_id: usize,
}

/// Các tầng kiểu chữ theo thứ tự ưu tiên: mỗi phần tử là node chứa `lvl1pPr`…`lvl9pPr`.
struct TextStyle<'a> {
    levels: Vec<N<'a>>,
    default_color: Option<Rgba>,
    bold: bool,
}

impl<'a> Ctx<'a> {
    fn scheme_color(&self, name: &str) -> Option<Rgba> {
        let mapped = self
            .master
            .and_then(|m| child(m, "clrMap"))
            .and_then(|m| m.attribute(name))
            .unwrap_or(match name {
                "tx1" => "dk1",
                "tx2" => "dk2",
                "bg1" => "lt1",
                "bg2" => "lt2",
                other => other,
            });
        let node = path(self.theme?, &["themeElements", "clrScheme", mapped])?;
        let c = node.first_element_child()?;
        Rgba::hex(c.attribute("lastClr").or_else(|| c.attribute("val"))?)
    }

    /// `holder` là node chứa trực tiếp srgbClr / schemeClr / … ; `ph` thay cho màu `phClr`.
    fn color(&self, holder: N, ph: Option<Rgba>) -> Option<Rgba> {
        let c = holder
            .children()
            .find(|c| c.is_element() && c.tag_name().name().ends_with("Clr"))?;
        let val = c.attribute("val").unwrap_or("");
        let mut out = match c.tag_name().name() {
            "srgbClr" => Rgba::hex(val)?,
            "sysClr" => Rgba::hex(c.attribute("lastClr").unwrap_or("000000"))?,
            "schemeClr" if val == "phClr" => ph?,
            "schemeClr" => self.scheme_color(val)?,
            "prstClr" => match val {
                "white" => Rgba(1.0, 1.0, 1.0, 1.0),
                "red" => Rgba(1.0, 0.0, 0.0, 1.0),
                "green" => Rgba(0.0, 0.5, 0.0, 1.0),
                "blue" => Rgba(0.0, 0.0, 1.0, 1.0),
                "yellow" => Rgba(1.0, 1.0, 0.0, 1.0),
                "gray" => Rgba(0.5, 0.5, 0.5, 1.0),
                _ => Rgba(0.0, 0.0, 0.0, 1.0),
            },
            _ => return None,
        };
        for md in c.children().filter(Node::is_element) {
            let v = num(md, "val").unwrap_or(100000.0) / 100000.0;
            out = match md.tag_name().name() {
                "alpha" => Rgba(out.0, out.1, out.2, v),
                "lumMod" => out.map_luminance(|l| l * v),
                "lumOff" => out.map_luminance(|l| l + v),
                "shade" => Rgba(out.0 * v, out.1 * v, out.2 * v, out.3),
                "tint" => {
                    let t = |c: f64| c * v + (1.0 - v);
                    Rgba(t(out.0), t(out.1), t(out.2), out.3)
                }
                _ => out,
            };
        }
        Some(out)
    }

    fn id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{}{}", prefix, self.next_id)
    }

    /// Trả về giá trị `fill`; `None` nếu node không khai báo kiểu tô nào.
    fn fill(&mut self, props: N, media: &HashMap<String, String>, ph: Option<Rgba>) -> Option<String> {
        for n in props.children().filter(Node::is_element) {
            match n.tag_name().name() {
                "noFill" => return Some("none".into()),
                "solidFill" => return Some(self.color(n, ph).map_or("none".into(), Rgba::css)),
                "pattFill" => {
                    return child(n, "fgClr").and_then(|f| self.color(f, ph)).map(Rgba::css)
                }
                "gradFill" => {
                    let mut stops: Vec<(f64, Rgba)> = child(n, "gsLst")?
                        .children()
                        .filter(Node::is_element)
                        .filter_map(|g| Some((num(g, "pos")? / 1000.0, self.color(g, ph)?)))
                        .collect();
                    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let stops: String = stops
                        .iter()
                        .map(|(p, c)| format!(r#"<stop offset="{}%" stop-color="{}"/>"#, p, c.css()))
                        .collect();
                    let id = self.id("g");
                    if child(n, "path").is_some() {
                        self.defs += &format!(r#"<radialGradient id="{id}">{stops}</radialGradient>"#);
                    } else {
                        let a = child(n, "lin").and_then(|l| num(l, "ang")).unwrap_or(0.0) / 60000.0;
                        let (s, c) = a.to_radians().sin_cos();
                        self.defs += &format!(
                            r#"<linearGradient id="{id}" x1="{:.4}" y1="{:.4}" x2="{:.4}" y2="{:.4}">{stops}</linearGradient>"#,
                            0.5 - c / 2.0, 0.5 - s / 2.0, 0.5 + c / 2.0, 0.5 + s / 2.0
                        );
                    }
                    return Some(format!("url(#{id})"));
                }
                "blipFill" => {
                    let uri = blip_uri(n, media)?;
                    let id = self.id("p");
                    self.defs += &format!(
                        r#"<pattern id="{id}" width="1" height="1" patternContentUnits="objectBoundingBox"><image width="1" height="1" preserveAspectRatio="none" href="{uri}"/></pattern>"#
                    );
                    return Some(format!("url(#{id})"));
                }
                _ => {}
            }
        }
        None
    }

    fn stroke(&mut self, sp_pr: Option<N>, style: Option<N>, media: &HashMap<String, String>) -> String {
        let ln = sp_pr.and_then(|p| child(p, "ln"));
        let style_ref = style
            .and_then(|s| child(s, "lnRef"))
            .filter(|r| num(*r, "idx").unwrap_or(0.0) > 0.0);
        let from_ln = ln.and_then(|l| self.fill(l, media, None));
        let paint = match from_ln.or_else(|| style_ref.and_then(|r| self.color(r, None)).map(Rgba::css)) {
            Some(p) if p != "none" => p,
            _ => return r#" stroke="none""#.into(),
        };
        let w = ln.and_then(|l| num(l, "w")).unwrap_or(9525.0) / EMU_PER_PT;
        let dash = ln
            .and_then(|l| child(l, "prstDash"))
            .and_then(|d| d.attribute("val"))
            .map(|v| match v {
                "solid" => String::new(),
                "dot" | "sysDot" => format!(r#" stroke-dasharray="{w:.2} {w:.2}""#),
                _ => format!(r#" stroke-dasharray="{:.2} {:.2}""#, w * 4.0, w * 3.0),
            })
            .unwrap_or_default();
        format!(r#" stroke="{paint}" stroke-width="{w:.2}"{dash}"#)
    }

    // -----------------------------------------------------------------------
    // Chữ
    // -----------------------------------------------------------------------
    fn font(&self, typeface: &str) -> String {
        let resolved = match typeface {
            t if t.starts_with("+mj") || t.starts_with("+mn") => {
                let kind = if t.starts_with("+mj") { "majorFont" } else { "minorFont" };
                self.theme
                    .and_then(|th| path(th, &["themeElements", "fontScheme", kind, "latin"]))
                    .and_then(|l| l.attribute("typeface"))
                    .unwrap_or("")
            }
            t => t,
        };
        let clean: String = resolved
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .collect();
        let low = clean.to_lowercase();
        let generic = if ["mono", "courier", "consolas", "code"].iter().any(|k| low.contains(k)) {
            "ui-monospace,Menlo,monospace"
        } else if ["times", "georgia", "garamond", "cambria", "serif"].iter().any(|k| low.contains(k))
            && !low.contains("sans")
        {
            "Georgia,serif"
        } else {
            "-apple-system,'Segoe UI',Roboto,sans-serif"
        };
        if clean.is_empty() {
            generic.into()
        } else {
            format!("'{clean}',{generic}")
        }
    }

    fn run_css(&self, chain: &[N], scale: f64, st: &TextStyle) -> String {
        let attr = |a: &str| chain.iter().find_map(|r| r.attribute(a));
        let size = attr("sz").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1800.0) / 100.0 * scale;
        let color = chain
            .iter()
            .find_map(|r| {
                child(*r, "solidFill").and_then(|f| self.color(f, None)).or_else(|| {
                    // Chữ tô gradient: lấy màu của điểm đầu
                    path(*r, &["gradFill", "gsLst", "gs"]).and_then(|g| self.color(g, None))
                })
            })
            .or(st.default_color)
            .or_else(|| self.scheme_color("tx1"))
            .unwrap_or(Rgba(0.0, 0.0, 0.0, 1.0));
        let face = chain
            .iter()
            .find_map(|r| child(*r, "latin").and_then(|l| l.attribute("typeface")))
            .unwrap_or("+mn-lt");
        let on = |a: &str| attr(a).map(|v| v == "1" || v == "true");
        let mut css = format!(
            "font-size:{:.2}px;color:{};font-family:{}",
            size,
            color.css(),
            self.font(face)
        );
        if on("b").unwrap_or(st.bold) {
            css += ";font-weight:700";
        }
        if on("i").unwrap_or(false) {
            css += ";font-style:italic";
        }
        if attr("u").is_some_and(|v| v != "none") {
            css += ";text-decoration:underline";
        } else if attr("strike").is_some_and(|v| v != "noStrike") {
            css += ";text-decoration:line-through";
        }
        if attr("cap") == Some("all") {
            css += ";text-transform:uppercase";
        }
        if let Some(b) = attr("baseline").and_then(|v| v.parse::<f64>().ok()).filter(|b| *b != 0.0) {
            css += &format!(
                ";font-size:{:.2}px;vertical-align:{}",
                size * 0.66,
                if b > 0.0 { "super" } else { "sub" }
            );
        }
        if let Some(sp) = attr("spc").and_then(|v| v.parse::<f64>().ok()) {
            css += &format!(";letter-spacing:{:.2}px", sp / 100.0);
        }
        css
    }

    fn paragraphs(&self, tx_body: N, st: &TextStyle) -> String {
        let autofit = path(tx_body, &["bodyPr", "normAutofit"]);
        let pct = |a| autofit.and_then(|n| num(n, a)).map(|v| v / 100000.0);
        let scale = pct("fontScale").unwrap_or(1.0);
        let line_cut = pct("lnSpcReduction").unwrap_or(0.0);
        let mut counters = [0usize; 9];
        let mut html = String::new();

        for p in tx_body.children().filter(|c| c.tag_name().name() == "p") {
            let ppr = child(p, "pPr");
            let lvl = ppr.and_then(|n| num(n, "lvl")).unwrap_or(0.0).clamp(0.0, 8.0) as usize;
            let lvl_name = format!("lvl{}pPr", lvl + 1);
            let mut pchain: Vec<N> = ppr.into_iter().collect();
            pchain.extend(st.levels.iter().filter_map(|l| child(*l, &lvl_name)));
            let defaults: Vec<N> = pchain.iter().filter_map(|n| child(*n, "defRPr")).collect();
            let css_for = |r: Option<N>| {
                let mut c: Vec<N> = r.into_iter().collect();
                c.extend(defaults.iter().copied());
                self.run_css(&c, scale, st)
            };
            let pattr = |a: &str| pchain.iter().find_map(|n| num(*n, a));
            let spacing = |name: &str| pchain.iter().find_map(|n| child(*n, name));

            let mut runs = String::new();
            let mut first_rpr = None;
            for r in p.children().filter(Node::is_element) {
                match r.tag_name().name() {
                    "r" | "fld" => {
                        let rpr = child(r, "rPr");
                        first_rpr = first_rpr.or(rpr);
                        let text = child(r, "t").and_then(|t| t.text()).unwrap_or("");
                        runs += &format!(r#"<span style="{}">{}</span>"#, css_for(rpr), esc(text));
                    }
                    "br" => runs += "<br/>",
                    _ => {}
                }
            }
            let has_text = !runs.is_empty();
            if !has_text {
                runs = format!(r#"<span style="{}">&#160;</span>"#, css_for(child(p, "endParaRPr")));
            }

            let mar = pattr("marL").unwrap_or(0.0) / EMU_PER_PT;
            let indent = pattr("indent").unwrap_or(0.0) / EMU_PER_PT;
            let bullet = pchain.iter().find_map(|n| {
                n.children()
                    .find(|c| matches!(c.tag_name().name(), "buNone" | "buChar" | "buAutoNum"))
            });
            let marker = bullet.filter(|_| has_text).and_then(|b| match b.tag_name().name() {
                // Ký tự vùng Private Use (Wingdings…) không có trên điện thoại
                "buChar" => b.attribute("char").map(|c| {
                    if c.chars().any(|ch| ('\u{e000}'..='\u{f8ff}').contains(&ch)) || c == "§" {
                        "•".to_string()
                    } else {
                        c.to_string()
                    }
                }),
                "buAutoNum" => {
                    if counters[lvl] == 0 {
                        counters[lvl] = num(b, "startAt").unwrap_or(1.0).clamp(1.0, 9999.0) as usize;
                    } else {
                        counters[lvl] += 1;
                    }
                    Some(format!("{}.", counters[lvl]))
                }
                _ => None,
            });
            if bullet.map(|b| b.tag_name().name()) != Some("buAutoNum") {
                counters[lvl] = 0;
            }
            counters[lvl + 1..].fill(0);
            if let Some(mk) = marker {
                let color = pchain
                    .iter()
                    .find_map(|n| child(*n, "buClr").and_then(|c| self.color(c, None)))
                    .map(|c| format!(";color:{}", c.css()))
                    .unwrap_or_default();
                runs = format!(
                    r#"<span style="display:inline-block;text-indent:0;min-width:{:.2}px;{}{}">{}</span>{}"#,
                    (-indent).max(0.0),
                    css_for(first_rpr),
                    color,
                    esc(&mk),
                    runs
                );
            }

            let line = spacing("lnSpc").and_then(|s| s.first_element_child()).map_or_else(
                || format!("{:.3}", 1.2 * (1.0 - line_cut)),
                |s| {
                    let v = num(s, "val").unwrap_or(100000.0);
                    if s.tag_name().name() == "spcPts" {
                        format!("{:.2}px", v / 100.0 * scale)
                    } else {
                        format!("{:.3}", 1.2 * (v / 100000.0 - line_cut).max(0.5))
                    }
                },
            );
            let gap = |name: &str| {
                spacing(name)
                    .and_then(|s| s.first_element_child())
                    .map(|s| {
                        let v = num(s, "val").unwrap_or(0.0);
                        if s.tag_name().name() == "spcPts" {
                            v / 100.0 * scale
                        } else {
                            let sz = defaults.iter().find_map(|d| num(*d, "sz")).unwrap_or(1800.0);
                            v / 100000.0 * sz / 100.0 * scale
                        }
                    })
                    .unwrap_or(0.0)
            };
            let align = match pchain.iter().find_map(|n| n.attribute("algn")) {
                Some("ctr") => "center",
                Some("r") => "right",
                Some("just" | "dist") => "justify",
                _ => "left",
            };
            let before = if html.is_empty() { 0.0 } else { gap("spcBef") };
            // font-size:0 để khoảng trống giữa các span không làm giãn dòng theo cỡ chữ mặc định
            html += &format!(
                r#"<div style="text-align:{align};line-height:{line};margin:{before:.2}px 0 {:.2}px 0;padding-left:{mar:.2}px;text-indent:{indent:.2}px;font-size:1px">{runs}</div>"#,
                gap("spcAft")
            );
        }
        html
    }

    fn text_box(&self, tx_body: N, inherited: &[N], f: Frame, st: &TextStyle) -> String {
        if !tx_body
            .descendants()
            .any(|n| n.tag_name().name() == "t" && n.text().is_some_and(|t| !t.trim().is_empty()))
        {
            return String::new();
        }
        let props: Vec<N> = child(tx_body, "bodyPr")
            .into_iter()
            .chain(inherited.iter().copied())
            .collect();
        let attr = |a: &str| props.iter().find_map(|b| b.attribute(a));
        let inset = |a: &str, d: f64| attr(a).and_then(|v| v.parse().ok()).unwrap_or(d) / EMU_PER_PT;
        let justify = match attr("anchor") {
            Some("ctr") => "center",
            Some("b") => "flex-end",
            _ => "flex-start",
        };
        let wrap = if attr("wrap") == Some("none") { "pre" } else { "pre-wrap" };
        let (w, h) = (f.w.max(1.0), f.h.max(1.0));
        format!(
            r#"<foreignObject x="{:.2}" y="{:.2}" width="{w:.2}" height="{h:.2}" style="overflow:visible"><div xmlns="http://www.w3.org/1999/xhtml" style="box-sizing:border-box;width:{w:.2}px;height:{h:.2}px;padding:{:.2}px {:.2}px {:.2}px {:.2}px;display:flex;flex-direction:column;justify-content:{justify};white-space:{wrap};overflow-wrap:break-word">{}</div></foreignObject>"#,
            f.x,
            f.y,
            inset("tIns", 45720.0),
            inset("rIns", 91440.0),
            inset("bIns", 45720.0),
            inset("lIns", 91440.0),
            self.paragraphs(tx_body, st)
        )
    }

    // -----------------------------------------------------------------------
    // Hình khối, ảnh, bảng
    // -----------------------------------------------------------------------
    fn placeholder_in(root: Option<N<'a>>, ph: N, by_idx: bool) -> Option<N<'a>> {
        let tree = path(root?, &["cSld", "spTree"])?;
        let kind = |p: N| match p.attribute("type").unwrap_or("body") {
            "ctrTitle" => "title".to_string(),
            "subTitle" | "obj" => "body".to_string(),
            t => t.to_string(),
        };
        let candidates: Vec<(N<'a>, N<'a>)> = tree
            .children()
            .filter_map(|s| Some((s, placeholder(s)?)))
            .collect();
        let idx = ph.attribute("idx").filter(|_| by_idx);
        candidates
            .iter()
            .find(|(_, c)| idx.is_some() && c.attribute("idx") == idx)
            .or_else(|| candidates.iter().find(|(_, c)| kind(*c) == kind(ph)))
            .map(|(s, _)| *s)
    }

    fn shape(&mut self, sp: N<'a>, media: &HashMap<String, String>, m: Map) -> String {
        let ph = placeholder(sp);
        let mut sources: Vec<N<'a>> = vec![sp];
        if let Some(ph) = ph {
            sources.extend(Self::placeholder_in(self.layout, ph, true));
            sources.extend(Self::placeholder_in(self.master, ph, false));
        }
        let Some(f) = sources
            .iter()
            .find_map(|s| path(*s, &["spPr", "xfrm"]).and_then(|x| frame_of(x, m)))
        else {
            return String::new();
        };
        let style = child(sp, "style");
        let sp_pr = child(sp, "spPr");

        let mut fill = sources
            .iter()
            .filter_map(|s| child(*s, "spPr"))
            .collect::<Vec<_>>()
            .into_iter()
            .find_map(|p| self.fill(p, media, None));
        if fill.is_none() {
            fill = style
                .and_then(|s| child(s, "fillRef"))
                .filter(|r| num(*r, "idx").unwrap_or(0.0) > 0.0)
                .and_then(|r| self.color(r, None))
                .map(Rgba::css);
        }
        let line_like = sp.tag_name().name() == "cxnSp";
        let fill = if line_like { "none".into() } else { fill.unwrap_or("none".into()) };
        let stroke = self.stroke(sp_pr, style, media);
        let geometry = if fill == "none" && stroke.contains(r#""none""#) {
            String::new()
        } else {
            format!(
                r#"<g{} fill="{fill}"{stroke}>{}</g>"#,
                flip_attr(f),
                geometry(sp_pr, f, line_like)
            )
        };

        let text = child(sp, "txBody").map_or(String::new(), |tx| {
            let mut levels: Vec<N> = sources
                .iter()
                .filter_map(|s| path(*s, &["txBody", "lstStyle"]))
                .collect();
            let style_name = match ph.map(|p| p.attribute("type").unwrap_or("body")) {
                Some("title" | "ctrTitle") => "titleStyle",
                Some("dt" | "ftr" | "sldNum") | None => "otherStyle",
                Some(_) => "bodyStyle",
            };
            levels.extend(self.master.and_then(|n| path(n, &["txStyles", style_name])));
            levels.extend(self.presentation.and_then(|n| child(n, "defaultTextStyle")));
            let inherited: Vec<N> = sources[1..]
                .iter()
                .filter_map(|s| path(*s, &["txBody", "bodyPr"]))
                .collect();
            let st = TextStyle {
                levels,
                default_color: style
                    .and_then(|s| child(s, "fontRef"))
                    .and_then(|r| self.color(r, None)),
                bold: false,
            };
            self.text_box(tx, &inherited, f, &st)
        });
        rotated(f, geometry + &text)
    }

    fn picture(&mut self, pic: N<'a>, media: &HashMap<String, String>, m: Map) -> String {
        let sp_pr = child(pic, "spPr");
        let own = sp_pr.and_then(|p| child(p, "xfrm")).and_then(|x| frame_of(x, m));
        let Some(f) = own.or_else(|| {
            let s = Self::placeholder_in(self.layout, placeholder(pic)?, true)?;
            frame_of(path(s, &["spPr", "xfrm"])?, m)
        }) else {
            return String::new();
        };
        let blip_fill = child(pic, "blipFill");
        let Some(uri) = blip_fill.and_then(|b| blip_uri(b, media)) else {
            return rotated(f, labeled_box(f, self.lang.slide_picture()));
        };
        let crop = |a: &str| {
            blip_fill
                .and_then(|b| child(b, "srcRect"))
                .and_then(|r| num(r, a))
                .unwrap_or(0.0)
                / 100000.0
        };
        let (l, t, r, b) = (crop("l"), crop("t"), crop("r"), crop("b"));
        let (iw, ih) = (f.w / (1.0 - l - r).max(0.01), f.h / (1.0 - t - b).max(0.01));
        let clip = self.id("c");
        self.defs += &format!(
            r#"<clipPath id="{clip}">{}</clipPath>"#,
            geometry(sp_pr, f, false)
        );
        let stroke = self.stroke(sp_pr, None, media);
        let border = if stroke.contains(r#""none""#) {
            String::new()
        } else {
            format!(r#"<g fill="none"{stroke}>{}</g>"#, geometry(sp_pr, f, false))
        };
        rotated(
            f,
            format!(
                r#"<g{}><g clip-path="url(#{clip})"><image x="{:.2}" y="{:.2}" width="{iw:.2}" height="{ih:.2}" preserveAspectRatio="none" href="{uri}"/></g>{border}</g>"#,
                flip_attr(f),
                f.x - l * iw,
                f.y - t * ih
            ),
        )
    }

    fn table(&mut self, tbl: N<'a>, f: Frame, media: &HashMap<String, String>) -> String {
        let cols: Vec<f64> = child(tbl, "tblGrid")
            .map(|g| {
                g.children()
                    .filter_map(|c| num(c, "w").map(|w| w / EMU_PER_PT))
                    .collect()
            })
            .unwrap_or_default();
        let total: f64 = cols.iter().sum::<f64>().max(1.0);
        let props = child(tbl, "tblPr");
        let styled = props.is_some_and(|p| child(p, "tableStyleId").is_some());
        let header = styled && props.and_then(|p| flag(p, "firstRow")).unwrap_or(false);
        let mut html = format!(
            r#"<table style="border-collapse:collapse;table-layout:fixed;width:{total:.2}px"><colgroup>"#
        );
        for c in &cols {
            html += &format!(r#"<col style="width:{c:.2}px"/>"#);
        }
        html += "</colgroup>";
        for (ri, tr) in tbl.children().filter(|c| c.tag_name().name() == "tr").enumerate() {
            html += &format!(
                r#"<tr style="height:{:.2}px">"#,
                num(tr, "h").unwrap_or(0.0) / EMU_PER_PT
            );
            for tc in tr.children().filter(|c| c.tag_name().name() == "tc") {
                if flag(tc, "hMerge") == Some(true) || flag(tc, "vMerge") == Some(true) {
                    continue;
                }
                let pr = child(tc, "tcPr");
                let is_head = header && ri == 0;
                let bg = pr
                    .and_then(|p| child(p, "solidFill"))
                    .and_then(|s| self.color(s, None))
                    .or_else(|| is_head.then(|| self.scheme_color("accent1")).flatten());
                let mut css = String::from("box-sizing:border-box;");
                if let Some(c) = bg {
                    css += &format!("background-color:{};", c.css());
                }
                for (tag, side) in [("lnL", "left"), ("lnR", "right"), ("lnT", "top"), ("lnB", "bottom")] {
                    let ln = pr.and_then(|p| child(p, tag));
                    let paint = ln.and_then(|l| self.fill(l, media, None));
                    let w = ln.and_then(|l| num(l, "w")).unwrap_or(12700.0) / EMU_PER_PT;
                    match paint {
                        Some(c) if c != "none" && !c.starts_with("url") => {
                            css += &format!("border-{side}:{w:.2}px solid {c};")
                        }
                        None if styled => {
                            css += &format!("border-{side}:0.5px solid rgba(128,128,128,.45);")
                        }
                        _ => {}
                    }
                }
                let ins = |a: &str, d: f64| pr.and_then(|p| num(p, a)).unwrap_or(d) / EMU_PER_PT;
                css += &format!(
                    "padding:{:.2}px {:.2}px {:.2}px {:.2}px;vertical-align:{}",
                    ins("marT", 45720.0),
                    ins("marR", 91440.0),
                    ins("marB", 45720.0),
                    ins("marL", 91440.0),
                    match pr.and_then(|p| p.attribute("anchor")) {
                        Some("ctr") => "middle",
                        Some("b") => "bottom",
                        _ => "top",
                    }
                );
                let st = TextStyle {
                    levels: self
                        .presentation
                        .and_then(|n| child(n, "defaultTextStyle"))
                        .into_iter()
                        .collect(),
                    default_color: is_head.then_some(Rgba(1.0, 1.0, 1.0, 1.0)),
                    bold: is_head,
                };
                let span = |a: &str| num(tc, a).unwrap_or(1.0).clamp(1.0, 200.0) as usize;
                html += &format!(
                    r#"<td colspan="{}" rowspan="{}" style="{css}">{}</td>"#,
                    span("gridSpan"),
                    span("rowSpan"),
                    child(tc, "txBody").map_or(String::new(), |t| self.paragraphs(t, &st))
                );
            }
            html += "</tr>";
        }
        format!(
            r#"<foreignObject x="{:.2}" y="{:.2}" width="{total:.2}" height="{:.2}" style="overflow:visible"><div xmlns="http://www.w3.org/1999/xhtml" style="white-space:pre-wrap;overflow-wrap:break-word">{html}</table></div></foreignObject>"#,
            f.x,
            f.y,
            f.h.max(1.0)
        )
    }

    fn tree(
        &mut self,
        tree: N<'a>,
        media: &HashMap<String, String>,
        m: Map,
        skip_placeholders: bool,
        depth: usize,
    ) -> String {
        if depth > MAX_GROUP_DEPTH {
            return String::new();
        }
        let mut out = String::new();
        for n in tree.children().filter(Node::is_element) {
            let hidden = n
                .first_element_child()
                .and_then(|nv| child(nv, "cNvPr"))
                .and_then(|c| flag(c, "hidden"))
                .unwrap_or(false);
            if hidden || (skip_placeholders && placeholder(n).is_some()) {
                continue;
            }
            out += &match n.tag_name().name() {
                "sp" | "cxnSp" => self.shape(n, media, m),
                "pic" => self.picture(n, media, m),
                "grpSp" => {
                    let xfrm = path(n, &["grpSpPr", "xfrm"]);
                    let Some((x, f)) = xfrm.and_then(|x| Some((x, frame_of(x, m)?))) else {
                        out += &self.tree(n, media, m, skip_placeholders, depth + 1);
                        continue;
                    };
                    let get = |tag, a, d| child(x, tag).and_then(|c| num(c, a)).unwrap_or(d);
                    let (cw, ch) = (get("chExt", "cx", 0.0), get("chExt", "cy", 0.0));
                    let sx = if cw > 0.0 { f.w / cw } else { m.sx };
                    let sy = if ch > 0.0 { f.h / ch } else { m.sy };
                    let inner = Map {
                        sx,
                        sy,
                        tx: f.x - get("chOff", "x", 0.0) * sx,
                        ty: f.y - get("chOff", "y", 0.0) * sy,
                    };
                    let body = self.tree(n, media, inner, skip_placeholders, depth + 1);
                    rotated(f, format!("<g{}>{body}</g>", flip_attr(f)))
                }
                "graphicFrame" => {
                    let Some(f) = child(n, "xfrm").and_then(|x| frame_of(x, m)) else {
                        continue;
                    };
                    let data = path(n, &["graphic", "graphicData"]);
                    if let Some(tbl) = data.and_then(|d| child(d, "tbl")) {
                        self.table(tbl, f, media)
                    } else if let Some(pic) = data
                        .and_then(|d| d.descendants().find(|c| c.tag_name().name() == "pic"))
                    {
                        self.picture(pic, media, m)
                    } else {
                        let uri = data.and_then(|d| d.attribute("uri")).unwrap_or("");
                        labeled_box(
                            f,
                            if uri.contains("chart") {
                                self.lang.slide_chart()
                            } else if uri.contains("diagram") {
                                "SmartArt"
                            } else {
                                self.lang.slide_embedded_object()
                            },
                        )
                    }
                }
                "AlternateContent" => {
                    match child(n, "Fallback")
                        .filter(|f| f.first_element_child().is_some())
                        .or_else(|| child(n, "Choice"))
                    {
                        Some(c) => self.tree(c, media, m, skip_placeholders, depth + 1),
                        None => String::new(),
                    }
                }
                _ => String::new(),
            };
        }
        out
    }

    fn background(&mut self, layers: &[(N<'a>, &HashMap<String, String>)]) -> String {
        for (root, media) in layers {
            let Some(bg) = path(*root, &["cSld", "bg"]) else {
                continue;
            };
            let fill = if let Some(pr) = child(bg, "bgPr") {
                self.fill(pr, media, None)
            } else {
                child(bg, "bgRef").and_then(|r| self.color(r, None)).map(Rgba::css)
            };
            if let Some(f) = fill.filter(|f| f != "none") {
                return f;
            }
        }
        "#ffffff".into()
    }
}

fn placeholder(sp: N) -> Option<N> {
    path(sp.first_element_child()?, &["nvPr", "ph"])
}

fn blip_uri(blip_fill: N, media: &HashMap<String, String>) -> Option<String> {
    let blip = child(blip_fill, "blip")?;
    blip.attributes()
        .find(|a| a.name() == "embed")
        .and_then(|a| media.get(a.value()))
        .or_else(|| {
            // Ảnh gốc là EMF/WMF nhưng có bản SVG kèm theo
            blip.descendants()
                .filter(|n| n.tag_name().name() == "svgBlip")
                .flat_map(|n| n.attributes())
                .find_map(|a| media.get(a.value()))
        })
        .cloned()
}

fn rotated(f: Frame, body: String) -> String {
    if f.rot == 0.0 || body.is_empty() {
        return body;
    }
    format!(
        r#"<g transform="rotate({:.3} {:.2} {:.2})">{body}</g>"#,
        f.rot,
        f.x + f.w / 2.0,
        f.y + f.h / 2.0
    )
}

fn flip_attr(f: Frame) -> String {
    if !f.flip_h && !f.flip_v {
        return String::new();
    }
    let (sx, sy) = (if f.flip_h { -1 } else { 1 }, if f.flip_v { -1 } else { 1 });
    format!(
        r#" transform="translate({:.2} {:.2}) scale({sx} {sy})""#,
        if f.flip_h { 2.0 * f.x + f.w } else { 0.0 },
        if f.flip_v { 2.0 * f.y + f.h } else { 0.0 }
    )
}

fn labeled_box(f: Frame, label: &str) -> String {
    format!(
        r##"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="#8080801f" stroke="#808080" stroke-dasharray="6 4"/><text x="{:.2}" y="{:.2}" text-anchor="middle" font-family="sans-serif" font-size="16" fill="#808080">{label}</text>"##,
        f.x, f.y, f.w, f.h, f.x + f.w / 2.0, f.y + f.h / 2.0
    )
}

fn geometry(sp_pr: Option<N>, f: Frame, line_like: bool) -> String {
    let (x, y, w, h) = (f.x, f.y, f.w, f.h);
    if let Some(paths) = sp_pr.and_then(|p| path(p, &["custGeom", "pathLst"])) {
        let d: String = paths
            .children()
            .filter(Node::is_element)
            .map(|p| custom_path(p, f))
            .collect();
        return format!(r#"<path fill-rule="evenodd" d="{}"/>"#, d.trim());
    }
    let prst = sp_pr.and_then(|p| child(p, "prstGeom"));
    let name = prst
        .and_then(|p| p.attribute("prst"))
        .unwrap_or(if line_like { "line" } else { "rect" });
    let adj = |i: usize, default: f64| {
        prst.and_then(|p| child(p, "avLst"))
            .and_then(|l| l.children().filter(Node::is_element).nth(i))
            .and_then(|g| g.attribute("fmla"))
            .and_then(|v| v.strip_prefix("val "))
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(default)
            / 100000.0
    };
    let poly = |pts: &[(f64, f64)]| {
        let s: Vec<String> = pts
            .iter()
            .map(|(px, py)| format!("{:.2},{:.2}", x + px * w, y + py * h))
            .collect();
        format!(r#"<polygon points="{}"/>"#, s.join(" "))
    };
    let side = w.min(h);
    match name {
        "ellipse" => format!(
            r#"<ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}"/>"#,
            x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0
        ),
        "line" | "straightConnector1" => format!(
            r#"<line x1="{x:.2}" y1="{y:.2}" x2="{:.2}" y2="{:.2}"/>"#,
            x + w, y + h
        ),
        n if n.starts_with("bentConnector") => format!(
            r#"<path fill="none" d="M{x:.2} {y:.2}H{:.2}V{:.2}H{:.2}"/>"#,
            x + w * adj(0, 50000.0), y + h, x + w
        ),
        n if n.starts_with("curvedConnector") => format!(
            r#"<path fill="none" d="M{x:.2} {y:.2}C{0:.2} {y:.2} {0:.2} {1:.2} {2:.2} {1:.2}"/>"#,
            x + w / 2.0, y + h, x + w
        ),
        "triangle" => poly(&[(adj(0, 50000.0), 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "rtTriangle" => poly(&[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        "diamond" | "flowChartDecision" => poly(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
        "rightArrow" | "leftArrow" => {
            let shaft = adj(0, 50000.0).clamp(0.0, 1.0) / 2.0;
            let neck = 1.0 - (adj(1, 50000.0) * side / w.max(0.01)).clamp(0.0, 1.0);
            let pts = [
                (0.0, 0.5 - shaft), (neck, 0.5 - shaft), (neck, 0.0), (1.0, 0.5),
                (neck, 1.0), (neck, 0.5 + shaft), (0.0, 0.5 + shaft),
            ];
            poly(&pts.map(|(a, b)| if name == "leftArrow" { (1.0 - a, b) } else { (a, b) }))
        }
        "downArrow" | "upArrow" => {
            let shaft = adj(0, 50000.0).clamp(0.0, 1.0) / 2.0;
            let neck = 1.0 - (adj(1, 50000.0) * side / h.max(0.01)).clamp(0.0, 1.0);
            let pts = [
                (0.5 - shaft, 0.0), (0.5 - shaft, neck), (0.0, neck), (0.5, 1.0),
                (1.0, neck), (0.5 + shaft, neck), (0.5 + shaft, 0.0),
            ];
            poly(&pts.map(|(a, b)| if name == "upArrow" { (a, 1.0 - b) } else { (a, b) }))
        }
        "chevron" | "homePlate" => {
            let k = (adj(0, 50000.0) * side / w.max(0.01)).clamp(0.0, 1.0);
            let notch = if name == "chevron" { k } else { 0.0 };
            poly(&[(0.0, 0.0), (1.0 - k, 0.0), (1.0, 0.5), (1.0 - k, 1.0), (0.0, 1.0), (notch, 0.5)])
        }
        _ => {
            let r = match name {
                "roundRect" => adj(0, 16667.0).clamp(0.0, 0.5) * side,
                "flowChartTerminator" => side / 2.0,
                "flowChartAlternateProcess" => side / 6.0,
                _ => 0.0,
            };
            format!(r#"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" rx="{r:.2}"/>"#)
        }
    }
}

fn custom_path(p: N, f: Frame) -> String {
    let scale = |attr: &str, size: f64| match num(p, attr) {
        Some(v) if v > 0.0 => size / v,
        _ => 1.0 / EMU_PER_PT,
    };
    let (sx, sy) = (scale("w", f.w), scale("h", f.h));
    let mut d = String::new();
    let mut cur = (0.0, 0.0);
    for cmd in p.children().filter(Node::is_element) {
        let pts: Vec<(f64, f64)> = cmd
            .children()
            .filter(|c| c.tag_name().name() == "pt")
            .map(|c| {
                (
                    f.x + num(c, "x").unwrap_or(0.0) * sx,
                    f.y + num(c, "y").unwrap_or(0.0) * sy,
                )
            })
            .collect();
        let (letter, need) = match cmd.tag_name().name() {
            "moveTo" => ("M", 1),
            "lnTo" => ("L", 1),
            "cubicBezTo" => ("C", 3),
            "quadBezTo" => ("Q", 2),
            "close" => {
                d.push('Z');
                continue;
            }
            "arcTo" => {
                let g = |a| num(cmd, a).unwrap_or(0.0);
                let (rx, ry) = (g("wR") * sx, g("hR") * sy);
                let (st, sw) = ((g("stAng") / 60000.0).to_radians(), g("swAng") / 60000.0);
                // Chia đôi để cung 360° không bị suy biến
                for i in 0..2 {
                    let half = (sw / 2.0).to_radians();
                    let a0 = st + half * i as f64;
                    let a1 = a0 + half;
                    cur = (
                        cur.0 + rx * (a1.cos() - a0.cos()),
                        cur.1 + ry * (a1.sin() - a0.sin()),
                    );
                    d += &format!(
                        "A{rx:.2} {ry:.2} 0 0 {} {:.2} {:.2}",
                        u8::from(sw > 0.0),
                        cur.0,
                        cur.1
                    );
                }
                continue;
            }
            _ => continue,
        };
        if pts.len() < need {
            continue;
        }
        d += letter;
        for (px, py) in &pts[..need] {
            d += &format!("{px:.2} {py:.2} ");
        }
        cur = pts[need - 1];
    }
    d
}

/// Dựng slide thứ `slide_index` (đếm từ 1). Trả `None` nếu tệp hỏng hoặc không có slide đó.
pub fn render_pptx_slide_svg<R: Read + Seek>(
    source: R,
    slide_index: usize,
    lang: Lang,
) -> Option<String> {
    let mut zip = ZipArchive::new(source).ok()?;
    let pres_xml = read_xml(&mut zip, "ppt/presentation.xml").unwrap_or_default();
    let pres_rels = read_xml(&mut zip, "ppt/_rels/presentation.xml.rels").unwrap_or_default();
    let names: Vec<String> = zip.file_names().map(String::from).collect();
    let order = ordered_slide_paths(&pres_xml, &pres_rels, names.iter().map(String::as_str));
    let slide = load_part(&mut zip, order.get(slide_index.checked_sub(1)?)?)?;
    let layout = load_related(&mut zip, &slide, "/slideLayout").unwrap_or_default();
    let master = load_related(&mut zip, &layout, "/slideMaster").unwrap_or_default();
    let theme = load_related(&mut zip, &master, "/theme").unwrap_or_default();

    let slide_doc = Document::parse(&slide.xml).ok()?;
    let layout_doc = Document::parse(&layout.xml).ok();
    let master_doc = Document::parse(&master.xml).ok();
    let theme_doc = Document::parse(&theme.xml).ok();
    let pres_doc = Document::parse(&pres_xml).ok();

    let size = pres_doc.as_ref().and_then(|d| child(d.root_element(), "sldSz"));
    let dim = |a, d| size.and_then(|s| num(s, a)).filter(|v| *v > 0.0).unwrap_or(d) / EMU_PER_PT;
    let (w, h) = (dim("cx", 12192000.0), dim("cy", 6858000.0));
    let unit = Map {
        sx: 1.0 / EMU_PER_PT,
        sy: 1.0 / EMU_PER_PT,
        tx: 0.0,
        ty: 0.0,
    };

    let mut ctx = Ctx {
        slide: slide_doc.root_element(),
        layout: layout_doc.as_ref().map(|d| d.root_element()),
        master: master_doc.as_ref().map(|d| d.root_element()),
        theme: theme_doc.as_ref().map(|d| d.root_element()),
        presentation: pres_doc.as_ref().map(|d| d.root_element()),
        lang,
        defs: String::new(),
        next_id: 0,
    };

    let mut layers = vec![(ctx.slide, &slide.media)];
    layers.extend(ctx.layout.map(|l| (l, &layout.media)));
    layers.extend(ctx.master.map(|m| (m, &master.media)));
    let background = ctx.background(&layers);

    // Vẽ từ dưới lên: master, layout, slide. showMasterSp="0" ẩn hình trang trí của các tầng dưới
    let mut visible = 1;
    while visible < layers.len() && flag(layers[visible - 1].0, "showMasterSp") != Some(false) {
        visible += 1;
    }
    let mut body = String::new();
    for (i, (root, media)) in layers[..visible].iter().enumerate().rev() {
        if let Some(tree) = path(*root, &["cSld", "spTree"]) {
            body += &ctx.tree(tree, media, unit, i > 0, 0);
        }
    }

    // Có chữ nhưng không vẽ được gì (thiếu tọa độ): để nơi gọi dùng bản xem trước dạng chữ
    if body.is_empty()
        && ctx.slide.descendants().any(|n| n.tag_name().name() == "t" && n.text().is_some())
    {
        return None;
    }

    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.2} {h:.2}" width="{w:.0}" height="{h:.0}" role="img" aria-label="Slide {slide_index}"><defs>{}</defs><rect width="{w:.2}" height="{h:.2}" fill="{background}"/>{body}</svg>"#,
        ctx.defs
    ))
}
