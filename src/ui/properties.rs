use super::*;
impl Reader {
    pub(super) fn show_properties(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.path.as_ref() else {
            return;
        };
        let p = &self.properties;
        let mut lines = vec![
            path.display().to_string(),
            format!(
                "PDF {} · {} 页 · {:.2} MiB",
                p.version,
                self.count,
                p.bytes as f64 / 1048576.
            ),
        ];
        if let Some((width, height)) = self.sizes.get(self.page) {
            lines.push(format!(
                "当前页面　{:.1} × {:.1} mm",
                width * 25.4 / 72.,
                height * 25.4 / 72.
            ));
        }
        for (label, value) in [
            ("标题", &p.title),
            ("作者", &p.author),
            ("主题", &p.subject),
            ("创建工具", &p.creator),
            ("生成程序", &p.producer),
        ] {
            if !value.is_empty() {
                lines.push(format!(
                    "{label}　{}",
                    value.chars().take(400).collect::<String>()
                ));
            }
        }
        if p.encrypted {
            lines.push("加密文档".into());
            for (label, bit) in [
                ("打印", 4),
                ("复制文本", 16),
                ("批注", 32),
                ("填写表单", 256),
            ] {
                lines.push(format!(
                    "{label}　{}",
                    if p.permissions & bit != 0 {
                        "允许"
                    } else {
                        "受限"
                    }
                ));
            }
        }
        let response = w.prompt(
            PromptLevel::Info,
            "文档属性",
            Some(&lines.join("\n")),
            &[PromptButton::ok("确定")],
            cx,
        );
        cx.spawn(async move |_, _| {
            let _ = response.await;
        })
        .detach();
    }
}
