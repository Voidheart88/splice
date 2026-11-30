/// Documentation Generator for Splice Elements
/// 
/// This script extracts Rust docstrings from element modules and generates
/// Typst documentation automatically.
/// 
/// Usage: cargo run --bin gen_element_docs

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Represents an extracted element documentation
#[derive(Debug, Clone)]
struct ElementDoc {
    /// Module name (e.g., "resistor", "capacitor")
    name: String,
    /// Module-level docstring
    module_doc: String,
    /// Struct docstring (e.g., ResistorBundle)
    struct_doc: String,
    /// Struct name
    struct_name: String,
    /// Public methods with their docs
    methods: Vec<MethodDoc>,
    /// KiCad/SPICE component prefix
    prefix: Option<&'static str>,
}

#[derive(Debug, Clone)]
struct MethodDoc {
    name: String,
    docstring: String,
    signature: String,
}

fn main() -> io::Result<()> {
    let models_dir = PathBuf::from("src/models");
    let output_dir = PathBuf::from("doc/en/chapters");
    
    // Ensure output directory exists
    fs::create_dir_all(&output_dir)?;
    
    println!("🔍 Scanning element modules in {:?}...", models_dir);
    
    let mut elements = Vec::new();
    
    // Find all element modules
    for entry in fs::read_dir(&models_dir)? {
        let entry = entry?;
        let path = entry.path();
        
        if path.is_dir() {
            let mod_rs = path.join("mod.rs");
            if mod_rs.exists() {
                if let Some(element) = extract_element_docs(&mod_rs)? {
                    println!("  ✓ Found: {}", element.name);
                    elements.push(element);
                }
            }
        }
    }
    
    println!("\n📝 Generating Typst documentation...");
    
    // Generate individual element documentation files
    for element in &elements {
        let output_path = output_dir.join(format!("element_{}.typ", element.name));
        generate_element_typst(element, &output_path)?;
        println!("  ✓ Generated: {:?}", output_path);
    }
    
    // Generate elements index file
    let index_path = output_dir.join("elements_index.typ");
    generate_elements_index(&elements, &index_path)?;
    println!("  ✓ Generated: {:?}", index_path);
    
    println!("\n✅ Documentation generation complete!");
    println!("   Generated {} element documentation files", elements.len());
    
    Ok(())
}

