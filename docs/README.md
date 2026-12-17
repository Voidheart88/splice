# Docs

All project documents live here. The repository root keeps only
`README.md` and `CONTRIBUTING.md`.

| Path | Purpose |
|---|---|
| `changelog.md` | Release history - what changed, when, in which version |
| `todo.md` | The single backlog: open work, roadmap and completed items |
| `status.md` | Where the project stands right now |
| `notes/` | Thoughts: designs, analyses, records, style guide (index and lifecycle in `notes/README.md`) |
| `notes/archive/` | Superseded documents - kept for history, not maintained |
| `papers/` | Reference papers and links |
| `licenses/` | Third-party license inventory |

Rules of the house (from `notes/README.md`):

- One home per fact: history in the changelog, now in the status, next in
  the backlog, why in the notes.
- Notes are ephemeral by default: when their work lands they move to
  `notes/archive/`.
- Generated output (plots, reports, netlists) goes to `reports/`
  (gitignored), never here. Diagrams are committed as SVG.
