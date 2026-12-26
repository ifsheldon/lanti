// 各语言示例小说共用的版式。字句在各语言文件夹的 story.md 里，这里只管怎么排。
//
//   typst compile template.typ en/story.pdf --root . --input locale=en --pdf-standard ua-1 \
//     --font-path <TeX Live 的字体目录>            （build.sh 里写全了）
//
// 用到的字体都能随 PDF 发出去：Cochineal、Crimson、Amiri、Shobhika、Harano Aji、思源宋体是 OFL，
// Fandol 是 GPL 加字体例外，文鼎 PL 中楷是 Arphic Public License。
// 思源宋体（繁体和韩文用）不在 TeX Live 里，放在 fonts/source-han-serif/，
// 取自 github.com/adobe-fonts/source-han-serif 的 release 分支 SubsetOTF/TW 和 SubsetOTF/KR。
// Typst 认繁体那一款的中文名「思源宋體 TW」，不认它的英文名。
//
// Markdown 里用到的记号：
//   `# ` 题目，题目后面一行 `*…*` 是副题，`## ` 节，`### ` 小节，一段写一行；
//   `> …` 引出来的话（一块里的各行各占一行，可以放诗），`>> …` 另一只手写的字（上色），
//   `-> …` 落款（靠行尾），`* * *` 场景之间的空行，`---` 以后是附记（另起一页），
//   `- ` 开头的几行是一列，`[字](网址)` 是链接，`*…*` 强调，`[^1]` 和 `[^1]: …` 是脚注，
//   `<!-- … -->` 的一块不排。中文稿里沿用 `> 注｜…`（等于 `>>` 加一方“注”字小印）和 `——` 开头的落款。

#let locale = sys.inputs.at("locale", default: "en")
#let src = sys.inputs.at("src", default: locale + "/story.md")
#let authors = ("Claude Fable 5.2", "Feng Liang")

#let ink = rgb("#1c1a17")
#let soft = rgb("#6f6a62")
#let red = rgb("#b23a2a")

// 各语言的字体和行文习惯。aside 是引文和副题用的字体；emph 是强调怎么排。
// 每一种后面都垫一个 Fandol 宋体：附记里引的中文篇名有着落，不会落到随便哪个字体上。
#let latin-in-cjk = (name: "Crimson", covers: "latin-in-cjk")
#let west(lang, region: none, indent-all: false, hyphenate: true) = (
  lang: lang, region: region, body: ("Cochineal", "FandolSong"), aside: ("Cochineal", "FandolSong"), aside-style: "italic", bold: ("Cochineal", "FandolSong"),
  size: 10.8pt, leading: 0.7em, indent: 1.3em, indent-all: indent-all, hyphenate: hyphenate,
  title-size: 24pt, tracking: 0pt, quote-size: 10.8pt, note-size: 10.2pt, digits: "1", emph: "italic", cjk: false,
)
#let styles = (
  "en": west("en", region: "gb"),
  "de": west("de"),
  "es": west("es"),
  "pt-BR": west("pt", region: "br"),
  "id": west("id", hyphenate: false),
  "fr": west("fr", indent-all: true),
  "it": west("it", indent-all: true),
  "tr": west("tr", indent-all: true),
  "ru": west("ru", indent-all: true),
  "ar": (
    lang: "ar", region: none, body: ("Amiri", "FandolSong"), aside: ("Amiri", "FandolSong"), aside-style: "normal", bold: ("Amiri", "FandolSong"),
    size: 12.5pt, leading: 0.95em, indent: 1.4em, indent-all: true, hyphenate: false,
    title-size: 26pt, tracking: 0pt, quote-size: 12.5pt, note-size: 11.5pt, digits: "1", emph: "bold", cjk: false,
  ),
  "hi": (
    lang: "hi", region: none, body: ("Shobhika", "FandolSong"), aside: ("Shobhika", "FandolSong"), aside-style: "normal", bold: ("Shobhika", "FandolSong"),
    size: 10.6pt, leading: 0.92em, indent: 1.5em, indent-all: true, hyphenate: false,
    title-size: 24pt, tracking: 0pt, quote-size: 10.6pt, note-size: 10pt, digits: "1", emph: "bold", cjk: false,
  ),
  "ja": (
    lang: "ja", region: none, body: (latin-in-cjk, "Harano Aji Mincho", "FandolSong"), aside: (latin-in-cjk, "Harano Aji Mincho", "FandolSong"), aside-style: "normal",
    bold: (latin-in-cjk, "Harano Aji Mincho", "FandolSong"),
    size: 10pt, leading: 0.72em, indent: 1em, indent-all: true, hyphenate: false,
    title-size: 24pt, tracking: 0.12em, quote-size: 10pt, note-size: 9.6pt, digits: "1", emph: "gothic", cjk: true,
  ),
  "ko": (
    lang: "ko", region: none, body: (latin-in-cjk, "Source Han Serif KR", "FandolSong"), aside: (latin-in-cjk, "Source Han Serif KR", "FandolSong"), aside-style: "normal",
    bold: (latin-in-cjk, "Source Han Serif KR", "FandolSong"),
    size: 10pt, leading: 0.75em, indent: 1em, indent-all: true, hyphenate: false,
    title-size: 24pt, tracking: 0.06em, quote-size: 10pt, note-size: 9.6pt, digits: "1", emph: "bold", cjk: true,
  ),
  "zh-Hant": (
    lang: "zh", region: "tw", body: (latin-in-cjk, "思源宋體 TW"), aside: (latin-in-cjk, "AR PL KaitiM Big5", "思源宋體 TW"),
    aside-style: "normal", bold: (latin-in-cjk, "思源宋體 TW"),
    size: 10.5pt, leading: 0.75em, indent: 2em, indent-all: true, hyphenate: false,
    title-size: 25pt, tracking: 0.15em, quote-size: 11.5pt, note-size: 10pt, digits: "1", emph: "aside", cjk: true,
  ),
  "zh-Hans": (
    lang: "zh", region: "cn", body: (latin-in-cjk, "FandolSong"), aside: (latin-in-cjk, "FandolKai"), aside-style: "normal",
    bold: (latin-in-cjk, "FandolSong"),
    size: 10.5pt, leading: 0.75em, indent: 2em, indent-all: true, hyphenate: false,
    title-size: 25pt, tracking: 0.15em, quote-size: 11.5pt, note-size: 10pt, digits: "1", emph: "aside", cjk: true,
  ),
)
#let st = styles.at(locale)
#let rtl = st.lang == "ar"

