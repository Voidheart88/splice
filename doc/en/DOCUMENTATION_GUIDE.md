# Documentation Generation Guide

## Overview

Splice includes an automated documentation generation system that extracts Rust docstrings from element modules and generates Typst documentation automatically.

## How It Works

The documentation generator (`scripts/gen_element_docs.rs`) performs the following steps:

1. **Scans** `src/models/` directory for element modules
2. **Parses** Rust source files to extract:
   - Module-level docstrings (`///` comments)
   - Struct definitions and their documentation
   - Public method signatures and documentation
3. **Generates** Typst documentation files:
   - Individual element pages (`element_<name>.typ`)
   - Index page with cross-references (`elements_index.typ`)

## Usage

### Generate Documentation

```bash
# Run the documentation generator
cargo run --bin gen_element_docs
```

This will:
- Scan all element modules in `src/models/`
- Generate Typst files in `doc/en/chapters/`
- Output a summary of generated files

### Output Files

The generator creates:

1. **Element Pages** (`element_<name>.typ`):
   - Module description
   - Public API documentation
   - Method signatures with examples
   - KiCad/SPICE prefix information

2. **Index Page** (`elements_index.typ`):
   - Overview table of all elements
   - Cross-references to individual pages
   - Includes all element files

### Example Output

For a resistor module with docstrings:

```rust
/// The Resistor Module. As every module this module encapsulates everything 
/// regarding a resistor bundle. This includes parsing from various formats 
/// as well as the conductance-behaviour.
pub mod serde;
pub(crate) mod spice;

/// A structure representing a bundle of resistors.
pub struct ResistorBundle {
    // ...
}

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

Generates:

```typst
= Element: Resistor

The Resistor Module. As every module this module encapsulates everything 
regarding a resistor bundle. This includes parsing from various formats 
as well as the conductance-behaviour.

== Public API

### `new()`

Creates a new `ResistorBundle` object.

*Arguments:*
- `name` - The name of the resistor bundle.
- `node0` - The name of the first node.
- `node1` - The name of the second node.
- `value` - The value of the resistor.

*Returns:*
A new `ResistorBundle` object.

### `value()`

Returns the value of the resistor.

== Usage in Netlists

**KiCad/SPICE Prefix:** `R`

Example: `R1 1 2 1k` - resistor named R1 with value 1k between nodes 1 and 2
```

## Docstring Format

For best results, follow this format in your Rust code:

### Module Docstrings

Place at the very top of `mod.rs`:

```rust
/// The <Element> Module. As every module this module encapsulates everything 
/// regarding this bundle. This includes parsing from various formats as well 
/// as the conductance-behaviour.
```

### Struct Docstrings

```rust
/// A structure representing a bundle of <elements>.
pub struct ElementBundle {
    // fields...
}
```

### Method Docstrings

```rust
/// Creates a new `ElementBundle` object.
///
/// # Arguments
///
/// * `name` - The name of the element bundle.
/// * `node0` - The first node.
/// * `node1` - The second node.
/// * `value` - The element value.
///
/// # Returns
///
/// A new `ElementBundle` object.
pub fn new(...) { }

/// Returns the value of the element.
pub fn value(&self) -> Numeric { }
```

## Supported Elements

The generator automatically detects and documents:

- **Passive Elements:** Resistor, Capacitor, Inductor
- **Sources:** Voltage/Current sources (DC, step, pulse, sine)
- **Semiconductors:** Diode, BJT, MOSFET
- **Controlled Sources:** VCVS, VCCS, CCCS, CCVS
- **Special:** Integrator, Summer, Coupled Inductors

## Integration with Typst

The generated files are designed to be included in your main Typst document:

```typst
// In splice.typ
#include "chapters/elements_index.typ"
```

This includes:
- Element overview table
- All individual element documentation

## Customization

### Adding New Elements

1. Create a new module in `src/models/<element_name>/`
2. Add proper docstrings following the format above
3. Run `cargo run --bin gen_element_docs`
4. The new element will be automatically included

### Modifying Output Format

Edit `scripts/gen_element_docs.rs`:
- `generate_element_typst()` - Controls individual element formatting
- `generate_elements_index()` - Controls index page layout
- `format_docstring()` - Controls docstring text formatting

### Component Prefixes

To add or modify KiCad/SPICE prefixes, update `get_component_prefix()`:

```rust
fn get_component_prefix(element_name: &str) -> Option<&'static str> {
    match element_name {
        "resistor" => Some("R"),
        "capacitor" => Some("C"),
        // Add new mappings here
        _ => None,
    }
}
```

## Troubleshooting

### Missing Documentation

If an element's documentation is missing:
1. Ensure `mod.rs` exists in the element directory
2. Check that docstrings use `///` (not `//`)
3. Verify the module has a `pub struct *Bundle` definition

### Formatting Issues

If docstrings appear on one line:
- The `format_docstring()` function handles paragraph breaks
- Empty lines in docstrings create paragraph breaks
- Arguments are automatically formatted as lists

### Compilation Errors

If the generator fails to compile:
1. Check for Rust syntax errors in `gen_element_docs.rs`
2. Ensure all dependencies are available
3. Run `cargo check --bin gen_element_docs`

## Best Practices

1. **Write docstrings for humans** - Clear, concise, with examples
2. **Document all public methods** - Especially `new()` and getters
3. **Use standard sections** - `# Arguments`, `# Returns`, `# Errors`
4. **Keep docstrings up-to-date** - Update when changing API
5. **Regenerate after changes** - Run generator after modifying docstrings

## Future Enhancements

Potential improvements:
- [ ] Generate PDF documentation with Typst
- [ ] Add cross-references between related elements
- [ ] Include example circuits in documentation
- [ ] Generate SPICE syntax reference
- [ ] Add search functionality to generated docs

## Related Files

- `scripts/gen_element_docs.rs` - Documentation generator
- `doc/en/chapters/elements_index.typ` - Generated index
- `doc/en/chapters/element_*.typ` - Generated element pages
- `doc/en/splice.typ` - Main documentation file

---

**For more information, see:** `CONTRIBUTING.md` and `doc/en/PROJECT_STATUS.md`
