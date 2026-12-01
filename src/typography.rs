use gpui::{Window, px};
mod picker;
pub(crate) use picker::pick;

pub(crate) const UI_MIN: i32 = 8;
pub(crate) const UI_MAX: i32 = 16;

pub(crate) fn apply_size(window: &mut Window, points: f32) {
    window.set_rem_size(px(points * (96. / 72.) * (16. / 13.)));
}
