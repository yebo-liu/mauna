//! Output when stdout is not a terminal: outline, search results or a preview.

use anyhow::Result;

use crate::document::*;
use crate::Cli;

enum Mode {
    Outline,
    Search(String),
    Preview,
}

pub async fn run_non_interactive(document: Document, cli: &Cli) -> Result<()> {
    let search_results = cli
        .search
        .as_deref()
        .map(|q| crate::document::search_document(&document, q))
        .unwrap_or_default();
    let mode = if cli.outline {
        Mode::Outline
    } else if let Some(q) = &cli.search {
        Mode::Search(q.clone())
    } else {
        Mode::Preview
    };

    match mode {
        Mode::Outline => {
            // Show outline
            let outline = crate::document::generate_outline(&document);
            println!("Document Outline:");
            println!("================");
            for item in outline {
                let indent = "  ".repeat((item.level.saturating_sub(1)) as usize);
                println!("{}{}", indent, item.title);
            }
        }
        Mode::Search(query) => {
            // Show search results
            println!("Search Results for '{}':", query);
            println!("==============================");
            for (i, result) in search_results.iter().enumerate() {
                println!("{}. {}", i + 1, result.text.trim());
                println!();
            }
            if search_results.is_empty() {
                println!("No results found.");
            }
        }
        Mode::Preview => {
            // Default: show basic document info and content preview
            println!("Document: {}", document.title);
            println!("Pages: {}", document.metadata.page_count);
            println!("Words: {}", document.metadata.word_count);
            println!();
            println!("Content Preview:");
            println!("================");

            // Show first few elements with proper formatting
            let preview_count = std::cmp::min(document.elements.len(), 20);
            for element in &document.elements[0..preview_count] {
                match element {
                    DocumentElement::Heading {
                        level,
                        text,
                        number,
                        ..
                    } => {
                        let prefix = match level {
                            1 => "# ",
                            2 => "## ",
                            _ => "### ",
                        };
                        let heading_text = if let Some(number) = number {
                            format!("{number} {text}")
                        } else {
                            text.clone()
                        };
                        println!("{prefix}{heading_text}");
                        println!();
                    }
                    DocumentElement::Paragraph { runs } => {
                        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
                        println!("{text}");
                        println!();
                    }
                    DocumentElement::List { items, ordered } => {
                        for (i, item) in items.iter().enumerate() {
                            let bullet = item.bullet(i + 1, *ordered, "• ");
                            let indent = "  ".repeat(item.level as usize);
                            let item_text: String =
                                item.runs.iter().map(|run| run.text.as_str()).collect();
                            println!("{indent}{bullet}{item_text}");
                        }
                        println!();
                    }
                    DocumentElement::Table { .. } => {
                        println!("[Table content - use --export csv to view]");
                        println!();
                    }
                    DocumentElement::Image {
                        description,
                        image_path,
                        ..
                    } => {
                        if let Some(path) = image_path {
                            // Try to display the image inline using terminal protocols
                            match crate::terminal_image::TerminalImageRenderer::with_options(
                                document.image_options.max_width,
                                document.image_options.max_height,
                                document.image_options.scale,
                            )
                            .render_image_from_path(path, description)
                            {
                                Ok(_) => {
                                    // Image displayed successfully
                                    println!();
                                }
                                Err(_) => {
                                    // Fallback to text description
                                    println!("📷 [Image: {description}]");
                                    println!();
                                }
                            }
                        } else {
                            println!("📷 [Image: {description}]");
                            println!();
                        }
                    }
                    DocumentElement::Equation { latex, .. } => {
                        println!("📐 Equation: {latex}");
                        println!();
                    }
                    DocumentElement::Fold { title, .. } => println!("{title}\n"),
                    DocumentElement::CodeBlock { text, .. } => {
                        println!("{text}");
                        println!();
                    }
                    DocumentElement::TextBox { lines } => {
                        for line in lines {
                            println!("│ {line}");
                        }
                        println!();
                    }
                    DocumentElement::PageBreak => {
                        println!("---");
                        println!();
                    }
                }
            }

            if document.elements.len() > preview_count {
                println!(
                    "... and {} more elements",
                    document.elements.len() - preview_count
                );
                println!();
            }

            println!(
                "Use --export to save full content, or run in an interactive terminal for full UI."
            );
        }
    }

    Ok(())
}
