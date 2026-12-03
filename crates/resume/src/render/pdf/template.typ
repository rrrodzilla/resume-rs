// Layout only. Every word comes from data.json and is inserted as text, so
// nothing a resume says can be read as markup.
#let data = json("data.json")
#let accent = rgb("#8a3208")
#let quiet = luma(75)

#set document(title: data.name, author: data.name)
#set page(paper: "us-letter", margin: (x: 0.8in, y: 0.7in))
#set text(font: "Libertinus Serif", size: 10.5pt, lang: "en", hyphenate: false, ligatures: false)
#set par(leading: 0.55em, spacing: 0.65em)
#set list(marker: [•], indent: 0.2em, body-indent: 0.55em, spacing: 0.55em)
#set heading(bookmarked: true)

#show title: set text(size: 22pt, weight: "bold")
#show title: set align(center)
#show title: set block(below: 0.45em)
#show heading.where(level: 1): it => block(
  above: 1.5em,
  below: 0.8em,
  width: 100%,
  sticky: true,
  stroke: (bottom: 0.6pt + accent),
  inset: (bottom: 0.35em),
  text(size: 12pt, weight: "bold", fill: accent, it.body),
)
#show heading.where(level: 2): it => block(
  above: 1.05em,
  below: 0.5em,
  width: 100%,
  sticky: true,
  text(size: 10.5pt, weight: "bold", it.body),
)
#show link: set text(fill: accent)

// Dates go under a heading and not beside it. Beside it they would run into the
// heading's text in bookmarks and screen readers, and parsers that read by
// column would put them after the bullets.
#let facts(body) = block(below: 0.6em, sticky: true, text(fill: quiet, style: "italic", body))

#let present(value, body) = if value != none { body(value) }

#title(data.name)

#align(center, {
  present(data.headline, it => block(below: 0.6em, text(size: 12pt, style: "italic", it)))
  data.contact.map(it => {
    if it.url == none { it.text } else { link(it.url, it.text) }
  }).map(box).join([~~|~ ])
  present(data.clearance, it => block(above: 0.6em)[*Clearance:* #it])
})

#present(data.summary, it => block(above: 1em, it))

#if data.skills.len() > 0 [
  = Skills
  #data.skills.map(box).join([, ])
]

#if data.experience.len() > 0 [
  = Experience
  #for chapter in data.experience {
    if "gap" in chapter {
      block(above: 1.05em, text(fill: quiet, style: "italic", chapter.gap))
    } else {
      heading(level: 2, chapter.title)
      facts(chapter.facts)
      present(chapter.summary, it => block(below: 0.7em, sticky: true, it))
      if chapter.wins.len() > 0 { list(..chapter.wins) }
    }
  }
]

#if data.education.len() > 0 [
  = Education
  #for study in data.education {
    heading(level: 2, study.title)
    facts(study.facts)
  }
]

#if data.certs.len() > 0 [
  = Certifications
  #list(..data.certs)
]
