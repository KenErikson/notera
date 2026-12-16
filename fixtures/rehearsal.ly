\version "2.24.4"
\header { title = "Rehearsal Study" tagline = ##f }
theme = \fixed c' {
  \time 4/4 \key c \major
  c4 d8 e fis4 g~ | g4 r4 a2 |
  \key g \major
  b4 a g fis | e2 g \bar "|."
}
\score { \new Staff \theme \header { piece = "Original" } }
\score { \new Staff \transpose c d \theme \header { piece = "Up a major second" } }
