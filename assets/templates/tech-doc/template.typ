// =====================================================================
// 现代技术文档 (Claude 出版社编辑部美学风格)
// 暖纸底色 · 轻量衬线阅读体 · 无衬线结构层级 · 深色代码块 · 克制赤陶点缀
// =====================================================================

// ------------------------------ 字体 ---------------------------------
// 衬线负责"读"（正文、封面主标题、目录主标题、一级标题、引文）
// 无衬线负责"用"（二/三/四级标题、章节编号、表格、页眉页脚、目录条目、提示框标题）
#let F-SERIF = ("Georgia", "Noto Serif CJK SC", "STSong", "SimSun")
#let F-SANS = ("Segoe UI", "Noto Sans CJK SC", "Microsoft YaHei", "DengXian")
#let F-MONO = ("Consolas", "Noto Sans CJK SC", "Microsoft YaHei", "DengXian")

// ------------------------------ 色彩令牌 ------------------------------
#let C-PAPER = rgb("#FAF9F5")       // 象牙暖纸画布
#let C-CARD = rgb("#F5F0E8")        // 浅卡片面（明度分层，不靠投影）
#let C-CARD-DEEP = rgb("#EFE9DE")   // 行内代码浅石底
#let C-DARK = rgb("#181715")        // 深色代码面（"书房里的一块黑板"）
#let C-DARK-BORDER = rgb("#2C2A26")
#let C-DARK-INK = rgb("#EFECE6")
#let C-INK = rgb("#141413")         // 暖墨主文字
#let C-SECOND = rgb("#3D3D3A")      // 次级暖炭灰
#let C-MUTED = rgb("#6C6A64")       // 弱化暖灰（编号、注脚、页眉页脚、辅助标注）
#let C-RULE = rgb("#E6DFD8")        // 奶油色细分隔线（几乎融化在暖纸中）
#let C-RULE-STRONG = rgb("#D6CFC6")
#let C-ACCENT = rgb("#D97757")      // 官方赤陶色（克制、"电压"式点缀）
#let C-ACCENT-INK = rgb("#B85838")  // 深赤陶（高对比小字备用）

// ------------------------------ 图形与代码主题 -------------------------
// 放射状手写感星芒标记（赤陶点缀）
#let CLAUDE-MARK = image(
  bytes("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='24' height='24'><g stroke='#D97757' stroke-width='1.65' stroke-linecap='round'><line x1='12' y1='2.5' x2='12' y2='21.5'/><line x1='2.5' y1='12' x2='21.5' y2='12'/><line x1='5.3' y1='5.3' x2='18.7' y2='18.7'/><line x1='18.7' y1='5.3' x2='5.3' y2='18.7'/></g><circle cx='12' cy='12' r='2.1' fill='#D97757'/></svg>"),
  format: "svg",
  width: 14pt,
)

// 自包含深色代码块语法高亮主题（#181715 暖黑底 + 柔灰/赤陶/鼠尾草/琥珀高亮）
#let CLAUDE-DARK-THEME = bytes("<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>name</key><string>ClaudeDark</string><key>settings</key><array><dict><key>settings</key><dict><key>background</key><string>#181715</string><key>foreground</key><string>#EFECE6</string></dict></dict><dict><key>scope</key><string>comment, punctuation.definition.comment</string><key>settings</key><dict><key>foreground</key><string>#8C877E</string></dict></dict><dict><key>scope</key><string>keyword, storage, storage.type, storage.modifier, keyword.operator.logical</string><key>settings</key><dict><key>foreground</key><string>#E0896A</string></dict></dict><dict><key>scope</key><string>string, punctuation.definition.string, constant.other.symbol</string><key>settings</key><dict><key>foreground</key><string>#A8C49A</string></dict></dict><dict><key>scope</key><string>entity.name.type, entity.name.struct, entity.name.enum, support.type, support.class</string><key>settings</key><dict><key>foreground</key><string>#E5C890</string></dict></dict><dict><key>scope</key><string>entity.name.function, support.function, variable.function</string><key>settings</key><dict><key>foreground</key><string>#DFB08A</string></dict></dict><dict><key>scope</key><string>constant.numeric, constant.language, constant.character</string><key>settings</key><dict><key>foreground</key><string>#D4A373</string></dict></dict><dict><key>scope</key><string>support.type.property-name, entity.name.tag, meta.object-literal.key</string><key>settings</key><dict><key>foreground</key><string>#C7BFAF</string></dict></dict><dict><key>scope</key><string>variable.parameter, variable.other</string><key>settings</key><dict><key>foreground</key><string>#EFECE6</string></dict></dict></array></dict></plist>")

