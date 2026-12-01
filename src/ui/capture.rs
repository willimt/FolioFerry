use super::*;
use crate::i18n::tr;
use crate::pdf::{doc_tools::Job, selection::TextPoint};

#[derive(Default)]
pub(super) struct Crop {
    pub active: bool,
    pub start: Option<TextPoint>,
    pub end: Option<TextPoint>,
}
impl Crop {
    fn bounds(&self) -> Option<(usize, [f64; 4])> {
        let (a, b) = (self.start?, self.end?);
        (a.page == b.page).then_some((
            a.page,
            [a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)],
        ))
    }
    pub(super) fn outline(&self, page: usize, width: f32, height: f32, c: Colors) -> Option<Div> {
        let (i, [x0, y0, x1, y1]) = self.bounds()?;
        (i == page).then(|| {
            div()
                .absolute()
                .left(px(width * x0 as f32))
                .top(px(height * y0 as f32))
                .w(px(width * (x1 - x0) as f32))
                .h(px(height * (y1 - y0) as f32))
                .border_1()
                .border_color(c.accent)
                .bg(c.accent.opacity(0.12))
        })
    }
}
impl Reader {
    pub(super) fn start_crop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_document_tool(cx) {
            return;
        }
        if self.properties.permissions & 16 == 0 {
            self.message = tr("此 PDF 的权限限制了图片复制。").into();
            cx.notify();
            return;
        }
        if !self.apply_note_draft(cx) {
            return;
        }
        self.cancel_page_interaction();
        self.selection = Default::default();
        self.notes.placing = false;
        self.stop_drawing();
        self.markup.close_panel();
        self.crop = Crop {
            active: true,
            ..Default::default()
        };
        self.message = tr("拖动选择要复制的页面区域，Esc 取消。").into();
        window.focus(&self.focus);
        cx.notify();
    }
    // A single-page gesture keeps its originating sheet when crossing a gutter.
    pub(super) fn clamped_page_point(&self, page: usize, pos: Point<Pixels>) -> Option<[f32; 2]> {
        let sheet = self.layout.sheets.get(page)?;
        let cursor = pos - self.scroll.bounds().origin;
        let pan = self.scroll.offset();
        let left = sheet.screen_left(self.viewport_width, -f32::from(pan.x));
        Some([
            ((f32::from(cursor.x) - left) / sheet.width).clamp(0., 1.),
            ((f32::from(cursor.y - pan.y) - sheet.top) / sheet.height).clamp(0., 1.),
        ])
    }
    pub(super) fn move_crop(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(start) = self.crop.start
            && let Some([x, y]) = self.clamped_page_point(start.page, point)
        {
            let end = TextPoint {
                page: start.page,
                x: x.into(),
                y: y.into(),
            };
            if self.crop.end != Some(end) {
                self.crop.end = Some(end);
                cx.notify();
            }
        }
    }
    pub(super) fn finish_crop(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        self.move_crop(point, cx);
        let crop = std::mem::take(&mut self.crop);
        if let Some((page, bounds)) = crop.bounds()
            && bounds[2] > bounds[0]
            && bounds[3] > bounds[1]
        {
            self.run_tool(Job::Region { page, bounds }, true, cx);
        } else {
            self.message = tr("已取消区域截图。").into();
            cx.notify();
        }
    }
}
