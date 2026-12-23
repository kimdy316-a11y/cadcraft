//! AutoCAD colour-dependent plot style table files (`.ctb`), read into a [`PlotStyleTable`].
//!
//! A `.ctb` file is a short text header (`PIAFILEVERSION_2.0,CTBVER1,compress`, then
//! `pmzlibcodec`), twelve bytes of checksum and sizes, then a zlib stream. The stream is text:
//! `key=value` lines and named `{ … }` blocks. `plot_style{ 0{ … } 1{ … } … }` holds one style per
//! index colour, and `custom_lineweight_table{ 0=0.00 1=0.05 … }` the lineweights (millimetres)
//! a style's `lineweight` index points into.

use cadcraft_color::Rgb;

use crate::plotstyle::{EndStyle, FillStyle, JoinStyle, PlotStyle, PlotStyleTable};

/// Largest decompressed table text accepted.
const MAX_TEXT: usize = 4 << 20;

/// AutoCAD's standard lineweights (mm), used when a file has no lineweight table.
const STANDARD_LINEWEIGHTS: [f64; 27] = [
    0.0, 0.05, 0.09, 0.10, 0.13, 0.15, 0.18, 0.20, 0.25, 0.30, 0.35, 0.40, 0.45, 0.50, 0.53, 0.60, 0.65, 0.70, 0.80, 0.90, 1.00, 1.06, 1.20, 1.40,
    1.58, 2.00, 2.11,
];

/// Read a `.ctb` file's bytes as the table `name` (such as `AF.ctb`).
pub fn table_from_ctb(name: &str, bytes: &[u8]) -> Result<PlotStyleTable, String> {
    let text = ctb_text(bytes)?;
    table_from_ctb_text(name, &text)
}

/// The text inside a `.ctb` file.
fn ctb_text(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(b"PIAFILEVERSION") {
        return Err("not an AutoCAD plot style table (.ctb) file".into());
    }
    let codec = b"pmzlibcodec";
    let after = bytes.windows(codec.len()).position(|w| w == codec).map(|i| i + codec.len());
    // The stream normally starts twelve bytes after the codec name; look a little further for a
    // zlib header if it does not.
    let mut starts: Vec<usize> = after.map(|a| a + 12).into_iter().collect();
    let from = after.unwrap_or(0);
    starts.extend((from..bytes.len().min(from + 64)).filter(|&i| bytes.get(i) == Some(&0x78)));
    for at in starts {
        let Some(stream) = bytes.get(at..) else { continue };
        if let Ok(raw) = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(stream, MAX_TEXT) {
            return Ok(String::from_utf8_lossy(&raw).into_owned());
        }
    }
    Err("the plot style table's data could not be unpacked".into())
}

/// One `key=value` line, or a block of them.
enum Node {
    Value(String, String),
    Block(String, Vec<Node>),
}

/// Parse the table text into its blocks.
fn parse(text: &str) -> Vec<Node> {
    let mut stack: Vec<(String, Vec<Node>)> = vec![(String::new(), Vec::new())];
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            if stack.len() > 1
                && let Some((key, nodes)) = stack.pop()
                && let Some(parent) = stack.last_mut()
            {
                parent.1.push(Node::Block(key, nodes));
            }
            continue;
        }
        if let Some(key) = line.strip_suffix('{') {
            if stack.len() < 8 {
                stack.push((key.trim().to_string(), Vec::new()));
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && let Some(top) = stack.last_mut()
        {
            top.1.push(Node::Value(k.trim().to_string(), unquote(v)));
        }
    }
    while stack.len() > 1 {
        if let Some((key, nodes)) = stack.pop()
            && let Some(parent) = stack.last_mut()
        {
            parent.1.push(Node::Block(key, nodes));
        }
    }
    stack.pop().map(|(_, n)| n).unwrap_or_default()
}

/// A value without the quotes around it (AutoCAD often writes only the opening one).
fn unquote(v: &str) -> String {
    let v = v.trim();
    let v = v.strip_prefix('"').unwrap_or(v);
    v.strip_suffix('"').unwrap_or(v).to_string()
}

fn value<'a>(nodes: &'a [Node], key: &str) -> Option<&'a str> {
    nodes.iter().find_map(|n| match n {
        Node::Value(k, v) if k.eq_ignore_ascii_case(key) => Some(v.as_str()),
        _ => None,
    })
}

fn block<'a>(nodes: &'a [Node], key: &str) -> Option<&'a [Node]> {
    nodes.iter().find_map(|n| match n {
        Node::Block(k, b) if k.eq_ignore_ascii_case(key) => Some(b.as_slice()),
        _ => None,
    })
}

/// The table described by a `.ctb` file's unpacked text.
pub fn table_from_ctb_text(name: &str, text: &str) -> Result<PlotStyleTable, String> {
    let top = parse(text);
    let styles = block(&top, "plot_style").ok_or("the file holds no plot styles")?;
    let lineweights: Vec<f64> = match block(&top, "custom_lineweight_table") {
        Some(t) => {
            let mut v: Vec<(usize, f64)> = t
                .iter()
                .filter_map(|n| match n {
                    Node::Value(k, v) => Some((k.parse().ok()?, v.parse().ok()?)),
                    Node::Block(..) => None,
                })
                .collect();
            v.sort_by_key(|(i, _)| *i);
            v.into_iter().map(|(_, w)| w).collect()
        }
        None => STANDARD_LINEWEIGHTS.to_vec(),
    };
    let description = value(&top, "description").unwrap_or_default().to_string();
    let mut found: Vec<Option<PlotStyle>> = vec![None; 255];
    for n in styles {
        let Node::Block(k, fields) = n else { continue };
        let Some(i) = k.trim().parse::<usize>().ok().filter(|i| *i < 255) else { continue };
        if let Some(slot) = found.get_mut(i) {
            *slot = Some(style(fields, &lineweights));
        }
    }
    let mut t = PlotStyleTable::color_dependent(name, &description, |aci| found.get(usize::from(aci).saturating_sub(1)).cloned().flatten());
    t.description = description;
    Ok(t)
}