/// Extract documentation from a module file
fn extract_element_docs(path: &Path) -> io::Result<Option<ElementDoc>> {
    let file = fs::File::open(path)?;
    let reader = io::BufReader::new(file);
    
    let mut module_doc_lines = Vec::new();
    let mut struct_doc_lines = Vec::new();
    let mut struct_name = String::new();
    let mut methods = Vec::new();
    
    let mut in_module_doc = true;
    let mut in_struct_def = false;
    let mut in_impl = false;
    let mut current_method_doc = Vec::new();
    let mut current_method_name = String::new();
    let mut current_method_sig = String::new();
    let mut collecting_method = false;
    
    let mut lines: Vec<String> = reader.lines().collect::<Result<_, _>>()?;
    
    // Add a blank line at the end to ensure we process the last method
    lines.push(String::new());
    
    for line in lines {
        let trimmed = line.trim();
        
        // Check for module docstrings (/// at the very beginning of file)
        if in_module_doc {
            if trimmed.starts_with("///") {
                let doc = trimmed.strip_prefix("///").unwrap_or("").trim();
                if !doc.is_empty() {
                    module_doc_lines.push(doc.to_string());
                }
                continue;
            } else if !trimmed.is_empty() && !trimmed.starts_with("//") {
                in_module_doc = false;
            }
        }
        
        // Check for struct definition
        if trimmed.starts_with("pub struct") && trimmed.contains("Bundle") {
            in_struct_def = true;
            // Extract struct name
            if let Some(name) = trimmed
                .strip_prefix("pub struct")
                .unwrap_or("")
                .split_whitespace()
                .next()
            {
                struct_name = name.to_string();
            }
        }
        
        // Collect struct docstrings
        if in_struct_def && trimmed.starts_with("///") {
            let doc = trimmed.strip_prefix("///").unwrap_or("").trim();
            if !doc.is_empty() {
                struct_doc_lines.push(doc.to_string());
            }
            continue;
        }
        
        if in_struct_def && trimmed.starts_with('#') {
            // Still in struct attributes
            continue;
        }
        
        if in_struct_def && trimmed.starts_with('}') {
            in_struct_def = false;
        }
        
        // Check for impl block
        if trimmed.starts_with("impl") {
            in_impl = true;
        }
        
        if in_impl {
            // Check for method docstring
            if trimmed.starts_with("///") {
                let doc = trimmed.strip_prefix("///").unwrap_or("").trim();
                if !doc.is_empty() {
                    current_method_doc.push(doc.to_string());
                }
                continue;
            }
            
            // Check for pub fn
            if trimmed.starts_with("pub fn") {
                if !current_method_doc.is_empty() {
                    // Extract method name
                    let name = trimmed
                        .strip_prefix("pub fn")
                        .unwrap_or("")
                        .split('(')
                        .next()
                        .unwrap_or("")
                        .trim();
                    
                    // Only include getter methods and constructor
                    if name == "new" || !name.starts_with('_') {
                        current_method_name = name.to_string();
                        current_method_sig = trimmed.to_string();
                        collecting_method = true;
                    }
                }
            }
            
            // End of method or impl block
            if (trimmed.starts_with('}') || trimmed.starts_with("pub fn") || trimmed.starts_with("impl")) 
                && collecting_method 
                && !current_method_name.is_empty()
            {
                if !current_method_doc.is_empty() {
                    methods.push(MethodDoc {
                        name: current_method_name.clone(),
                        docstring: current_method_doc.join(" "),
                        signature: current_method_sig.clone(),
                    });
                }
                current_method_doc.clear();
                current_method_name.clear();
                current_method_sig.clear();
                collecting_method = false;
                
                // If this is a new pub fn, start collecting again
                if trimmed.starts_with("pub fn") {
                    let name = trimmed
                        .strip_prefix("pub fn")
                        .unwrap_or("")
                        .split('(')
                        .next()
                        .unwrap_or("")
                        .trim();
                    
                    if name == "new" || !name.starts_with('_') {
                        current_method_name = name.to_string();
                        current_method_sig = trimmed.to_string();
                        collecting_method = true;
                    }
                }
            }
            
            if trimmed.starts_with("impl") && trimmed.contains('{') {
                // New impl block, reset
            }
        }
    }
    
    // Skip if no meaningful documentation found
    if module_doc_lines.is_empty() && struct_doc_lines.is_empty() {
        return Ok(None);
    }
    
    // Determine element name from directory
    let name = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    
    let name_clone = name.clone();
    Ok(Some(ElementDoc {
        name,
        module_doc: format_docstring(&module_doc_lines),
        struct_doc: format_docstring(&struct_doc_lines),
        struct_name,
        methods,
        prefix: get_component_prefix(&name_clone),
    }))
}

