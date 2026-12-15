# Documentation Guide

## Overview

Splice's documentation lives in three places:

1. **Rust docstrings** (`///` and `//!`) - the API reference, built with
   `cargo doc --no-deps`. Every public item carries a docstring.
2. **Typst manual** (`doc/en/splice.typ`) - the user and developer manual,
   compiled with `typst compile doc/en/splice.typ`. The chapter sources
   live in `doc/en/chapters/`.
3. **Markdown notes** (`doc/en/*.md`, `notes/*.md`) - status documents,
   design notes and roadmaps.

## Writing Docstrings

Element modules in `src/models/` follow this shape:

```rust
/// The Resistor Module. As every module this module encapsulates everything
/// regarding a resistor bundle. This includes parsing from various formats
/// as well as the conductance-behaviour.
pub mod serde;
pub(crate) mod spice;

/// A structure representing a bundle of resistors.
pub struct ResistorBundle { /* ... */ }

impl ResistorBundle {
    /// Creates a new `ResistorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the resistor bundle.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `value` - The value of the resistor.
    pub fn new(...) { }

    /// Returns the value of the resistor.
    pub fn value(&self) -> Numeric { }
}
```

Conventions:

- **Write docstrings for humans** - clear, concise, with examples.
- **Document all public methods** - especially `new()` and getters.
- **Use standard sections** - `# Arguments`, `# Returns`, `# Errors`.
- **Keep docstrings up-to-date** - update them when changing the API.
- **No TODO/FIXME markers** in docstrings - `scripts/ci.py` rejects them;
  track open work in `notes/todo.md` instead.

## The Typst Manual

```bash
# Compile the full documentation (requires Typst)
typst compile doc/en/splice.typ
```

`doc/en/splice.typ` includes the chapters in order:

- `chapters/intro.typ` - introduction
- `chapters/user_manual.typ` - usage and netlist syntax
- `chapters/architecture.typ` - architecture and design decisions
- `chapters/elements_index.typ` - element reference index

When adding a new circuit element, add a reference page
`chapters/element_<name>.typ` and reference it from `elements_index.typ`.

## Related Files

- `doc/en/splice.typ` - main documentation file
- `doc/en/chapters/` - manual chapters and element reference pages
- `doc/en/architecture.md` - architecture overview (markdown)
- `doc/en/PROJECT_STATUS.md` - current status and roadmap