// ------------------------------ 提示框 -------------------------------
#let callout(kind: "note", title: none, body) = {
  // 低饱和自然色系；赤陶色只出现在真正需要醒目强调的 important 中
  let palette = (
    note: (rgb("#5B7894"), rgb("#F2F4F5"), "说明"),
    tip: (rgb("#537A5E"), rgb("#F1F4F0"), "提示"),
    important: (rgb("#D97757"), rgb("#F9F1EC"), "重要"),
    warning: (rgb("#B47D2E"), rgb("#F8F3E8"), "注意"),
    caution: (rgb("#B34B3E"), rgb("#F8EFED"), "警告"),
  )
  let (accent, bg, label) = palette.at(kind, default: palette.at("note"))
  if title != none { label = title }
  block(
    width: 100%, above: 14pt, below: 16pt, breakable: true,
    fill: bg,
    stroke: (
      left: 2.5pt + accent,
      top: 0.5pt + C-RULE,
      right: 0.5pt + C-RULE,
      bottom: 0.5pt + C-RULE,
    ),
    radius: (right: 6pt),
    inset: (left: 15pt, right: 13pt, y: 11pt),
    {
      set par(leading: 0.85em, spacing: 0.75em, justify: false)
      block(
        above: 0pt, below: 5pt, sticky: true,
        text(font: F-SANS, weight: "semibold", size: 9.5pt, fill: accent)[#label],
      )
      set text(font: F-SERIF, size: 9.6pt, fill: C-SECOND)
      body
    },
  )
}

