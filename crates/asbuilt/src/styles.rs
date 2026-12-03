//! Cell highlights read from the xlsx parts, since calamine exposes values only.
//! The sheet authors mark meaning with colour (red rows "will not work", yellow "didn't map out").

use std::collections::HashMap;
use std::io::{Read, Seek};

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::model::Highlight;

/// (row one-based, column zero-based) to highlight, per sheet name.
pub type Highlights = HashMap<String, HashMap<(u32, u16), Highlight>>;

const RED: &str = "FFFF0000";
const YELLOW: &str = "FFFFFF00";

pub fn read<R: Read + Seek>(reader: R) -> Result<Highlights, String> {
    let mut zip = zip::ZipArchive::new(reader).map_err(|e| e.to_string())?;
    let styles = cell_style_highlights(&part(&mut zip, "xl/styles.xml")?)?;
    let rels = relationships(&part(&mut zip, "xl/_rels/workbook.xml.rels")?)?;
    let mut out = Highlights::new();
    for (name, rel_id) in sheet_rel_ids(&part(&mut zip, "xl/workbook.xml")?)? {
        let Some(target) = rels.get(&rel_id) else {
            return Err(format!("sheet {name} has no relationship {rel_id}"));
        };
        let path = match target.strip_prefix('/') {
            Some(abs) => abs.to_string(),
            None => format!("xl/{target}"),
        };
        let cells = sheet_highlights(&part(&mut zip, &path)?, &styles)?;
        out.insert(name, cells);
    }
    Ok(out)
}

fn part<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> Result<String, String> {
    let mut file = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut text = String::new();
    file.read_to_string(&mut text)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(text)
}

fn attr(e: &BytesStart, key: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .and_then(|a| {
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.into_owned())
        })
}

/// Walks the XML and hands every start or empty element to `visit` with its depth path.
fn walk(xml: &str, mut visit: impl FnMut(&[String], &BytesStart, bool)) -> Result<(), String> {
    let mut reader = Reader::from_str(xml);
    let mut path: Vec<String> = Vec::new();
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                visit(&path, &e, false);
                path.push(e.local_name().as_ref().to_string());
            }
            Event::Empty(e) => visit(&path, &e, true),
            Event::End(_) => {
                path.pop();
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

/// Highlight for each cellXfs index, from its font colour and solid fill colour.
fn cell_style_highlights(xml: &str) -> Result<Vec<Option<Highlight>>, String> {
    let mut font_red: Vec<bool> = Vec::new();
    let mut fill_kind: Vec<Option<Highlight>> = Vec::new();
    let mut xfs: Vec<Option<Highlight>> = Vec::new();
    let mut solid = false;
    walk(xml, |path, e, _| {
        let name = e.local_name();
        let parent = path.last().map(String::as_str);
        match (parent, name.as_ref()) {
            (Some("fonts"), "font") => font_red.push(false),
            (Some("font"), "color") => {
                if attr(e, "rgb").as_deref() == Some(RED)
                    && let Some(last) = font_red.last_mut()
                {
                    *last = true;
                }
            }
            (Some("fills"), "fill") => fill_kind.push(None),
            (Some("fill"), "patternFill") => {
                solid = attr(e, "patternType").as_deref() == Some("solid");
            }
            (Some("patternFill"), "fgColor") if solid => {
                let kind = match attr(e, "rgb").as_deref() {
                    Some(RED) => Some(Highlight::RedFill),
                    Some(YELLOW) => Some(Highlight::YellowFill),
                    _ => None,
                };
                if let Some(last) = fill_kind.last_mut() {
                    *last = kind;
                }
            }
            (Some("cellXfs"), "xf") => {
                let font = attr(e, "fontId").and_then(|v| v.parse::<usize>().ok());
                let fill = attr(e, "fillId").and_then(|v| v.parse::<usize>().ok());
                let from_fill = fill.and_then(|i| fill_kind.get(i).copied().flatten());
                let from_font = font
                    .filter(|i| font_red.get(*i).copied().unwrap_or(false))
                    .map(|_| Highlight::RedText);
                xfs.push(from_fill.or(from_font));
            }
            _ => {}
        }
    })?;
    Ok(xfs)
}

fn relationships(xml: &str) -> Result<HashMap<String, String>, String> {
    let mut out = HashMap::new();
    walk(xml, |_, e, _| {
        if e.local_name().as_ref() == "Relationship"
            && let (Some(id), Some(target)) = (attr(e, "Id"), attr(e, "Target"))
        {
            out.insert(id, target);
        }
    })?;
    Ok(out)
}

fn sheet_rel_ids(xml: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    walk(xml, |_, e, _| {
        if e.local_name().as_ref() == "sheet"
            && let (Some(name), Some(id)) = (attr(e, "name"), attr(e, "r:id"))
        {
            out.push((name, id));
        }
    })?;
    Ok(out)
}

fn sheet_highlights(
    xml: &str,
    styles: &[Option<Highlight>],
) -> Result<HashMap<(u32, u16), Highlight>, String> {
    let mut out = HashMap::new();
    walk(xml, |_, e, _| {
        if e.local_name().as_ref() != "c" {
            return;
        }
        let style = attr(e, "s").and_then(|v| v.parse::<usize>().ok());
        let Some(highlight) = style.and_then(|s| styles.get(s).copied().flatten()) else {
            return;
        };
        if let Some(pos) = attr(e, "r").and_then(|r| cell_ref(&r)) {
            out.insert(pos, highlight);
        }
    })?;
    Ok(out)
}

/// "E158" to (158, 4).
pub fn cell_ref(r: &str) -> Option<(u32, u16)> {
    let split = r.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = r.split_at(split);
    if letters.is_empty() {
        return None;
    }
    let mut col: u32 = 0;
    for ch in letters.chars() {
        if !ch.is_ascii_uppercase() {
            return None;
        }
        col = col * 26 + (ch as u32 - 'A' as u32 + 1);
    }
    Some((digits.parse().ok()?, u16::try_from(col - 1).ok()?))
}