// ---- 读稿 ----

#let source = read(src)
// 页码和脚注的数字，跟着正文用的那一种。
#let digits = if source.contains(regex("[٠-٩]")) { "١" } else if source.contains(regex("[०-९]")) { "१" } else { "1" }
#let raw-blocks = source.replace("\r", "").replace(regex("<!--[\s\S]*?-->"), "").split(regex("\n[ \t]*\n")).map(b => b.trim()).filter(b => b != "")
#let note-def = regex("^\[\^([^\]]+)\]:\s*")
#let notes = (:)
#for b in raw-blocks {
  let m = b.match(note-def)
  if m != none { notes.insert(m.captures.at(0), b.slice(m.end).trim()) }
}
#let blocks = raw-blocks.filter(b => b.match(note-def) == none)
#let story-title = blocks.find(b => b.starts-with("# ")).slice(2).trim()
#let is-subtitle(b) = b.match(regex("^\*[^*\n]+\*$")) != none
#let subtitle = {
  let i = blocks.position(b => b.starts-with("# "))
  let b = blocks.at(i + 1, default: "")
  if is-subtitle(b) { b.trim("*") } else { none }
}

#set document(title: story-title, author: authors, date: datetime(year: 2026, month: 12, day: 26))
#set page(
  width: 148mm,
  height: 210mm,
  margin: (x: 20mm, top: 22mm, bottom: 25mm),
  footer: context align(center, text(size: 8.5pt, fill: soft, counter(page).display(digits))),
)
#set text(font: st.body, size: st.size, lang: st.lang, fill: ink, hyphenate: st.hyphenate)
#set text(region: st.region) if st.region != none
// 中日韩：行框定成一个字高，行距就不跟着字体自带的度量变。
#set text(top-edge: 0.88em, bottom-edge: -0.12em) if st.cjk
// 段首缩不缩进在下面逐段自己定（wants-indent），这里一律先不缩。
#set par(justify: true, leading: st.leading, spacing: st.leading, first-line-indent: 0pt)

#let strong-text(body) = text(font: st.bold, weight: "bold", body)
#show heading.where(level: 1): it => block(above: 2.6em, below: 1.4em, sticky: true, text(font: st.bold, size: 13pt, weight: "bold", it.body))
#show heading.where(level: 2): it => block(above: 2em, below: 1em, sticky: true, text(size: st.size, weight: "regular", it.body))
// 链接的下划线：天城文和阿拉伯文的字往基线下面伸得多，线放低一些。
#show link: it => underline(offset: if st.lang == "hi" or st.lang == "ar" { 4.5pt } else { 2.5pt }, stroke: 0.4pt, it)
// 只有两个词的经文不拆在两行。
#show regex("﴿[^﴾ ]+ [^﴾ ]+﴾"): it => box(it)
#show footnote.entry: set text(size: 8.5pt)
#set footnote.entry(separator: line(length: 22%, stroke: 0.4pt + soft))
#set footnote(numbering: digits)

// ---- 行内 ----

