use super::Vertex;
use crate::i18n::tr;
use gpui::{TextRun, WindowTextSystem, WrappedLine, black, font, px};
use std::{path::PathBuf, sync::OnceLock};
use ttf_parser::{Face, OutlineBuilder};

struct Glyphs {
    paths: Vec<Vec<Vertex>>,
    x: f32,
    baseline: f32,
    scale: f32,
}
impl Glyphs {
    fn point(&self, x: f32, y: f32) -> Vertex {
        [self.x + x * self.scale, self.baseline - y * self.scale]
    }
    fn last(&self) -> Vertex {
        *self.paths.last().unwrap().last().unwrap()
    }
    fn push(&mut self, v: Vertex) {
        self.paths.last_mut().unwrap().push(v);
    }
}
impl OutlineBuilder for Glyphs {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.paths.push(vec![p]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.push(self.point(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let a = self.last();
        let b = self.point(x1, y1);
        let c = self.point(x, y);
        for i in 1..=6 {
            let t = i as f32 / 6.;
            let s = 1. - t;
            self.push(std::array::from_fn(|j| {
                s * s * a[j] + 2. * s * t * b[j] + t * t * c[j]
            }));
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let a = self.last();
        let b = self.point(x1, y1);
        let c = self.point(x2, y2);
        let d = self.point(x, y);
        for i in 1..=8 {
            let t = i as f32 / 8.;
            let s = 1. - t;
            self.push(std::array::from_fn(|j| {
                s * s * s * a[j] + 3. * s * s * t * b[j] + 3. * s * t * t * c[j] + t * t * t * d[j]
            }));
        }
    }
    fn close(&mut self) {
        let first = self.paths.last().unwrap()[0];
        self.push(first);
    }
}
pub(super) const LINE_SPACING: f32 = 1.4;

pub(super) fn layout(
    text: &str,
    family: &str,
    size: f32,
    width: f32,
    shaper: &WindowTextSystem,
) -> Result<Vec<WrappedLine>, String> {
    if text.is_empty() || text.chars().count() > 256 {
        return Err(tr("文本框请输入 1 到 256 个字符。").into());
    }
    let run = TextRun {
        len: text.len(),
        font: font(family.to_owned()),
        color: black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    shaper
        .shape_text(
            text.to_owned().into(),
            px(size),
            &[run],
            Some(px(width)),
            None,
        )
        .map(|lines| lines.into_vec())
        .map_err(|e| e.to_string())
}

pub(super) fn height(lines: &[WrappedLine], size: f32) -> f32 {
    lines
        .iter()
        .map(|line| f32::from(line.size(px(size * LINE_SPACING)).height))
        .sum()
}

pub(super) fn outline(
    lines: &[WrappedLine],
    family: &str,
    size: f32,
) -> Result<Vec<Vec<Vertex>>, String> {
    static FONTS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let folder =
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
                .join("Fonts");
        ["msyh.ttc", "segoeui.ttf", "simsun.ttc"]
            .iter()
            .filter_map(|name| std::fs::read(folder.join(name)).ok())
            .collect()
    });
    // The legacy fallback stack already starts with the default typeface.
    // It also works on installations without the optional Chinese fonts.
    let selected = (family != crate::pdf::graphics::DEFAULT_TEXT_FAMILY)
        .then(|| super::font::face_data(family))
        .transpose()?;
    let faces: Vec<_> = selected
        .as_ref()
        .and_then(|data| Face::parse(&data.0, data.1).ok())
        .into_iter()
        .chain(fonts.iter().filter_map(|v| Face::parse(v, 0).ok()))
        .collect();
    let mut g = Glyphs {
        paths: vec![],
        x: 0.,
        baseline: 0.,
        scale: 1.,
    };
    let line_height = size * LINE_SPACING;
    let mut y = 0.;
    for line in lines {
        let mut wraps = line
            .wrap_boundaries()
            .iter()
            .map(|boundary| &line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix])
            .peekable();
        let mut line_start_x = 0.;
        g.baseline = y + (line_height + f32::from(line.ascent() - line.descent())) * 0.5;
        for (ix, c) in line.text.char_indices() {
            if wraps.peek().is_some_and(|glyph| glyph.index == ix) {
                line_start_x = f32::from(wraps.next().unwrap().position.x);
                g.baseline += line_height;
            }
            if c.is_whitespace() {
                continue;
            }
            let missing = || {
                crate::tr_format!(
                    "系统字体缺少字符“{c}”的字形。",
                    "The system font has no glyph for “{c}”."
                )
            };
            let (face, id) = faces
                .iter()
                .find_map(|face| face.glyph_index(c).map(|id| (face, id)))
                .ok_or_else(missing)?;
            g.x = f32::from(line.unwrapped_layout.x_for_index(ix)) - line_start_x;
            g.scale = size / f32::from(face.units_per_em());
            face.outline_glyph(id, &mut g).ok_or_else(missing)?;
        }
        y += f32::from(line.size(px(line_height)).height);
    }
    g.paths.retain(|p| p.len() > 1);
    if g.paths.is_empty() {
        return Err(tr("没有可显示的文字。").into());
    }
    Ok(g.paths)
}
