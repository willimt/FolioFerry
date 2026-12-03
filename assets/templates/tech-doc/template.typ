// =====================================================================
// 现代技术文档
// 无衬线排版、渐变色封面、带色条的标题层级、斑马纹表格、圆角代码块
// =====================================================================

#let F-SANS = ("Segoe UI", "Microsoft YaHei", "DengXian", "Noto Sans CJK SC")
#let F-MONO = ("Consolas", "Microsoft YaHei", "DengXian", "Noto Sans CJK SC")

#let C-PRIMARY = rgb("#2563EB")
#let C-DEEP = rgb("#1E3A8A")
#let C-INK = rgb("#1F2937")
#let C-MUTED = rgb("#6B7280")
#let C-BORDER = rgb("#E5E7EB")
#let C-SOFT = rgb("#F8FAFC")
#let C-HEAD-BG = rgb("#EEF2FF")

#let callout(kind: "note", title: none, body) = {
  let palette = (
    note: (rgb("#2563EB"), rgb("#EFF6FF"), "说明"),
    tip: (rgb("#059669"), rgb("#ECFDF5"), "提示"),
    important: (rgb("#7C3AED"), rgb("#F5F3FF"), "重要"),
    warning: (rgb("#D97706"), rgb("#FFFBEB"), "注意"),
    caution: (rgb("#DC2626"), rgb("#FEF2F2"), "警告"),
  )
  let (accent, bg, label) = palette.at(kind, default: palette.at("note"))
  if title != none { label = title }
  block(
    width: 100%, above: 12pt, below: 12pt, breakable: true,
    fill: bg, stroke: (left: 3pt + accent), radius: (right: 4pt),
    inset: (left: 14pt, right: 12pt, y: 10pt),
    {
      set par(leading: 0.75em, spacing: 0.7em, justify: false)
      block(above: 0pt, below: 5pt, text(weight: "bold", size: 10pt, fill: accent)[#label])
      set text(size: 10pt)
      body
    },
  )
}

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
  set page(
    paper: "a4",
    margin: (top: 2.4cm, bottom: 2.2cm, x: 2.2cm),
    header: {
      set text(font: F-SANS, size: 8.5pt, fill: C-MUTED)
      set par(justify: false)
      stack(
        spacing: 6pt,
        grid(columns: (1fr, auto), align: (left, right), title, subtitle),
        line(length: 100%, stroke: 0.5pt + C-BORDER),
      )
    },
    footer: context {
      set text(font: F-SANS, size: 8.5pt, fill: C-MUTED)
      grid(
        columns: (1fr, auto),
        align: (left, right),
        date,
        [#text(fill: C-PRIMARY, weight: "bold")[#counter(page).display()]
          #h(3pt)/#h(3pt)#counter(page).final().first()],
      )
    },
  )

  set text(font: F-SANS, size: 10.5pt, fill: C-INK, lang: "zh", region: "cn")
  set par(leading: 0.85em, spacing: 1.2em, justify: true, first-line-indent: 0pt)
  set heading(numbering: "1.1")
  show link: it => text(fill: C-PRIMARY, it)
  show strong: set text(fill: C-DEEP)

  // ------------------------------ 标题 --------------------------------
  show heading: it => {
    let lvl = it.level
    let num = if it.numbering != none { counter(heading).display(it.numbering) }
    if lvl == 1 {
      block(width: 100%, above: 28pt, below: 14pt, sticky: true,
        inset: (bottom: 7pt), stroke: (bottom: 1pt + C-BORDER), {
          set text(size: 17pt, weight: "bold", fill: C-DEEP)
          set par(leading: 0.4em, justify: false)
          if num != none {
            box(fill: C-PRIMARY, inset: (x: 6pt, y: 3pt), outset: (y: 1pt), radius: 3pt,
              text(size: 13pt, fill: white)[#num])
            h(10pt)
          }
          it.body
        })
    } else if lvl == 2 {
      block(width: 100%, above: 20pt, below: 10pt, sticky: true,
        stroke: (left: 3pt + C-PRIMARY), inset: (left: 9pt, y: 2pt), {
          set text(size: 13pt, weight: "bold", fill: C-INK)
          set par(leading: 0.4em, justify: false)
          if num != none { text(fill: C-PRIMARY)[#num]; h(8pt) }
          it.body
        })
    } else {
      block(width: 100%, above: 16pt, below: 8pt, sticky: true, {
        set text(size: if lvl == 3 { 11.5pt } else { 10.5pt }, weight: "bold",
          fill: if lvl == 3 { C-INK } else { C-MUTED })
        set par(leading: 0.4em, justify: false)
        if num != none { text(fill: C-PRIMARY)[#num]; h(7pt) }
        it.body
      })
    }
  }

  // ------------------------------ 代码 --------------------------------
  show raw.where(block: false): it => box(
    fill: rgb("#F1F5F9"), inset: (x: 4pt), outset: (y: 2.5pt), radius: 3pt,
    text(font: F-MONO, size: 9.5pt, fill: rgb("#BE185D"), it),
  )
  show raw.where(block: true): it => block(
    width: 100%, above: 12pt, below: 14pt, breakable: true,
    fill: rgb("#F6F8FA"), stroke: 0.6pt + C-BORDER, radius: 6pt,
    inset: (x: 14pt, y: 11pt),
    {
      set par(leading: 0.62em, spacing: 0pt, justify: false)
      set text(font: F-MONO, size: 9pt)
      it
    },
  )

  // ------------------------------ 引用 --------------------------------
  show quote.where(block: true): it => block(
    width: 100%, above: 12pt, below: 12pt, breakable: true,
    stroke: (left: 3pt + rgb("#CBD5E1")),
    inset: (left: 14pt, right: 10pt, y: 6pt),
    {
      set text(fill: C-MUTED, style: "italic")
      set par(spacing: 0.7em)
      it.body
    },
  )

  // ------------------------------ 表格 --------------------------------
  set table.cell(breakable: false)
  set table.hline(stroke: 1.2pt + C-PRIMARY)
  set table(
    inset: (x: 9pt, y: 6.5pt),
    stroke: (x, y) => (
      top: if y == 0 { 1.2pt + C-PRIMARY } else { none },
      bottom: if y > 0 { 0.5pt + C-BORDER } else { none },
    ),
    fill: (x, y) => if y == 0 { C-HEAD-BG } else if calc.even(y) { C-SOFT } else { none },
  )
  show table: it => {
    set text(size: 9.5pt)
    set par(leading: 0.7em, spacing: 0pt, justify: false)
    show table.cell.where(y: 0): set text(weight: "bold", fill: C-DEEP)
    block(width: 100%, above: 12pt, below: 16pt, breakable: true, it)
  }

  // ------------------------------ 列表与图片 --------------------------
  set list(indent: 0.3em, body-indent: 0.6em, marker: (
    text(fill: C-PRIMARY)[●], text(fill: C-PRIMARY)[○], text(fill: C-PRIMARY)[▪]))
  set enum(indent: 0.3em, body-indent: 0.6em, numbering: n => text(fill: C-PRIMARY, weight: "bold")[#n.])
  show list: set par(spacing: 0.75em)
  show enum: set par(spacing: 0.75em)
  show image: it => block(above: 12pt, below: 12pt, breakable: false, it)

  // ------------------------------ 封面 --------------------------------
  if show-cover {
    page(margin: 0pt, header: none, footer: none)[
      #set par(justify: false, leading: 0.5em)
      #block(
        width: 100%, height: 46%,
        fill: gradient.linear(C-DEEP, C-PRIMARY, angle: 20deg),
        inset: (x: 2.6cm, top: 4cm, bottom: 1.6cm),
      )[
        #text(size: 9.5pt, weight: "bold", fill: white.transparentize(35%), tracking: 0.25em)[TECHNICAL DOCUMENT]
        #v(22pt)
        #text(size: 28pt, weight: "bold", fill: white)[#title]
        #if subtitle != [] [
          #v(14pt)
          #text(size: 14pt, fill: white.transparentize(15%))[#subtitle]
        ]
        #place(bottom + left, line(length: 2cm, stroke: 3pt + white))
      ]
      #v(1fr)
      #block(width: 100%, inset: (x: 2.6cm, bottom: 2.6cm))[
        #line(length: 100%, stroke: 0.6pt + C-BORDER)
        #v(14pt)
        #grid(
          columns: (1fr, 1fr),
          if author != [] [
            #text(size: 8.5pt, fill: C-MUTED, tracking: 0.1em)[作者 / 团队] \
            #v(4pt)
            #text(size: 12pt, weight: "bold", fill: C-INK)[#author]
          ],
          align(right)[
            #text(size: 8.5pt, fill: C-MUTED, tracking: 0.1em)[发布日期] \
            #v(4pt)
            #text(size: 12pt, weight: "bold", fill: C-INK)[#date]
          ],
        )
      ]
    ]
  } else {
    block(
      width: 100%, above: 0pt, below: 20pt,
      fill: gradient.linear(C-DEEP, C-PRIMARY, angle: 20deg),
      inset: (x: 18pt, y: 16pt), radius: 6pt,
    )[
      #set par(justify: false, leading: 0.5em)
      #text(size: 20pt, weight: "bold", fill: white)[#title]
      #if subtitle != [] [ \ #v(4pt) #text(size: 12pt, fill: white.transparentize(15%))[#subtitle] ]
      #if author != [] or date != [] [
        \ #v(6pt) #text(size: 9pt, fill: white.transparentize(25%))[#author#if author != [] and date != [] [ · ]#date]
      ]
    ]
  }

  // ------------------------------ 目录 --------------------------------
  if show-toc {
    page(header: none, footer: none)[
      #text(size: 9pt, weight: "bold", fill: C-PRIMARY, tracking: 0.2em)[CONTENTS]
      #v(2pt)
      #text(size: 20pt, weight: "bold", fill: C-DEEP)[目录]
      #v(10pt)
      #line(length: 100%, stroke: 1pt + C-BORDER)
      #v(8pt)
      #set outline.entry(fill: box(width: 1fr, repeat(text(fill: rgb("#CBD5E1"))[·], gap: 3pt)))
      #show outline.entry.where(level: 1): it => {
        set text(weight: "bold", fill: C-DEEP, size: 10.5pt)
        block(above: 12pt, it)
      }
      #show outline.entry.where(level: 2): set text(size: 10pt, fill: C-INK)
      #show outline.entry.where(level: 3): set text(size: 9.5pt, fill: C-MUTED)
      #outline(title: none, depth: toc-depth, indent: 1.4em)
    ]
  }

  counter(page).update(1)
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