/// Generate Typst documentation for a single element
fn generate_element_typst(element: &ElementDoc, output_path: &Path) -> io::Result<()> {
    let mut content = String::new();
    
    // Header
    content.push_str(&format!("= Element: {}\n\n", capitalize(&element.name)));
    
    // Module description
    if !element.module_doc.is_empty() {
        content.push_str(&format!("{}\n\n", element.module_doc));
    }
    
    // Struct description
    if !element.struct_doc.is_empty() && !element.struct_name.is_empty() {
        content.push_str("== Structure\n\n");
        content.push_str(&format!("`{}` - {}\n\n", element.struct_name, element.struct_doc));
    }
    
    // Methods
    if !element.methods.is_empty() {
        content.push_str("== Public API\n\n");
        
        for method in &element.methods {
            content.push_str(&format!("### `{}()`\n\n", method.name));
            
            if !method.docstring.is_empty() {
                // Format the docstring with proper line breaks
                let formatted_doc = method.docstring
                    .replace(" # Arguments ", "\n*Arguments:*\n")
                    .replace(" * ", "\n- ")
                    .replace(" # Returns ", "\n*Returns:*\n");
                content.push_str(&format!("{}\n\n", formatted_doc));
            }
            
            // Show signature for non-trivial methods
            if method.name != "new" && !method.signature.is_empty() {
                content.push_str(&format!("[Example]\n```\n{}\n```\n\n", method.signature));
            }
        }
    }
    
    // KiCad/SPICE prefix info (if applicable)
    if let Some(prefix) = element.prefix {
        content.push_str("== Usage in Netlists\n\n");
        content.push_str(&format!("**KiCad/SPICE Prefix:** `{}`\n\n", prefix));
        content.push_str(&format!("Example: `{}1 1 2 1k` - {} named {}1 with value 1k between nodes 1 and 2\n\n", 
            prefix, element.name, prefix));
    }
    
    fs::write(output_path, content)?;
    Ok(())
}

/// Generate index file listing all elements
fn generate_elements_index(elements: &[ElementDoc], output_path: &Path) -> io::Result<()> {
    let mut content = String::new();
    
    content.push_str("= Circuit Elements Reference\n\n");
    content.push_str("This chapter provides documentation for all circuit elements supported by Splice.\n\n");
    content.push_str("== Overview\n\n");
    
    // Create a table of elements
    content.push_str("| Element | Structure | Description |\n");
    content.push_str("|---------|-----------|-------------|\n");
    
    for element in elements {
        let desc = if !element.struct_doc.is_empty() {
            truncate(&element.struct_doc, 60)
        } else {
            "No description".to_string()
        };
        
        let struct_name = if !element.struct_name.is_empty() {
            format!("`{}`", element.struct_name)
        } else {
            "N/A".to_string()
        };
        
        content.push_str(&format!(
            "| [[#element_{}|{}]] | {} | {} |\n",
            element.name,
            capitalize(&element.name),
            struct_name,
            desc
        ));
    }
    
    content.push_str("\n== Element Documentation\n\n");
    content.push_str("Detailed documentation for each element:\n\n");
    
    for element in elements {
        content.push_str(&format!("- [[#element_{}|{} Element]]\n", element.name, capitalize(&element.name)));
    }
    
    // Include all element files
    content.push_str("\n== Detailed Sections\n\n");
    for element in elements {
        content.push_str(&format!("#include \"element_{}.typ\"\n", element.name));
    }
    
    fs::write(output_path, content)?;
    Ok(())
}

/// Format docstring lines into proper paragraphs
fn format_docstring(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    
    let mut result = String::new();
    let mut current_paragraph = String::new();
    
    for line in lines {
        if line.is_empty() {
            // Empty line indicates paragraph break
            if !current_paragraph.is_empty() {
                if !result.is_empty() {
                    result.push_str("\n\n");
                }
                result.push_str(&current_paragraph);
                current_paragraph.clear();
            }
        } else {
            // Add space between words in same paragraph
            if !current_paragraph.is_empty() {
                current_paragraph.push(' ');
            }
            current_paragraph.push_str(line);
        }
    }
    
    // Add final paragraph
    if !current_paragraph.is_empty() {
        if !result.is_empty() {
            result.push_str("\n\n");
        }
        result.push_str(&current_paragraph);
    }
    
    result
}

/// Capitalize first letter
fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// Truncate string to max length
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len])
    }
}

/// Get component prefix for KiCad/SPICE
fn get_component_prefix(element_name: &str) -> Option<&'static str> {
    match element_name {
        "resistor" => Some("R"),
        "capacitor" => Some("C"),
        "inductor" => Some("L"),
        "vsource" => Some("V"),
        "isource" => Some("I"),
        "diode" => Some("D"),
        "bjt" => Some("Q"),
        "mosfet" => Some("M"),
        _ => None,
    }
}
