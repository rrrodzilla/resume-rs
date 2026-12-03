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

#show title: set text(size: 24pt, weight: "bold")
#show title: set align(center)
#show title: set block(below: 0.45em)
#show heading.where(level: 1): it => block(above: 1.35em, below: 0.75em, width: 100%, {
  text(size: 12pt, weight: "bold", fill: accent, it.body)
  v(-0.75em)
  line(length: 100%, stroke: 0.5pt + accent)
})
#show heading.where(level: 2): it => block(
  above: 1.05em,
  below: 0.5em,
  width: 100%,
  text(size: 10.5pt, weight: "bold", it.body),
)
#show link: set text(fill: accent)

// A heading with its dates set to the right.
#let dated(title, when, level: 2) = heading(level: level, {
  title
  if when != none {
    h(1fr)
    text(weight: "regular", fill: quiet, when)
  }
})

#let present(value, body) = if value != none { body(value) }

#title(data.name)

#align(center, {
  present(data.headline, it => block(below: 0.6em, text(size: 12pt, style: "italic", it)))
  data.contact.map(it => {
    if it.url == none { it.text } else { link(it.url, it.text) }
  }).map(box).join([ #h(0.35em) | #h(0.35em) ])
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
      block(above: 1.05em, width: 100%, text(style: "italic", fill: quiet, {
        chapter.gap
        h(1fr)
        chapter.when
      }))
    } else {
      // Keep a heading with the first thing under it.
      dated(chapter.title, chapter.when)
      present(chapter.at("where"), it => block(below: 0.5em, text(fill: quiet, style: "italic", it)))
      present(chapter.summary, it => block(below: 0.6em, it))
      if chapter.wins.len() > 0 { list(..chapter.wins) }
    }
  }
]

#if data.education.len() > 0 [
  = Education
  #for study in data.education {
    dated(study.title, study.when)
    present(study.detail, it => block(it))
  }
]

#if data.certs.len() > 0 [
  = Certifications
  #for cert in data.certs {
    dated(cert.title, cert.when)
  }
]
