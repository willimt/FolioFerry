// =====================================================================
// 简洁汇报 / 纪要 (PaperSail 黛青静雅简报风格)
// 柔象牙暖纸 · 轻量衬线题头 · 高扫读性无衬线正文 · 低饱和黛青点缀 · 轻盈细线表
// =====================================================================

// ------------------------------ 字体 ---------------------------------
#let F-SERIF = ("Georgia", "Noto Serif CJK SC", "STSong", "SimSun")
#let F-SANS = ("Segoe UI", "Noto Sans CJK SC", "Microsoft YaHei", "DengXian")
#let F-MONO = ("Consolas", "Noto Sans CJK SC", "Microsoft YaHei", "DengXian")

// ------------------------------ 色彩令牌 ------------------------------
#let C-PAPER = rgb("#FAFAF7")       // 柔象牙纸白底色（不刺眼、适合长时扫读与打印）
#let C-CARD = rgb("#F2F4F2")        // 浅黛烟卡片面（题头信息卡、引文、表头、内嵌索引）
#let C-CARD-DEEP = rgb("#E9ECEA")   // 行内代码浅石底
#let C-CODE-BG = rgb("#F3F5F3")     // 浅色代码块面板（轻盈省墨）
#let C-INK = rgb("#171C1B")         // 深暖炭青主墨色
#let C-SECOND = rgb("#3A4240")      // 次级墨色
#let C-MUTED = rgb("#68706E")       // 弱化黛灰（注脚、辅助编号、页眉页脚、次级说明）
#let C-RULE = rgb("#DFE4E1")        // 柔细分隔线
#let C-RULE-STRONG = rgb("#C8D0CC") // 表头分隔线
#let C-ACCENT = rgb("#3A6B68")      // PaperSail 低饱和黛青点缀色
#let C-ACCENT-INK = rgb("#2A5250")  // 深黛青（高对比关键数字与小字标签）

// ------------------------------ 水纹标记 -------------------------------
// 极简 PaperSail 双水纹 SVG 标记（呼应"纸澜"安静优雅的水色气质）
#let BRIEF-MARK = image(
  bytes("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='24' height='24' fill='none' stroke='#3A6B68' stroke-width='1.7' stroke-linecap='round'><path d='M3 9.5C5.6 6.8 8.4 6.8 11 9.5C13.6 12.2 16.4 12.2 21 9.5'/><path d='M3 15.5C5.6 12.8 8.4 12.8 11 15.5C13.6 18.2 16.4 18.2 21 15.5'/></svg>"),
  format: "svg",
  width: 14pt,
)

// ------------------------------ 提示框 -------------------------------
#let callout(kind: "note", title: none, body) = {
  let palette = (
    note: (rgb("#3A6B68"), rgb("#EFF4F3"), "要点"),
    tip: (rgb("#4A7556"), rgb("#EFF4F0"), "建议"),
    important: (rgb("#486284"), rgb("#EFF2F6"), "关键"),
    warning: (rgb("#A6752A"), rgb("#F7F3EA"), "提醒"),
    caution: (rgb("#A84B42"), rgb("#F7EEED"), "风险"),
  )
  let (accent, bg, label) = palette.at(kind, default: palette.at("note"))
  if title != none { label = title }
  block(
    width: 100%, above: 10pt, below: 11pt, breakable: true,
    fill: bg,
    stroke: (
      left: 2.5pt + accent,
      top: 0.5pt + C-RULE,
      right: 0.5pt + C-RULE,
      bottom: 0.5pt + C-RULE,
    ),
    radius: (right: 5pt),
    inset: (left: 13pt, right: 11pt, y: 8.5pt),
    {
      set par(leading: 0.76em, spacing: 0.65em, justify: false)
      block(
        above: 0pt, below: 4pt, sticky: true,
        text(font: F-SANS, weight: "semibold", size: 9.2pt, fill: accent)[#label],
      )
      set text(size: 9.4pt, fill: C-SECOND)
      body
    },
  )
}

// ------------------------------ 简报信息卡 ---------------------------
#let memo-banner(title, subtitle, author, date) = block(
  width: 100%, above: 0pt, below: 18pt,
  fill: C-CARD,
  stroke: 0.5pt + C-RULE,
  inset: (x: 16pt, top: 14pt, bottom: 13pt),
  radius: 8pt,
)[
  #set par(justify: false, leading: 0.48em, first-line-indent: 0pt)
  #grid(
    columns: (auto, auto),
    gutter: 7pt,
    align: horizon,
    BRIEF-MARK,
    text(font: F-SANS, size: 7.8pt, weight: "medium", fill: C-MUTED, tracking: 0.2em)[BRIEFING & MINUTES],
  )
  #v(8pt)
  #set par(leading: 0.5em)
  #text(font: F-SERIF, size: 19.5pt, weight: "regular", tracking: -0.015em, fill: C-INK)[#title]
  #if subtitle != [] [
    \ #v(5pt)
    #text(font: F-SANS, size: 10.5pt, fill: C-MUTED)[#subtitle]
  ]
  #if author != [] or date != [] [
    #v(10pt)
    #line(length: 100%, stroke: 0.5pt + C-RULE)
    #v(8pt)
    #grid(
      columns: (1fr, auto),
      align: (left + horizon, right + horizon),
      if author != [] [
        #text(font: F-SANS, size: 8.6pt, fill: C-MUTED)[整理 / 部门：]#text(font: F-SANS, size: 9pt, weight: "medium", fill: C-ACCENT-INK)[#author]
      ] else [],
      if date != [] [
        #text(font: F-SANS, size: 8.6pt, fill: C-MUTED)[日期：]#text(font: F-SANS, size: 9pt, weight: "medium", fill: C-INK)[#date]
      ] else [],
    )
  ]
]

