use super::{TemplateData, Vertex, tools::normalize};
use crate::i18n::tr;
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
pub(super) fn outline(text: &str) -> Result<TemplateData, String> {
    if text.is_empty() || text.chars().count() > 256 {
        return Err(tr("文本框请输入 1 到 256 个字符。").into());
    }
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
    let faces: Vec<_> = fonts
        .iter()
        .filter_map(|v| Face::parse(v, 0).ok())
        .collect();
    let mut g = Glyphs {
        paths: vec![],
        x: 0.,
        baseline: 0.,
        scale: 1.,
    };
    for c in text.chars() {
        if c == '\n' {
            g.x = 0.;
            g.baseline += 28.;
            continue;
        }
        let Some((face, id)) = faces
            .iter()
            .find_map(|face| face.glyph_index(c).map(|id| (face, id)))
        else {
            return Err(crate::tr_format!(
                "系统字体缺少字符“{c}”的字形。",
                "The system font has no glyph for “{c}”."
            ));
        };
        g.scale = 20. / f32::from(face.units_per_em());
        let advance =
            f32::from(face.glyph_hor_advance(id).unwrap_or(face.units_per_em())) * g.scale;
        if g.x + advance > 480. {
            g.x = 0.;
            g.baseline += 28.;
        }
        face.outline_glyph(id, &mut g);
        g.x += advance;
    }
    g.paths.retain(|p| p.len() > 1);
    normalize(g.paths).ok_or_else(|| tr("没有可显示的文字。").into())
}