#let aside(body) = text(font: st.aside, style: st.aside-style, body)
#let emphasis(body) = {
  if st.emph == "italic" { text(style: "italic", body) } else if st.emph == "aside" { aside(body) } else if st.emph == "gothic" {
    text(font: ("Harano Aji Gothic",), weight: "medium", body)
  } else { strong-text(body) }
}
#let inline(s) = {
  let out = ()
  let at = 0
  for m in s.matches(regex("\[\^([^\]]+)\]|\[([^\]]+)\]\(([^)]+)\)|\*\*([^*]+)\*\*|\*([^*]+)\*")) {
    out.push(s.slice(at, m.start))
    let c = m.captures
    if c.at(0) != none {
      out.push(footnote(inline(notes.at(c.at(0), default: "?"))))
    } else if c.at(1) != none {
      out.push(link(c.at(2), c.at(1)))
    } else if c.at(3) != none {
      out.push(strong-text(c.at(3)))
    } else {
      out.push(emphasis(c.at(4)))
    }
    at = m.end
  }
  out.push(s.slice(at))
  out.join()
}

// ---- 各种块 ----

#let plain(body) = par(first-line-indent: 0pt, body)
#let start-side(x) = if rtl { (right: x) } else { (left: x) }
// 一块里的各行：去掉行首的记号，各占一行。
#let lines-of(b, mark) = b.split("\n").map(l => { let t = l.trim(); if t.starts-with(mark) { t.slice(mark.len()).trim() } else { t } })
#let stacked(ls) = ls.map(inline).join(linebreak())

// 引出来的话。
// answered：后面紧跟着另一只手写的字（改它、接它的），两块贴近些，分页也不拆开。
#let saying(ls, answered: false) = block(above: 1em, below: if answered { 0.55em } else { 1.3em }, sticky: answered, inset: start-side(2em), plain(text(font: st.aside, style: st.aside-style, size: st.quote-size, stacked(ls))))

// 另一只手写的字。中文稿前头加一方“注”字小印。
// 小印里的字比后面的字小，两者的中线不在一个高度：按中线的差把小印往上提，让它和后面的字对齐。
#let seal-size = 7.5pt
#let seal = box(
  baseline: -(0.40 * st.note-size - 0.38 * seal-size),
  fill: red,
  radius: 1.2pt,
  inset: (x: 2.2pt),
  outset: (y: 1.6pt),
  text(font: st.bold, weight: "bold", size: seal-size, fill: white, "注"),
)
#let note(ls, sealed: false, answering: false) = block(
  above: if answering { 0.55em } else { 1.1em },
  below: 1.1em,
  // 接在引文后面的：往里收，字和上面那块引文的字对齐。
  inset: start-side(if answering { 1.1em } else { 0pt }),
  block(
    inset: (..start-side(0.9em), y: 0.1em),
    stroke: if rtl { (right: 0.7pt + red) } else { (left: 0.7pt + red) },
    plain(text(font: st.aside, style: st.aside-style, size: st.note-size, fill: red, (if sealed { seal + h(0.5em) }) + stacked(ls))),
  ),
)

#let signed(s) = block(above: 1.6em, below: 1.2em, width: 100%, align(end, plain(inline(s))))
#let scene-break = block(above: 1.5em, below: 1.5em, width: 100%, align(center, text(fill: soft, if st.cjk { text(tracking: 0.5em, "＊＊＊") } else { "*" + h(1em) + "*" + h(1em) + "*" })))

#let items(b) = {
  set par(first-line-indent: 0pt)
  list(marker: "·", indent: if st.cjk { 2em } else { 1.2em }, body-indent: 0.6em, spacing: 0.7em, ..b.split("\n").map(line => inline(line.trim().slice(2))))
}

// 「一　骗人」「I. Title」这样的题目：前头的序号上色。
#let numbered(s, head, tail, plain-title) = {
  let parts = s.split("　")
  if parts.len() >= 2 { return head(parts.at(0)) + "　" + tail(parts.slice(1).join("　")) }
  let m = s.match(regex("^((?:[IVXLCDM]+|[0-9٠-٩०-९]+)[.)]?)\s+(.+)$"))
  // 序号和题目之间放一个真的空格（目录和抽出来的文字里要有），再补一点间距。
  if m != none { return head(m.captures.at(0)) + " " + h(0.3em) + tail(m.captures.at(1)) }
  plain-title(s)
}

#let is-note(b) = b.starts-with(">>") or b.starts-with("> 注｜")
#let is-break(b) = b.replace(" ", "") == "***"
#let opens-with-bracket(b) = st.lang == "ja" and b.match(regex("^[「『（〈《【]")) != none

