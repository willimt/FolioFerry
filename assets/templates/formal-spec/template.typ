// =====================================================================
// 正式规格书 / 手册
// 宋体正文 + 黑体标题、小四 1.5 倍行距、首行缩进、标准三线表、双线封面
// =====================================================================

// ------------------------------ 字体 --------------------------------------
#let F-LATIN = "Times New Roman"
#let F-SONG = ("SimSun", "Noto Serif CJK SC", "Microsoft YaHei", "DengXian")
#let F-HEI = ("SimHei", "Noto Sans CJK SC", "Microsoft YaHei", "DengXian")
#let F-MONO = ("Consolas", "FangSong", "Microsoft YaHei", "Noto Sans CJK SC")
#let F-BODY = (F-LATIN, ..F-SONG)
#let F-HEAD = (F-LATIN, ..F-HEI)

// ------------------------------ 配色 --------------------------------------
#let C-TITLE = rgb("#1F3A5F")
#let C-MUTED = rgb("#595959")
#let C-RULE = luma(0)
#let C-FAINT = luma(205)
#let C-SOFT = rgb("#F5F7FA")

// ------------------------------ 字号与行距 --------------------------------
// 小四 12pt；行框 1em + leading 12pt ≈ Word 中宋体 1.5 倍行距
#let SZ-BODY = 12pt
#let SZ-TBL = 10.5pt
#let LEAD-BODY = 12pt
#let MARGIN = 2.54cm

// ------------------------------ 仿粗 --------------------------------------
// 宋体没有粗体字重，正文中的 **加粗** 用描边模拟；西文仍用 Times 真粗体
#let RE-CJK = "[\\x{2E80}-\\x{9FFF}\\x{F900}-\\x{FAFF}\\x{FE10}-\\x{FE6F}\\x{FF00}-\\x{FF60}\\x{3000}-\\x{303F}\\x{2018}-\\x{201D}]"
#let bd(body, fill: black) = text(weight: "bold", fill: fill, {
  show regex(RE-CJK): it => text(stroke: (thickness: 0.026em, paint: fill), it)
  body
})

// ------------------------------ 提示框 ------------------------------------
#let callout(kind: "note", title: none, body) = {
  let palette = (
    note: (rgb("#1F3A5F"), rgb("#F3F6FA"), "说明"),
    tip: (rgb("#2E6B3F"), rgb("#F2F8F4"), "提示"),
    important: (rgb("#5B3A8C"), rgb("#F6F3FA"), "重要"),
    warning: (rgb("#9A5B00"), rgb("#FCF7EE"), "注意"),
    caution: (rgb("#9B1C1C"), rgb("#FCF2F2"), "警告"),
  )
  let (accent, bg, label) = palette.at(kind, default: palette.at("note"))
  if title != none { label = title }
  block(
    width: 100%, above: 14pt, below: 14pt, breakable: true,
    fill: bg, stroke: (left: 2.5pt + accent),
    inset: (left: 14pt, right: 12pt, y: 10pt),
    {
      set par(first-line-indent: 0pt, leading: 9pt, spacing: 8pt, justify: true)
      set text(size: 11pt)
      block(above: 0pt, below: 6pt, sticky: true, text(font: F-HEAD, size: 11pt, fill: accent)[#label])
      body
    },
  )
}

// ------------------------------ 页眉页脚 ----------------------------------
#let page-header(title, subtitle) = {
  set par(first-line-indent: 0pt, leading: 0pt, justify: false)
  set text(font: F-BODY, size: 9pt, fill: C-MUTED, top-edge: "cap-height", bottom-edge: "baseline")
  stack(
    spacing: 5pt,
    grid(
      columns: (1fr, auto),
      align: (left + bottom, right + bottom),
      subtitle,
      text(font: F-HEAD, size: 9.5pt, fill: black)[#title],
    ),
    line(length: 100%, stroke: 0.6pt + C-RULE),
  )
}

#let page-footer(style) = context {
  set par(first-line-indent: 0pt)
  set text(font: F-BODY, size: 10pt)
  align(center, counter(page).display(style))
}

