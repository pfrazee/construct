---
name: specs-driven
description: >
  Capture every significant decision and design for this project as a
  markdown file in ./specs. Invoke whenever a technology, architecture,
  product, or design decision is made or changed — e.g. picking a library,
  settling an architecture, defining a feature's behavior, or revisiting a
  prior choice. Also use when the user asks to "write this down", "record
  the decision", "spec this out", or asks what was decided.
---

# Specs-driven development

This project keeps its decisions and designs in version-controlled markdown
under `./specs`. The code says *what* we built; the specs say *what we
decided and why*. Treat `./specs` as the source of truth for intent.

## The rule

When a meaningful decision or design is settled, **write it down in
`./specs` before or alongside the implementation** — never let it live only
in chat history or in someone's head. "Meaningful" means anything a future
contributor (human or agent) would need to understand *why* the code looks
the way it does:

- Technology / dependency choices (and the alternatives rejected).
- Architecture and module boundaries.
- Product/feature behavior and UX intent.
- Visual/interaction design language.
- Protocols, data formats, naming conventions.
- Reversals of earlier decisions.

Skip trivia that the code already makes obvious. When unsure, err toward
writing it down — specs are cheap.

## File format

One decision/design area per file, sequentially numbered:

```
specs/NNNN-kebab-title.md      e.g. specs/0002-technology-stack.md
```

Numbers are zero-padded to 4 digits and never reused. Use the next free
number (check `specs/` first). Each file starts with this frontmatter +
skeleton:

```markdown
# NNNN — Title

- **Status:** accepted | proposed | superseded by [NNNN](NNNN-....md)
- **Date:** YYYY-MM-DD
- **Deciders:** <who>

## Context
What problem / question prompted this. Constraints and goals.

## Decision
What we chose, stated plainly.

## Rationale
Why this over the alternatives. List the main alternatives and why they lost.

## Consequences
What this commits us to, follow-ups, and known trade-offs.
```

Designs (as opposed to point decisions) may use freer structure, but keep
the numbered filename, the title heading, and the Status/Date line.

## Workflow

1. **Before implementing** a non-trivial decision, check `specs/` for an
   existing relevant file.
2. If it exists and you're changing it: update it, or if the direction
   reverses, set the old file's status to `superseded by NNNN` and write a
   new file.
3. If it's new: create `specs/NNNN-title.md` from the skeleton.
4. **Update `specs/README.md`** — the index — with a one-line entry.
5. Keep the spec and the code in sync in the same change.

## Index

`specs/README.md` is a hand-maintained table of contents: one line per
spec (`- [NNNN — Title](NNNN-....md) — one-line summary`), newest grouped
sensibly. Always update it when adding or retiring a spec.
