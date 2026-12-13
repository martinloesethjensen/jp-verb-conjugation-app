# Particle lessons and the Particles chip (#111, step 1)

Status: lessons shipped in #250, #252 and #254; the app side (Particles chip, Practise this pattern
on a particle lesson, underlined particles, quiz links to the particle lesson) built 2026-12-03.

## Goal

N5 learners meet particles in their first textbook chapters, but the Grammar tab had no lesson for
them. Step 1 of #111 asks for particle lessons "plus a particles filter".

## Shape

- **Several small lessons, not one reference page.** Each covers one particle or a pair that is
  easy to confuse, so each can have its own pitfalls, Genki mapping and level:
  - は・が (`particle-wa-ga`), を (`particle-wo`), に・で (`particle-ni-de`);
  - へ, と・も, から・まで;
  - の, か・ね・よ.
- They ship in data PRs of up to three lessons each, as #111 asks.
- **A `topic` field marks them.** Grammar points gain an optional `"topic": "particles"`. It is a
  grouping, not a level or a course, so it lives beside `jlpt` and `taught_in`.
- **A Particles chip lists them.** The Grammar tab's mode chips (By level, My course) gain a third
  chip, Particles, that lists every lesson whose `topic` is `particles`, in file order, within the
  level setting. Search works across all lessons as before. This lands in its own app PR after the
  first data PR.

## Contract (`data/grammar.json`)

- `topic` is optional. Its only value today is `particles`; the schema lists it as an enum.
- A client that does not know a `topic` value shows the lesson as if it had none. The lesson still
  appears in By level, My course and search.
- An Android client would read the field the same way: a filter, never a requirement.

## Quizzes

- Particle lessons have noun rules only, with no `slots`/`then`, so they stay out of the
  connection quiz, which needs verb or adjective forms.
- Instead their examples mark `particle_blanks`, so the particle quiz drills them. A particle
  lesson's Practise this pattern runs the particle quiz on that lesson's own blanks (all levels).
- Its examples underline the lesson's own marked particle, preferring the one the usage heading
  names ("Words that take が" → が).
- After any particle question, the link opens the particle lesson that teaches the blank's
  particle (the first whose title names it), else the page the example comes from.
- Pitfalls with a `wrong` form (×だれは来ましたか, ×水お飲みます…) feed Spot the mistake.
