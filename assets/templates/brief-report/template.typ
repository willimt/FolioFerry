// =====================================================================
// 简洁汇报 / 纪要
// 面向周报、会议纪要、评审简报与工作备忘：紧凑版心、顶部简报信息栏、清爽青灰配色
// =====================================================================

#let F-SANS = ("Segoe UI", "Microsoft YaHei", "DengXian", "Noto Sans CJK SC")
#let F-MONO = ("Consolas", "Microsoft YaHei", "DengXian", "Noto Sans CJK SC")

#let C-ACCENT = rgb("#0F766E")
#let C-DEEP = rgb("#115E59")
#let C-INK = rgb("#1E293B")
#let C-MUTED = rgb("#64748B")
#let C-BORDER = rgb("#E2E8F0")
#let C-SOFT = rgb("#F8FAFC")
#let C-TINT = rgb("#F0FDFA")

#let callout(kind: "note", title: none, body) = {
  let palette = (
    note: (rgb("#0F766E"), rgb("#F0FDFA"), "要点"),
    tip: (rgb("#15803D"), rgb("#F0FDF4"), "建议"),
    important: (rgb("#6D28D9"), rgb("#F5F3FF"), "关键"),
    warning: (rgb("#B45309"), rgb("#FFFBEB"), "提醒"),
    caution: (rgb("#B91C1C"), rgb("#FEF2F2"), "风险"),
  )
  let (accent, bg, label) = palette.at(kind, default: palette.at("note"))
  if title != none { label = title }
  block(
    width: 100%, above: 10pt, below: 10pt, breakable: true,
    fill: bg, stroke: (left: 3pt + accent), radius: (right: 3pt),
    inset: (left: 12pt, right: 10pt, y: 8pt),
    {
      set par(leading: 0.72em, spacing: 0.6em, justify: false)
      block(above: 0pt, below: 4pt, text(weight: "bold", size: 9.5pt, fill: accent)[#label])
      set text(size: 9.5pt, fill: C-INK)
      body
    },
  )
}

#let memo-banner(title, subtitle, author, date) = block(
  width: 100%, above: 0pt, below: 16pt,
)[
  #set par(justify: false, leading: 0.45em, first-line-indent: 0pt)
  #line(length: 100%, stroke: 2.5pt + C-ACCENT)
  #block(
    width: 100%,
    fill: C-SOFT,
    stroke: (x: 0.5pt + C-BORDER, bottom: 0.8pt + C-BORDER),
    inset: (x: 14pt, top: 12pt, bottom: 11pt),
    radius: (bottom: 4pt),
  )[
    #text(size: 18.5pt, weight: "bold", fill: C-INK)[#title]
    #if subtitle != [] [
      \ #v(4pt)
      #text(size: 11pt, fill: C-MUTED)[#subtitle]
    ]
    #if author != [] or date != [] [
      #v(8pt)
      #line(length: 100%, stroke: 0.5pt + C-BORDER)
      #v(6pt)
      #grid(
        columns: (1fr, auto),
        align: (left + horizon, right + horizon),
        if author != [] [
          #text(size: 9pt, fill: C-MUTED)[整理 / 部门：]#text(size: 9.5pt, weight: "bold", fill: C-DEEP)[#author]
        ] else [],
        if date != [] [
          #text(size: 9pt, fill: C-MUTED)[日期：]#text(size: 9.5pt, weight: "bold", fill: C-INK)[#date]
        ] else [],
      )
    ]
  ]
]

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
    margin: (top: 2.0cm, bottom: 1.9cm, x: 2.0cm),
    header: context {
      if counter(page).get().first() > 1 {
        set text(font: F-SANS, size: 8.5pt, fill: C-MUTED)
        set par(justify: false)
        stack(
          spacing: 5pt,
          grid(columns: (1fr, auto), align: (left, right), title, date),
          line(length: 100%, stroke: 0.5pt + C-BORDER),
        )
      }
    },
    footer: context {
      set text(font: F-SANS, size: 8.5pt, fill: C-MUTED)
      grid(
        columns: (1fr, auto, 1fr),
        align: (left, center, right),
        [],
        [#text(fill: C-DEEP, weight: "bold")[#counter(page).display()] / #counter(page).final().first()],
        if subtitle != [] [#subtitle] else [],
      )
    },
  )

  set text(font: F-SANS, size: 10pt, fill: C-INK, lang: "zh", region: "cn")
  set par(leading: 0.78em, spacing: 0.95em, justify: true, first-line-indent: 0pt)
  set heading(numbering: "1.1")
  show link: it => text(fill: C-ACCENT, it)
  show strong: set text(fill: rgb("#0F172A"))

  // ------------------------------ 标题 --------------------------------
  show heading: it => {
    let lvl = it.level
    let num = if it.numbering != none { counter(heading).display(it.numbering) }
    if lvl == 1 {
      block(
        width: 100%, above: 18pt, below: 9pt, sticky: true,
        inset: (bottom: 4pt), stroke: (bottom: 0.75pt + C-ACCENT.lighten(55%)),
        {
          set text(size: 13pt, weight: "bold", fill: C-DEEP)
          set par(leading: 0.3em, justify: false)
          if num != none {
            box(
              fill: C-TINT, stroke: 0.6pt + C-ACCENT.lighten(40%),
              inset: (x: 5pt, y: 1.5pt), outset: (y: 1pt), radius: 2.5pt,
              text(size: 10.5pt, fill: C-ACCENT)[#num],
            )
            h(7pt)
          }
          it.body
        },
      )
    } else {
      let sz = if lvl == 2 { 11pt } else { 10pt }
      let above = if lvl == 2 { 13pt } else { 10pt }
      block(width: 100%, above: above, below: 6pt, sticky: true, {
        set text(size: sz, weight: "bold", fill: if lvl == 2 { C-INK } else { C-MUTED })
        set par(leading: 0.3em, justify: false)
        if num != none { text(fill: C-ACCENT)[#num]; h(6pt) }
        it.body
      })
    }
  }

  // ------------------------------ 代码 --------------------------------
  show raw.where(block: false): it => box(
    fill: rgb("#F1F5F9"), inset: (x: 3.5pt), outset: (y: 2pt), radius: 2.5pt,
    text(font: F-MONO, size: 9pt, fill: C-DEEP, it),
  )
  show raw.where(block: true): it => block(
    width: 100%, above: 9pt, below: 10pt, breakable: true,
    fill: C-SOFT, stroke: 0.5pt + C-BORDER, radius: 4pt,
    inset: (x: 11pt, y: 8.5pt),
    {
      set par(leading: 0.6em, spacing: 0pt, justify: false)
      set text(font: F-MONO, size: 8.8pt)
      it
    },
  )

  // ------------------------------ 引用 --------------------------------
  show quote.where(block: true): it => block(
    width: 100%, above: 9pt, below: 9pt, breakable: true,
    fill: C-SOFT, stroke: (left: 2.5pt + rgb("#94A3B8")),
    inset: (left: 11pt, right: 9pt, y: 6pt),
    {
      set text(fill: C-MUTED, size: 9.5pt)
      set par(spacing: 0.6em)
      it.body
    },
  )

  // ------------------------------ 表格 --------------------------------
  set table.cell(breakable: false)
  set table.hline(stroke: 0.9pt + C-ACCENT)
  set table(
    inset: (x: 7.5pt, y: 5.5pt),
    stroke: (x, y) => (
      top: if y == 0 { 1.1pt + C-ACCENT } else { none },
      bottom: if y > 0 { 0.45pt + C-BORDER } else { none },
    ),
    fill: (x, y) => if y == 0 { C-TINT } else if calc.even(y) { rgb("#FAFCFD") } else { none },
  )
  show table: it => {
    set text(size: 9.2pt)
    set par(leading: 0.65em, spacing: 0pt, justify: false)
    show table.cell.where(y: 0): set text(weight: "bold", fill: C-DEEP)
    block(
      width: 100%, above: 9pt, below: 12pt, breakable: true,
      stroke: (bottom: 1.1pt + C-ACCENT),
      it,
    )
  }

  // ------------------------------ 列表与图片 --------------------------
  set list(indent: 0.25em, body-indent: 0.55em, marker: (
    text(fill: C-ACCENT)[▪], text(fill: C-ACCENT)[•], text(fill: C-MUTED)[–]))
  set enum(indent: 0.25em, body-indent: 0.55em, numbering: n => text(fill: C-ACCENT, weight: "bold")[#n.])
  show list: set par(spacing: 0.6em)
  show enum: set par(spacing: 0.6em)
  show image: it => block(above: 9pt, below: 10pt, breakable: false, it)

  // ------------------------------ 封面 / 顶部信息卡 --------------------
  if show-cover {
    page(header: none, footer: none, margin: (x: 2.6cm, y: 3cm))[
      #set par(justify: false, leading: 0.5em)
      #line(length: 100%, stroke: 3pt + C-ACCENT)
      #v(28%)
      #text(size: 9pt, weight: "bold", fill: C-ACCENT, tracking: 0.22em)[BRIEFING & MINUTES]
      #v(14pt)
      #text(size: 24pt, weight: "bold", fill: C-INK)[#title]
      #if subtitle != [] [
        #v(10pt)
        #text(size: 13pt, fill: C-MUTED)[#subtitle]
      ]
      #v(1fr)
      #line(length: 100%, stroke: 0.6pt + C-BORDER)
      #v(10pt)
      #grid(
        columns: (1fr, auto),
        if author != [] [#text(size: 10.5pt, fill: C-MUTED)[整理：]#strong[#author]] else [],
        if date != [] [#text(size: 10.5pt, fill: C-MUTED)[#date]] else [],
      )
    ]
    counter(page).update(1)
  } else {
    memo-banner(title, subtitle, author, date)
  }

  if show-toc {
    block(
      width: 100%, above: 0pt, below: 14pt,
      fill: C-SOFT, stroke: 0.5pt + C-BORDER, radius: 4pt,
      inset: (x: 12pt, y: 9pt),
    )[
      #text(size: 10pt, weight: "bold", fill: C-DEEP)[内容索引]
      #v(4pt)
      #set outline.entry(fill: box(width: 1fr, repeat(text(fill: rgb("#CBD5E1"))[·], gap: 3pt)))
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
