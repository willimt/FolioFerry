use super::*;
use crate::find_input::FindInput;

pub(super) struct Prompt {
    path: PathBuf,
    input: Entity<FindInput>,
    retry: bool,
    focus_next: bool,
}
impl Prompt {
    pub(super) fn focus(&self, w: &mut Window, cx: &App) {
        w.focus(&self.input.focus_handle(cx));
    }
    pub(super) fn new(path: PathBuf, retry: bool, cx: &mut Context<Reader>) -> Self {
        Self {
            path,
            input: cx.new(|cx| FindInput::field(String::new(), "文档密码", true, cx)),
            retry,
            focus_next: true,
        }
    }
}
impl Reader {
    fn unlock_pdf(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.unlock.take() else {
            return;
        };
        let password = prompt.input.read(cx).value().to_owned();
        w.focus(&self.focus);
        self.start_open_with_password(prompt.path, Some(password), cx);
    }
    pub(super) fn unlock_key(
        &mut self,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(prompt) = &self.unlock else {
            return false;
        };
        if event.keystroke.modifiers.control
            && matches!(event.keystroke.key.as_str(), "tab" | "w" | "o")
        {
            return false;
        }
        if prompt.input.read(cx).is_composing() {
            return true;
        }
        match event.keystroke.key.as_str() {
            "enter" => self.unlock_pdf(w, cx),
            "escape" => cx.emit(TabRequest::Close),
            _ => return true,
        }
        cx.stop_propagation();
        w.prevent_default();
        true
    }
    pub(super) fn unlock_card(
        &mut self,
        c: Colors,
        w: &mut Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let prompt = self.unlock.as_mut()?;
        if prompt.focus_next {
            prompt.focus_next = false;
            w.focus(&prompt.input.focus_handle(cx));
        }
        let input = prompt.input.clone();
        let name = prompt.path.file_name()?.to_string_lossy().into_owned();
        let caption = if prompt.retry {
            "密码错误，请重新输入。".to_owned()
        } else {
            format!("打开 {name} 需要密码。")
        };
        Some(
            div()
                .absolute()
                .top(px(header::HEIGHT + self.tab_height()))
                .left_0()
                .right_0()
                .bottom_0()
                .occlude()
                .bg(c.canvas)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(346.))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .bg(c.paper)
                        .border_1()
                        .border_color(c.line)
                        .rounded_md()
                        .child(div().text_lg().child("解锁 PDF"))
                        .child(div().text_sm().text_color(c.muted).child(caption))
                        .child(
                            div()
                                .px_2()
                                .border_1()
                                .border_color(c.accent)
                                .rounded_sm()
                                .child(input),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(self.button(
                                    "cancel-password",
                                    "取消",
                                    c,
                                    false,
                                    |_, _, cx| cx.emit(TabRequest::Close),
                                    cx,
                                ))
                                .child(self.button(
                                    "confirm-password",
                                    "解锁",
                                    c,
                                    true,
                                    Self::unlock_pdf,
                                    cx,
                                )),
                        ),
                ),
        )
    }
}