// 一段是不是正文段落（不是题目、引文、落款这些）。
#let is-par(b) = not (b.starts-with("#") or b.starts-with(">") or b.starts-with("- ") or b.starts-with("->") or (b.starts-with("——") and st.lang == "zh") or is-break(b) or b == "---")
// 这一段缩不缩进。自己定，不让 Typst 按“是不是容器里的头一段”去猜：
// 把几段包进不拆开的块里，缩进也不会跟着变。
// 西文里有的语言题目和引文后面的头一段不缩进（indent-all 为假），日文里括号起头的段不缩进。
#let wants-indent(bs, i) = {
  let b = bs.at(i)
  if opens-with-bracket(b) { false } else if st.indent-all { true } else { i > 0 and is-par(bs.at(i - 1)) }
}

#let render(b, indent: true, answered: false, answering: false) = {
  if b.starts-with("- ") {
    items(b)
  } else if b.starts-with("### ") {
    heading(level: 2, numbered(b.slice(4), strong-text, t => text(fill: soft, t), strong-text))
  } else if b.starts-with("## ") {
    heading(level: 1, numbered(b.slice(3), t => text(fill: red, t), t => t, t => t))
  } else if b.starts-with("> 注｜") {
    note((b.slice("> 注｜".len()),), sealed: true)
  } else if b.starts-with(">>") {
    note(lines-of(b, ">>"), answering: answering)
  } else if b.starts-with(">") {
    saying(lines-of(b, ">"), answered: answered)
  } else if b.starts-with("->") {
    signed(b.slice(2).trim())
  } else if b.starts-with("——") and st.lang == "zh" {
    signed(b.trim("—"))
  } else if is-break(b) {
    scene-break
  } else {
    par(first-line-indent: (amount: if indent { st.indent } else { 0pt }, all: true), inline(b))
  }
}

#let rest = blocks.filter(b => not b.starts-with("# ") and not (subtitle != none and b == "*" + subtitle + "*"))
#let cut = rest.position(b => b == "---")
#let front = if cut == none { rest } else { rest.slice(0, cut) }
#let back = if cut == none { () } else { rest.slice(cut + 1) }

#show title: set text(font: st.bold, size: st.title-size, weight: "bold", tracking: st.tracking)

// 题目下面那一行：短的当副题，居中；长的是题记，靠行尾排成窄窄的一块。
#let long-epigraph = subtitle != none and subtitle.clusters().len() > (if st.cjk { 30 } else { 64 })
// 中文少空 2mm：第一页正好放得下第一节末尾那一段和它的注。
#v(if st.lang == "zh" { 12mm } else { 14mm })
#align(center, {
  title()
  if subtitle != none and not long-epigraph {
    v(1mm)
    text(font: st.aside, style: st.aside-style, size: 12pt, fill: soft, inline(subtitle))
  }
})
#if long-epigraph {
  v(5mm)
  align(end, block(width: 72%, align(start, par(justify: false, first-line-indent: 0pt, text(font: st.aside, style: st.aside-style, fill: soft, inline(subtitle))))))
}
#v(8mm)

// 另一只手的字跟着它批的那一段：分页不把它们拆开。
// bs 是整篇的块，只排其中 from 到 to 这一截（缩进要看前一块，所以整篇都得在手里）。
#let flow(bs, from, to) = {
  for i in range(from, to) {
    let b = bs.at(i)
    let noted = is-note(bs.at(i + 1, default: ""))
    let ind = wants-indent(bs, i)
    let quote = b.starts-with(">") and not is-note(b)
    let after-quote = i > 0 and bs.at(i - 1).starts-with(">") and not is-note(bs.at(i - 1))
    if quote or is-note(b) {
      render(b, answered: quote and noted, answering: is-note(b) and after-quote)
    } else if noted and is-par(b) { block(sticky: true, width: 100%, above: st.leading, below: st.leading, render(b, indent: ind)) } else { render(b, indent: ind) }
  }
}

// 末尾几段不拆开：最后一页不会只剩一行。
#let last = calc.min(4, front.len())
#flow(front, 0, front.len() - last)
// 宽度写死成满行：不写的话块按内容的自然宽度收缩，里面的西文就不两端对齐了。
#block(breakable: false, width: 100%, above: st.leading, flow(front, front.len() - last, front.len()))

#if back.len() > 0 {
  pagebreak()
  set text(size: if st.lang == "ar" { 10.5pt } else { 9pt }, fill: soft)
  set par(leading: if st.lang in ("zh", "ja", "ko", "ar", "hi") { 0.85em } else { 0.78em }, spacing: 0.85em, justify: false)
  show heading.where(level: 1): it => block(above: 1.6em, below: 1em, sticky: true, text(font: st.bold, size: if st.lang == "ar" { 11pt } else { 9.5pt }, weight: "bold", it.body))
  flow(back, 0, back.len())
}