// ------------------------------ 目录条目 ----------------------------------
#let toc-entry(it) = context {
  let lvl = it.level
  let el = it.element
  let num = if el.numbering != none {
    numbering(el.numbering, ..counter(heading).at(el.location()))
  } else { none }
  let pad = (0em, 2em, 4em, 6em).at(calc.min(lvl, 4) - 1)
  let num-w = (2.2em, 2.8em, 3.6em, 4.2em).at(calc.min(lvl, 4) - 1)
  let pg = counter(page).at(el.location()).first()
  block(
    above: if lvl == 1 { 11pt } else { 6pt },
    below: 0pt,
    width: 100%,
    link(el.location(), {
      set par(leading: 0pt, first-line-indent: 0pt, justify: false)
      set text(size: if lvl == 1 { 12pt } else { 11pt }, font: if lvl == 1 { F-HEAD } else { F-BODY })
      grid(
        columns: (auto, 1fr, auto),
        column-gutter: 4pt,
        align: (left + bottom, left + bottom, right + bottom),
        { h(pad); box(width: num-w, num); el.body },
        box(width: 100%, repeat(text(fill: luma(140))[.], gap: 2.5pt)),
        str(pg),
      )
    }),
  )
}

// ------------------------------ 封面 --------------------------------------
#let double-rule(top-heavy: true) = stack(
  spacing: 2.5pt,
  line(length: 100%, stroke: (if top-heavy { 2.2pt } else { 0.6pt }) + C-TITLE),
  line(length: 100%, stroke: (if top-heavy { 0.6pt } else { 2.2pt }) + C-TITLE),
)

#let cover-page(title, subtitle, author, date) = page(
  header: none, footer: none,
  margin: (x: 3cm, top: 3.2cm, bottom: 3cm),
)[
  #set par(first-line-indent: 0pt, justify: false, leading: 10pt)
  #double-rule(top-heavy: true)
  #v(1fr)
  #align(center)[
    #block(width: 100%)[
      #set par(leading: 14pt)
      #text(font: F-HEAD, size: 24pt, fill: C-TITLE, tracking: 0.02em)[#title]
    ]
    #if subtitle != [] [
      #v(20pt)
      #text(font: F-HEAD, size: 15pt, fill: C-MUTED, tracking: 0.08em)[#subtitle]
    ]
  ]
  #v(1.1fr)
  #let rows = ()
  #if author != [] { rows.push(("编制单位", author)) }
  #if date != [] { rows.push(("编制日期", date)) }
  #if rows.len() > 0 {
    align(center, grid(
      columns: (auto, 6.5cm),
      column-gutter: 10pt,
      row-gutter: 18pt,
      align: (right + bottom, center + bottom),
      ..rows.map(((label, value)) => (
        text(font: F-HEAD, size: 13pt)[#label：],
        box(
          width: 100%, inset: (bottom: 5pt),
          stroke: (bottom: 0.6pt + black),
          text(font: F-BODY, size: 13pt)[#value],
        ),
      )).flatten(),
    ))
  }
  #v(0.9fr)
  #double-rule(top-heavy: false)
]