/// One style block.
fn style(f: &[Node], lineweights: &[f64]) -> PlotStyle {
    let int = |k: &str| value(f, k).and_then(|v| v.trim().parse::<i64>().ok());
    let mut s = PlotStyle::object("");
    s.description = value(f, "description").unwrap_or_default().to_string();
    // The colour: 0xC3FFFFFF (top byte C3, all ones below) is "use object colour"; otherwise the
    // low 24 bits are the RGB to print with.
    if let Some(c) = int("color") {
        let c = c as u32;
        if c != 0xC3FF_FFFF && c & 0x00FF_FFFF != 0x00FF_FFFF || c >> 24 == 0xC2 {
            s.color = Some(Rgb((c >> 16) as u8, (c >> 8) as u8, c as u8));
        }
    }
    let policy = int("color_policy").unwrap_or(1);
    s.grayscale = policy & 2 != 0;
    s.screening = int("screen").map_or(100, |v| v.clamp(0, 100) as u8);
    // 255 is "use object lineweight"; other values index the lineweight table.
    if let Some(i) = int("lineweight").filter(|i| (0..255).contains(i))
        && let Some(mm) = lineweights.get(i as usize)
    {
        s.lineweight = Some((mm * 100.0).round().clamp(0.0, 211.0) as u16);
    }
    s.end = match int("end_style") {
        Some(0) => EndStyle::Butt,
        Some(1) => EndStyle::Square,
        Some(2) => EndStyle::Round,
        Some(3) => EndStyle::Diamond,
        _ => EndStyle::Object,
    };
    s.join = match int("join_style") {
        Some(0) => JoinStyle::Miter,
        Some(1) => JoinStyle::Bevel,
        Some(2) => JoinStyle::Round,
        Some(3) => JoinStyle::Diamond,
        _ => JoinStyle::Object,
    };
    s.fill = match int("fill_style") {
        Some(64) => FillStyle::Solid,
        Some(65) => FillStyle::Checkerboard,
        Some(66) => FillStyle::Crosshatch,
        Some(67) => FillStyle::Diamonds,
        Some(68) => FillStyle::HorizontalBars,
        Some(69) => FillStyle::SlantLeft,
        Some(70) => FillStyle::SlantRight,
        Some(71) => FillStyle::SquareDots,
        Some(72) => FillStyle::VerticalBars,
        _ => FillStyle::Object,
    };
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.ctb` file as AutoCAD writes one: the header, checksum and sizes, then the zlib text.
    pub(crate) fn ctb_file(text: &str) -> Vec<u8> {
        let mut out = b"PIAFILEVERSION_2.0,CTBVER1,compress\r\npmzlibcodec".to_vec();
        let z = miniz_oxide::deflate::compress_to_vec_zlib(text.as_bytes(), 6);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(&(z.len() as u32).to_le_bytes());
        out.extend_from_slice(&z);
        out
    }

    const TEXT: &str = "description=\"Office pens\naci_table_available=TRUE\nscale_factor=1.0\nplot_style{\n 0{\n  name=\"Color_1\n  color=-1023410176\n  color_policy=5\n  screen=100\n  lineweight=9\n  end_style=4\n  join_style=5\n  fill_style=73\n }\n 1{\n  name=\"Color_2\n  color=-1006632961\n  color_policy=1\n  screen=50\n  lineweight=255\n }\n 6{\n  name=\"Color_7\n  color=-1006632961\n  color_policy=3\n  screen=100\n  lineweight=4\n  end_style=2\n }\n}\ncustom_lineweight_table{\n 0=0.00\n 1=0.05\n 2=0.09\n 3=0.10\n 4=0.13\n 5=0.15\n 6=0.18\n 7=0.20\n 8=0.25\n 9=0.30\n}\n";

    #[test]
    fn reads_colours_lineweights_and_screening() {
        let t = table_from_ctb("AF.ctb", &ctb_file(TEXT)).unwrap();
        assert_eq!(t.name, "AF.ctb");
        assert_eq!(t.description, "Office pens");
        assert!(t.is_color_dependent());
        let red = t.by_color(1).unwrap();
        assert_eq!(red.color, Some(Rgb(0, 0, 0)), "colour 1 prints black");
        assert_eq!(red.lineweight, Some(30), "index 9 is 0.30 mm");
        let yellow = t.by_color(2).unwrap();
        assert_eq!(yellow.color, None, "object colour");
        assert_eq!(yellow.lineweight, None, "object lineweight");
        assert_eq!(yellow.screening, 50);
        let white = t.by_color(7).unwrap();
        assert!(white.grayscale);
        assert_eq!(white.lineweight, Some(13));
        assert_eq!(white.end, EndStyle::Round);
        // Colours the file leaves out keep the object's properties.
        assert_eq!(t.by_color(3).unwrap().lineweight, None);
        assert_eq!(t.styles.len(), 255);
    }

    #[test]
    fn refuses_other_files() {
        assert!(table_from_ctb("x.ctb", b"hello").is_err());
        let mut broken = ctb_file(TEXT);
        broken.truncate(70);
        assert!(table_from_ctb("x.ctb", &broken).is_err());
    }
}