// ------------------------------ 主版式 -------------------------------
#let doc(
  title: [],
  subtitle: [],
  author: [],
  date: [],
  show-cover: true,
  show-toc: true,
  toc-depth: 3,
  body,
) = {
  set document(title: title)
  // 窄栏阅读版心（约 38–40 字/行），两侧留白充足
  set page(
    paper: "a4",
    fill: C-PAPER,
    margin: (top: 2.7cm, bottom: 2.5cm, x: 2.9cm),
    header: context {
      if show-cover or counter(page).get().first() > 1 {
        set text(font: F-SANS, size: 8pt, fill: C-MUTED)
        set par(justify: false)
        stack(
          spacing: 6pt,
          grid(columns: (1fr, auto), align: (left, right), title, subtitle),
          line(length: 100%, stroke: 0.45pt + C-RULE),
        )
      }
    },
    footer: context {
      set text(font: F-SANS, size: 8pt, fill: C-MUTED)
      set par(justify: false)
      stack(
        spacing: 6pt,
        line(length: 100%, stroke: 0.45pt + C-RULE),
        grid(
          columns: (1fr, auto),
          align: (left, right),
          date,
          [#text(fill: C-SECOND, weight: "medium")[#counter(page).display()]
            #h(3pt)/#h(3pt)#counter(page).final().first()],
        ),
      )
    },
  )

  set text(font: F-SERIF, size: 10.2pt, fill: C-INK, lang: "zh", region: "cn")
  set par(leading: 0.98em, spacing: 1.35em, justify: true, first-line-indent: 0pt)
  set heading(numbering: "1.1")
  // 链接：正文色加细赤陶下划线（路标，而非广告）
  show link: it => underline(stroke: 0.65pt + C-ACCENT.transparentize(20%), offset: 2.5pt, text(fill: C-INK, it))
  show strong: set text(fill: C-INK, weight: "semibold")
  show emph: it => text(font: ("Georgia", "KaiTi", ..F-SERIF), style: "italic", fill: C-SECOND, it.body)
  show line.where(length: 100%): it => if it.stroke == 0.5pt + luma(180) {
    block(above: 14pt, below: 14pt, line(length: 100%, stroke: 0.55pt + C-RULE))
  } else {
    it
  }

  // 注脚小字、弱色，细分隔线收束
  set footnote.entry(
    separator: line(length: 28%, stroke: 0.45pt + C-RULE),
    clearance: 10pt,
  )
  show footnote.entry: set text(font: F-SANS, size: 8.5pt, fill: C-MUTED)

  // ------------------------------ 标题（靠字号、字重与明度建立层级） --------
  show heading: it => {
    let lvl = it.level
    let num = if it.numbering != none { counter(heading).display(it.numbering) }
    if lvl == 1 {
      block(
        width: 100%, above: 34pt, below: 14pt, sticky: true,
        inset: (bottom: 8pt), stroke: (bottom: 0.5pt + C-RULE), {
          set text(font: F-SERIF, size: 18pt, weight: "regular", tracking: -0.015em, fill: C-INK)
          set par(leading: 0.5em, justify: false)
          if num != none {
            text(font: F-SANS, size: 10.5pt, weight: "medium", fill: C-MUTED)[#num]
            h(10pt)
          }
          it.body
        })
    } else if lvl == 2 {
      block(width: 100%, above: 24pt, below: 10pt, sticky: true, {
        set text(font: F-SANS, size: 12.5pt, weight: "medium", fill: C-INK)
        set par(leading: 0.45em, justify: false)
        if num != none { text(fill: C-MUTED, weight: "regular")[#num]; h(8pt) }
        it.body
      })
    } else if lvl == 3 {
      block(width: 100%, above: 18pt, below: 8pt, sticky: true, {
        set text(font: F-SANS, size: 10.8pt, weight: "medium", fill: C-SECOND)
        set par(leading: 0.45em, justify: false)
        if num != none { text(fill: C-MUTED, weight: "regular")[#num]; h(7pt) }
        it.body
      })
    } else {
      block(width: 100%, above: 14pt, below: 6pt, sticky: true, {
        set text(font: F-SANS, size: 10pt, weight: "regular", fill: C-MUTED)
        set par(leading: 0.45em, justify: false)
        if num != none { text(fill: C-MUTED)[#num]; h(6pt) }
        it.body
      })
    }
  }

  // ------------------------------ 代码 --------------------------------
  // 行内代码：浅石底小片，平实不刺眼
  show raw.where(block: false): it => box(
    fill: C-CARD-DEEP,
    inset: (x: 4pt), outset: (y: 2.2pt), radius: 3.5pt,
    text(font: F-MONO, size: 8.8pt, fill: C-SECOND, it),
  )
  // 块级代码：#181715 深色黑板面 + 自包含深色语法高亮主题
  show raw.where(block: true): set raw(theme: CLAUDE-DARK-THEME)
  show raw.where(block: true): it => block(
    width: 100%, above: 14pt, below: 16pt, breakable: true,
    fill: C-DARK, stroke: 0.5pt + C-DARK-BORDER, radius: 8pt,
    inset: (x: 16pt, y: 13pt),
    {
      set par(leading: 0.68em, spacing: 0pt, justify: false)
      set text(font: F-MONO, size: 8.8pt, fill: C-DARK-INK)
      it
    },
  )

  // ------------------------------ 引用 --------------------------------
  show quote.where(block: true): it => block(
    width: 100%, above: 14pt, below: 16pt, breakable: true,
    fill: C-CARD,
    stroke: (left: 2pt + rgb("#C8BFB4")),
    radius: (right: 6pt),
    inset: (left: 15pt, right: 13pt, y: 10pt),
    {
      set text(font: F-SERIF, size: 9.8pt, fill: C-SECOND)
      set par(leading: 0.9em, spacing: 0.75em)
      it.body
    },
  )

  // ------------------------------ 表格（细线、暖灰表头、不画满格重边框） ------
  set table.cell(breakable: false)
  set table.hline(stroke: 0.6pt + C-RULE-STRONG)
  set table(
    inset: (x: 9pt, y: 7pt),
    stroke: (x, y) => (
      top: if y == 0 { 0.8pt + C-SECOND } else { none },
      bottom: if y == 0 { 0.6pt + C-RULE-STRONG } else { 0.45pt + C-RULE },
    ),
    fill: (x, y) => if y == 0 { C-CARD } else { none },
  )
  show table: it => {
    set text(font: F-SANS, size: 9.2pt, fill: C-SECOND)
    set par(leading: 0.75em, spacing: 0pt, justify: false)
    show table.cell.where(y: 0): set text(weight: "medium", fill: C-INK)
    block(width: 100%, above: 14pt, below: 18pt, breakable: true, it)
  }

  // ------------------------------ 列表 --------------------------------
  set list(indent: 0.35em, body-indent: 0.65em, marker: (
    text(fill: C-MUTED)[•], text(fill: C-MUTED)[◦], text(fill: C-MUTED)[–]))
  set enum(indent: 0.35em, body-indent: 0.65em, numbering: n => text(font: F-SANS, fill: C-MUTED, weight: "medium")[#n.])
  show list: set par(spacing: 0.85em)
  show enum: set par(spacing: 0.85em)

  // ------------------------------ 封面 --------------------------------
  if show-cover {
    page(margin: 0pt, fill: C-PAPER, header: none, footer: none)[
      #set par(justify: false, leading: 0.5em)
      #block(
        width: 100%,
        inset: (x: 2.9cm, top: 4.4cm, bottom: 1.5cm),
      )[
        #grid(
          columns: (auto, auto),
          gutter: 8pt,
          align: horizon,
          CLAUDE-MARK,
          text(font: F-SANS, size: 8pt, weight: "medium", fill: C-MUTED, tracking: 0.22em)[TECHNICAL DOCUMENT],
        )
        #v(28pt)
        #set par(leading: 0.52em)
        #text(font: F-SERIF, size: 28pt, weight: "regular", tracking: -0.02em, fill: C-INK)[#title]
        #if subtitle != [] [
          #v(16pt)
          #set par(leading: 0.65em)
          #text(font: F-SANS, size: 12.5pt, fill: C-MUTED)[#subtitle]
        ]
        #v(28pt)
        #line(length: 2.4cm, stroke: 1.5pt + C-ACCENT)
      ]
      #v(1fr)
      #if author != [] or date != [] [
        #block(width: 100%, inset: (x: 2.9cm, bottom: 2.8cm))[
          #line(length: 100%, stroke: 0.5pt + C-RULE)
          #v(16pt)
          #grid(
            columns: (1fr, 1fr),
            if author != [] [
              #text(font: F-SANS, size: 8pt, fill: C-MUTED, tracking: 0.12em)[作者 / 团队] \
              #v(5pt)
              #text(font: F-SANS, size: 11pt, weight: "medium", fill: C-INK)[#author]
            ] else [],
            if date != [] [
              #align(right)[
                #text(font: F-SANS, size: 8pt, fill: C-MUTED, tracking: 0.12em)[发布日期] \
                #v(5pt)
                #text(font: F-SANS, size: 11pt, weight: "medium", fill: C-INK)[#date]
              ]
            ] else [],
          )
        ]
      ]
    ]
  } else {
    block(
      width: 100%, above: 0pt, below: 24pt,
      fill: C-CARD,
      stroke: 0.5pt + C-RULE,
      inset: (x: 20pt, y: 18pt), radius: 10pt,
    )[
      #set par(justify: false, leading: 0.5em)
      #grid(
        columns: (auto, 1fr),
        gutter: 10pt,
        align: top,
        box(inset: (top: 4pt), CLAUDE-MARK),
        [
          #set par(leading: 0.5em)
          #text(font: F-SERIF, size: 21pt, weight: "regular", tracking: -0.015em, fill: C-INK)[#title]
          #if subtitle != [] [ \ #v(6pt) #text(font: F-SANS, size: 11pt, fill: C-MUTED)[#subtitle] ]
          #if author != [] or date != [] [
            \ #v(8pt) #text(font: F-SANS, size: 8.8pt, fill: C-MUTED)[#author#if author != [] and date != [] [ · ]#date]
          ]
        ],
      )
    ]
  }

  // ------------------------------ 目录 --------------------------------
  if show-toc {
    if show-cover {
      page(fill: C-PAPER, header: none, footer: none)[
        #text(font: F-SANS, size: 8pt, weight: "medium", fill: C-MUTED, tracking: 0.22em)[CONTENTS]
        #v(4pt)
        #text(font: F-SERIF, size: 22pt, weight: "regular", tracking: -0.015em, fill: C-INK)[目录]
        #v(12pt)
        #line(length: 100%, stroke: 0.5pt + C-RULE)
        #v(10pt)
        #set text(font: F-SANS)
        #set outline.entry(fill: box(width: 1fr, repeat(text(fill: C-RULE-STRONG)[·], gap: 3pt)))
        #show outline.entry.where(level: 1): it => {
          set text(weight: "medium", fill: C-INK, size: 10.2pt)
          block(above: 12pt, it)
        }
        #show outline.entry.where(level: 2): set text(size: 9.8pt, fill: C-SECOND)
        #show outline.entry.where(level: 3): set text(size: 9.2pt, fill: C-MUTED)
        #outline(title: none, depth: toc-depth, indent: 1.4em)
      ]
    } else {
      block(
        width: 100%, above: 0pt, below: 20pt,
        fill: C-CARD, stroke: 0.5pt + C-RULE, radius: 8pt,
        inset: (x: 16pt, y: 12pt),
      )[
        #text(font: F-SANS, size: 9.5pt, weight: "semibold", fill: C-INK)[目录]
        #v(6pt)
        #set text(font: F-SANS, size: 9.4pt, fill: C-SECOND)
        #set outline.entry(fill: box(width: 1fr, repeat(text(fill: C-RULE-STRONG)[·], gap: 3pt)))
        #show outline.entry.where(level: 1): set text(weight: "medium", fill: C-INK)
        #outline(title: none, depth: toc-depth, indent: 1.2em)
      ]
    }
  }

  if show-cover {
    counter(page).update(1)
  }
  body
}

#show: doc.with(
  title: [$title$],
  subtitle: [$subtitle$],
  author: [$author$],
  date: [$date$],
  show-cover: $show_cover$,
  show-toc: $show_toc$,
  toc-depth: $toc_depth$,
)

$body$
