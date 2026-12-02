use super::*;

pub(super) fn section(reader: &Reader, colors: Colors, cx: &Context<Reader>) -> Div {
    let mut choices = choice_group(colors);
    for (label, color) in [
        ("黄色", HighlightColor::Yellow),
        ("绿色", HighlightColor::Green),
        ("粉色", HighlightColor::Pink),
    ] {
        choices = choices.child(
            color_choice(
                label,
                color == reader.prefs.highlight_color,
                color.rgb(),
                colors,
            )
            .on_click(cx.listener(move |reader, _, _, cx| {
                reader.set_preference(cx, |p| p.highlight_color = color);
            })),
        );
    }
    let mut pens = choice_group(colors);
    for (i, label) in ["墨黑", "朱红", "靛蓝", "松绿"].into_iter().enumerate() {
        pens = pens.child(
            color_choice(
                label,
                reader.prefs.pen_color == i,
                crate::ui::markup::INKS[i],
                colors,
            )
            .on_click(
                cx.listener(move |reader, _, _, cx| reader.set_preference(cx, |p| p.pen_color = i)),
            ),
        );
    }
    let mut weights = choice_group(colors);
    for (label, thick) in [("细线", false), ("粗线", true)] {
        weights = weights.child(
            choice_style(label, reader.prefs.thick_pen == thick, colors)
                .gap(px(5.))
                .child(
                    div()
                        .w(px(12.))
                        .h(px(if thick { 3. } else { 1. }))
                        .rounded_full()
                        .bg(rgb(colors.text)),
                )
                .on_click(cx.listener(move |reader, _, _, cx| {
                    reader.set_preference(cx, |p| p.thick_pen = thick)
                })),
        );
    }
    let mut slots = choice_group(colors);
    for (i, label) in ["签名一", "签名二", "签名三"].into_iter().enumerate() {
        slots = slots.child(choice(
            label,
            reader.prefs.signature_slot == i,
            colors,
            cx,
            move |r, cx| {
                if r.prefs.signature_slot == i {
                    return;
                }
                r.set_preference(cx, |p| p.signature_slot = i);
                if r.prefs.signature_slot == i {
                    r.preview_signature(cx);
                }
            },
        ));
    }
    let mut actions = div()
        .flex()
        .flex_wrap()
        .gap_2()
        .child(button("清空画板", false, colors, cx, |r, cx| {
            r.clear_signature_pad(cx)
        }))
        .child(button("保存签名", true, colors, cx, |r, cx| {
            r.store_signature(cx)
        }));
    if reader.has_saved_signature() {
        actions = actions
            .child(button("载入签名", false, colors, cx, |r, cx| {
                r.preview_signature(cx)
            }))
            .child(button("删除签名", false, colors, cx, |r, cx| {
                r.remove_signature(cx)
            }));
    }
    div()
        .flex()
        .flex_col()
        .child(section_label("标记工具", colors))
        .child(row(colors, "默认高亮颜色", "用于下一次添加的文字高亮。").child(choices))
        .child(row(colors, "画笔颜色", "用于笔迹、图形和文字标记线。").child(pens))
        .child(row(colors, "画笔线宽", "用于笔迹和图形边框。").child(weights))
        .child(section_label("手写签名", colors))
        .child(row(colors, "签名位置", "选择一个签名位，在画板上书写并保存。").child(slots))
        .child(div().pt_3().child(reader.signature_pad(cx)))
        .child(div().mt_2().child(actions))
}