// ------------------------------ 主版式 -------------------------------
#let doc(
  title: [],
  subtitle: [],
  author: [],
  date: [],
  show-cover: false,
  show-toc: false,
  toc-depth: 2,
  body,
) = {
  set document(title: title)
  set page(
    paper: "a4",
    fill: C-PAPER,
    margin: (top: 2.1cm, bottom: 2.0cm, x: 2.2cm),
    header: context {
      if counter(page).get().first() > 1 {
        set text(font: F-SANS, size: 8pt, fill: C-MUTED)
        set par(justify: false)
        stack(
          spacing: 5pt,
          grid(columns: (1fr, auto), align: (left, right), title, date),
          line(length: 100%, stroke: 0.45pt + C-RULE),
        )
      }
    },
    footer: context {
      set text(font: F-SANS, size: 8pt, fill: C-MUTED)
      set par(justify: false)
      stack(
        spacing: 5pt,
        line(length: 100%, stroke: 0.45pt + C-RULE),
        grid(
          columns: (1fr, auto),
          align: (left, right),
          if subtitle != [] [#subtitle] else [],
          [#text(fill: C-ACCENT-INK, weight: "medium")[#counter(page).display()]
            #h(2.5pt)/#h(2.5pt)#counter(page).final().first()],
        ),
      )
    },
  )

  set text(font: F-SANS, size: 9.8pt, fill: C-INK, lang: "zh", region: "cn")
  set par(leading: 0.86em, spacing: 1.05em, justify: true, first-line-indent: 0pt)
  set heading(numbering: "1.1")
  show link: it => underline(stroke: 0.65pt + C-ACCENT.transparentize(25%), offset: 2.2pt, text(fill: C-INK, it))
  show strong: set text(fill: C-INK, weight: "semibold")
  show emph: it => text(font: ("Segoe UI", "KaiTi", ..F-SANS), style: "italic", fill: C-SECOND, it.body)
  show line.where(length: 100%): it => if it.stroke == 0.5pt + luma(180) {
    block(above: 10pt, below: 10pt, line(length: 100%, stroke: 0.55pt + C-RULE))
  } else {
    it
  }

  // 注脚小字、弱色，细线收束
  set footnote.entry(
    separator: line(length: 26%, stroke: 0.45pt + C-RULE),
    clearance: 8pt,
  )
  show footnote.entry: set text(font: F-SANS, size: 8pt, fill: C-MUTED)

  // ------------------------------ 标题 --------------------------------
  show heading: it => {
    let lvl = it.level
    let num = if it.numbering != none { counter(heading).display(it.numbering) }
    if lvl == 1 {
      block(
        width: 100%, above: 20pt, below: 9pt, sticky: true,
        inset: (bottom: 5pt), stroke: (bottom: 0.55pt + C-RULE),
        {
          set text(font: F-SANS, size: 13pt, weight: "semibold", fill: C-INK)
          set par(leading: 0.35em, justify: false)
          if num != none {
            text(size: 10pt, weight: "medium", fill: C-ACCENT)[#num]
            h(8pt)
          }
          it.body
        },
      )
    } else if lvl == 2 {
      block(width: 100%, above: 14pt, below: 6pt, sticky: true, {
        set text(font: F-SANS, size: 11pt, weight: "medium", fill: C-INK)
        set par(leading: 0.35em, justify: false)
        if num != none { text(fill: C-MUTED, weight: "regular")[#num]; h(6pt) }
        it.body
      })
    } else {
      block(width: 100%, above: 11pt, below: 5pt, sticky: true, {
        set text(
          font: F-SANS,
          size: 10pt,
          weight: if lvl == 3 { "medium" } else { "regular" },
          fill: if lvl == 3 { C-SECOND } else { C-MUTED },
        )
        set par(leading: 0.35em, justify: false)
        if num != none { text(fill: C-MUTED, weight: "regular")[#num]; h(6pt) }
        it.body
      })
    }
  }

  // ------------------------------ 代码 --------------------------------
  show raw.where(block: false): it => box(
    fill: C-CARD-DEEP, inset: (x: 3.5pt), outset: (y: 2pt), radius: 3pt,
    text(font: F-MONO, size: 8.8pt, fill: C-SECOND, it),
  )
  show raw.where(block: true): it => block(
    width: 100%, above: 9pt, below: 11pt, breakable: true,
    fill: C-CODE-BG, stroke: 0.5pt + C-RULE, radius: 6pt,
    inset: (x: 12pt, y: 9.5pt),
    {
      set par(leading: 0.62em, spacing: 0pt, justify: false)
      set text(font: F-MONO, size: 8.6pt, fill: C-SECOND)
      it
    },
  )

  // ------------------------------ 引用 --------------------------------
  show quote.where(block: true): it => block(
    width: 100%, above: 9pt, below: 10pt, breakable: true,
    fill: C-CARD, stroke: (left: 2pt + rgb("#B5C2BE")),
    radius: (right: 4pt),
    inset: (left: 12pt, right: 10pt, y: 7pt),
    {
      set text(fill: C-SECOND, size: 9.3pt)
      set par(leading: 0.78em, spacing: 0.6em)
      it.body
    },
  )

  // ------------------------------ 表格（轻量咨询风格细线表） ------------
  set table.cell(breakable: false)
  set table.hline(stroke: 0.6pt + C-RULE-STRONG)
  set table(
    inset: (x: 8pt, y: 6pt),
    stroke: (x, y) => (
      top: if y == 0 { 0.8pt + C-ACCENT-INK } else { none },
      bottom: if y == 0 { 0.6pt + C-RULE-STRONG } else { 0.45pt + C-RULE },
    ),
    fill: (x, y) => if y == 0 { C-CARD } else { none },
  )
  show table: it => {
    set text(font: F-SANS, size: 9pt, fill: C-SECOND)
    set par(leading: 0.68em, spacing: 0pt, justify: false)
    show table.cell.where(y: 0): set text(weight: "medium", fill: C-INK)
    block(width: 100%, above: 10pt, below: 12pt, breakable: true, it)
  }

  // ------------------------------ 列表 --------------------------------
  set list(indent: 0.25em, body-indent: 0.55em, marker: (
    text(fill: C-ACCENT)[•], text(fill: C-MUTED)[◦], text(fill: C-MUTED)[–]))
  set enum(indent: 0.25em, body-indent: 0.55em, numbering: n => text(fill: C-ACCENT-INK, weight: "medium")[#n.])
  show list: set par(spacing: 0.65em)
  show enum: set par(spacing: 0.65em)

  // ------------------------------ 封面 / 顶部信息卡 --------------------
  if show-cover {
    page(header: none, footer: none, fill: C-PAPER, margin: (x: 2.6cm, y: 3cm))[
      #set par(justify: false, leading: 0.5em)
      #v(24%)
      #grid(
        columns: (auto, auto),
        gutter: 8pt,
        align: horizon,
        BRIEF-MARK,
        text(font: F-SANS, size: 8.2pt, weight: "medium", fill: C-MUTED, tracking: 0.22em)[BRIEFING & MINUTES],
      )
      #v(18pt)
      #set par(leading: 0.52em)
      #text(font: F-SERIF, size: 25pt, weight: "regular", tracking: -0.015em, fill: C-INK)[#title]
      #if subtitle != [] [
        #v(12pt)
        #set par(leading: 0.6em)
        #text(font: F-SANS, size: 12pt, fill: C-MUTED)[#subtitle]
      ]
      #v(22pt)
      #line(length: 2.2cm, stroke: 1.5pt + C-ACCENT)
      #v(1fr)
      #line(length: 100%, stroke: 0.5pt + C-RULE)
      #v(12pt)
      #grid(
        columns: (1fr, auto),
        if author != [] [#text(font: F-SANS, size: 9.5pt, fill: C-MUTED)[整理：]#text(font: F-SANS, size: 9.5pt, weight: "medium", fill: C-INK)[#author]] else [],
        if date != [] [#text(font: F-SANS, size: 9.5pt, fill: C-MUTED)[#date]] else [],
      )
    ]
    counter(page).update(1)
  } else {
    memo-banner(title, subtitle, author, date)
  }

  if show-toc {
    block(
      width: 100%, above: 0pt, below: 16pt,
      fill: C-CARD, stroke: 0.5pt + C-RULE, radius: 6pt,
      inset: (x: 14pt, y: 10pt),
    )[
      #text(font: F-SANS, size: 9.5pt, weight: "semibold", fill: C-ACCENT-INK)[内容索引]
      #v(5pt)
      #set text(font: F-SANS, size: 9.2pt, fill: C-SECOND)
      #set outline.entry(fill: box(width: 1fr, repeat(text(fill: C-RULE-STRONG)[·], gap: 3pt)))
      #outline(title: none, depth: toc-depth, indent: 1.1em)
    ]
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