// ------------------------------ 文档装配 ----------------------------------
#let doc(
  title: [],
  subtitle: [],
  author: [],
  date: [],
  show-cover: true,
  show-toc: true,
  toc-depth: 2,
  body,
) = {
  set document(title: title)
  set page(
    paper: "a4",
    margin: MARGIN,
    header-ascent: 35%,
    header: context {
      if show-cover or counter(page).get().first() > 1 {
        page-header(title, subtitle)
      }
    },
    footer: page-footer("1"),
  )

  set text(font: F-BODY, size: SZ-BODY, lang: "zh", region: "cn",
    top-edge: 0.8em, bottom-edge: 0.2em)
  set par(leading: LEAD-BODY, spacing: LEAD-BODY, justify: true,
    first-line-indent: (amount: 2em, all: true), linebreaks: "optimized")
  set heading(numbering: "1.1")

  show strong: it => bd(it.body)
  show emph: it => text(font: ("Times New Roman", "KaiTi", ..F-SONG), it.body)
  show link: it => text(fill: C-TITLE, it)

  set footnote.entry(
    separator: line(length: 30%, stroke: 0.5pt + C-RULE),
    clearance: 8pt,
  )
  show footnote.entry: it => {
    set text(font: F-BODY, size: 9.5pt, fill: C-MUTED)
    set par(first-line-indent: 0pt, leading: 6pt)
    it
  }

  // ------------------------------ 标题 --------------------------------
  // 黑体标题，自带视觉重量，无需仿粗
  show heading: it => {
    let i = calc.min(it.level, 4) - 1
    let sz = (16pt, 14pt, 12pt, 12pt).at(i)
    let above = (26pt, 20pt, 15pt, 12pt).at(i)
    let below = (16pt, 12pt, 10pt, 8pt).at(i)
    block(width: 100%, above: above, below: below, sticky: true, {
      set text(font: F-HEAD, size: sz, fill: black, top-edge: 0.8em, bottom-edge: 0.2em)
      set par(leading: 6pt, first-line-indent: 0pt, justify: false)
      if it.numbering != none {
        counter(heading).display(it.numbering)
        h(0.9em)
      }
      it.body
    })
  }

  // ------------------------------ 代码 --------------------------------
  show raw.where(block: false): it => box(
    fill: luma(242), inset: (x: 3pt), outset: (y: 2.5pt), radius: 1.5pt,
    text(font: F-MONO, size: 10.5pt, it),
  )
  show raw.where(block: true): it => block(
    width: 100%, above: 12pt, below: 14pt, breakable: true,
    fill: luma(248), stroke: (left: 2pt + luma(170), rest: 0.4pt + luma(215)),
    inset: (left: 12pt, right: 10pt, y: 9pt),
    {
      set par(leading: 6pt, spacing: 0pt, first-line-indent: 0pt, justify: false)
      set text(font: F-MONO, size: 9.5pt)
      it
    },
  )

  // ------------------------------ 列表 --------------------------------
  set list(indent: 2em, body-indent: 0.6em, tight: true, marker: ([•], [◦], [▪]))
  set enum(indent: 2em, body-indent: 0.6em, tight: true)
  show list: set par(first-line-indent: 0pt, spacing: LEAD-BODY)
  show enum: set par(first-line-indent: 0pt, spacing: LEAD-BODY)

  // ------------------------------ 引用 --------------------------------
  show quote.where(block: true): it => block(
    width: 100%, above: 14pt, below: 14pt, breakable: true,
    fill: C-SOFT, stroke: (left: 2.5pt + C-TITLE),
    inset: (left: 14pt, right: 12pt, y: 10pt),
    {
      set par(first-line-indent: 0pt, leading: 9pt, spacing: 8pt, justify: true)
      set text(size: 11pt)
      it.body
    },
  )

  // ------------------------------ 三线表 ------------------------------
  // 顶线、底线 1.2pt；表头线 0.6pt；行间极细浅灰辅助线便于阅读多行单元格
  set table.cell(breakable: false)
  set table.hline(stroke: 0.6pt + C-RULE)
  set table(
    inset: (x: 6pt, y: 5pt),
    stroke: (x, y) => (
      top: if y == 0 { 1.2pt + C-RULE } else if y > 1 { 0.3pt + C-FAINT } else { none },
      bottom: if y == 0 { 0.6pt + C-RULE } else { none },
    ),
  )
  show table: it => {
    set text(size: SZ-TBL, top-edge: 0.8em, bottom-edge: 0.2em)
    set par(leading: 5.5pt, spacing: 0pt, first-line-indent: 0pt,
      justify: false, linebreaks: "simple")
    show table.cell.where(y: 0): set text(font: F-HEAD)
    block(
      width: 100%, above: 14pt, below: 18pt, breakable: true,
      stroke: (bottom: 1.2pt + C-RULE),
      it,
    )
  }

  // ------------------------------ 居中图表 ----------------------------
  show figure: it => block(width: 100%, above: 14pt, below: 18pt, breakable: false, align(center, it.body))

  // ------------------------------ 封面 --------------------------------
  if show-cover {
    cover-page(title, subtitle, author, date)
  } else {
    block(width: 100%, above: 0pt, below: 20pt)[
      #set par(first-line-indent: 0pt, leading: 8pt, justify: false)
      #align(center)[
        #text(font: F-HEAD, size: 20pt, fill: C-TITLE)[#title]
        #if subtitle != [] [ \ #v(4pt) #text(font: F-HEAD, size: 13pt, fill: C-MUTED)[#subtitle] ]
        #if author != [] or date != [] [
          \ #v(4pt) #text(size: 10.5pt, fill: C-MUTED)[#author#if author != [] and date != [] [　　]#date]
        ]
      ]
      #v(10pt)
      #double-rule(top-heavy: true)
    ]
  }

  // ------------------------------ 目录 --------------------------------
  if show-toc {
    if show-cover {
      counter(page).update(1)
      page(footer: page-footer("I"))[
        #v(12pt)
        #align(center, text(font: F-HEAD, size: 16pt, tracking: 1em)[目录])
        #v(20pt)
        #show outline.entry: toc-entry
        #outline(title: none, depth: toc-depth)
      ]
    } else {
      block(
        width: 100%, above: 0pt, below: 18pt,
        fill: C-SOFT, stroke: 0.5pt + C-FAINT,
        inset: (x: 14pt, y: 10pt),
      )[
        #set par(first-line-indent: 0pt)
        #text(font: F-HEAD, size: 11pt, fill: C-TITLE)[目录]
        #v(6pt)
        #show outline.entry: toc-entry
        #outline(title: none, depth: toc-depth)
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
