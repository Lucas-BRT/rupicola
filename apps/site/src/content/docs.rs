use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, html};

/// Rendered HTML is roughly twice the size of its Markdown source.
const HTML_EXPANSION: usize = 2;

#[derive(Clone, Copy)]
pub struct DocPage {
    pub slug: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub source_path: &'static str,
    pub markdown: &'static str,
}

macro_rules! doc_page {
    ($slug:literal, $group:literal, $title:literal, $path:literal) => {
        DocPage {
            slug: $slug,
            group: $group,
            title: $title,
            source_path: $path,
            markdown: include_str!(concat!("../../../../", $path)),
        }
    };
}

pub const DOCS: &[DocPage] = &[
    // Getting Started
    doc_page!(
        "overview",
        "Getting Started",
        "README & CLI Reference",
        "README.md"
    ),
    doc_page!(
        "skill",
        "Getting Started",
        "SKILL.md Entrypoint",
        "SKILL.md"
    ),
    // Core Rules
    doc_page!(
        "common",
        "Core Rules",
        "Shared Rules (common.md)",
        "reference/common.md"
    ),
    doc_page!(
        "visual-verification",
        "Core Rules",
        "Visual Verification",
        "reference/visual-verification.md"
    ),
    doc_page!(
        "critique",
        "Core Rules",
        "Visual Critique",
        "reference/critique.md"
    ),
    doc_page!(
        "architecture",
        "Core Rules",
        "Architecture Criteria",
        "reference/architecture.md"
    ),
    // Workflows
    doc_page!(
        "workflows/plan",
        "Workflows",
        "Plan Workflow",
        "reference/workflows/plan.md"
    ),
    doc_page!(
        "workflows/build",
        "Workflows",
        "Build Workflow",
        "reference/workflows/build.md"
    ),
    doc_page!(
        "workflows/review",
        "Workflows",
        "Review Workflow",
        "reference/workflows/review.md"
    ),
    doc_page!(
        "workflows/improve",
        "Workflows",
        "Improve Workflow",
        "reference/workflows/improve.md"
    ),
    // UX Principles
    doc_page!(
        "ux/layout",
        "UX Principles",
        "Layout",
        "reference/ux/layout.md"
    ),
    doc_page!(
        "ux/typography",
        "UX Principles",
        "Typography",
        "reference/ux/typography.md"
    ),
    doc_page!(
        "ux/color",
        "UX Principles",
        "Color",
        "reference/ux/color.md"
    ),
    doc_page!(
        "ux/motion",
        "UX Principles",
        "Motion",
        "reference/ux/motion.md"
    ),
    doc_page!(
        "ux/accessibility",
        "UX Principles",
        "Accessibility",
        "reference/ux/accessibility.md"
    ),
    doc_page!(
        "ux/content",
        "UX Principles",
        "Content & Copy",
        "reference/ux/content.md"
    ),
    // Environments
    doc_page!(
        "environments/web",
        "Environments",
        "Web Environment",
        "reference/environments/web.md"
    ),
    doc_page!(
        "environments/desktop",
        "Environments",
        "Desktop Environment",
        "reference/environments/desktop.md"
    ),
    doc_page!(
        "environments/webview",
        "Environments",
        "Webview Environment",
        "reference/environments/webview.md"
    ),
    // Frameworks
    doc_page!(
        "frameworks/topcoat",
        "Frameworks",
        "Topcoat",
        "reference/frameworks/topcoat.md"
    ),
    doc_page!(
        "frameworks/iced",
        "Frameworks",
        "Iced",
        "reference/frameworks/iced.md"
    ),
    doc_page!(
        "frameworks/leptos",
        "Frameworks",
        "Leptos",
        "reference/frameworks/leptos.md"
    ),
    doc_page!(
        "frameworks/dioxus",
        "Frameworks",
        "Dioxus",
        "reference/frameworks/dioxus.md"
    ),
    doc_page!(
        "frameworks/gpui",
        "Frameworks",
        "GPUI",
        "reference/frameworks/gpui.md"
    ),
    doc_page!(
        "frameworks/gtk4",
        "Frameworks",
        "GTK4",
        "reference/frameworks/gtk4.md"
    ),
];

pub fn find_doc(slug: &str) -> Option<&'static DocPage> {
    let clean = slug.trim_matches('/').trim_end_matches(".md");
    if clean.is_empty() {
        return Some(&DOCS[0]);
    }
    DOCS.iter().find(|d| d.slug == clean)
}

fn rewrite_link(current_source: &str, dest: &str) -> Option<String> {
    if dest.starts_with("http://") || dest.starts_with("https://") || dest.starts_with('#') {
        return None;
    }
    let (path_part, frag) = match dest.split_once('#') {
        Some((p, f)) => (p, Some(f)),
        None => (dest, None),
    };
    if !matches!(path_part.rsplit_once('.'), Some((_, "md"))) {
        return None;
    }

    let base_dir = current_source.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut parts: Vec<&str> = if base_dir.is_empty() {
        Vec::new()
    } else {
        base_dir.split('/').collect()
    };
    for seg in path_part.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let resolved = parts.join("/");
    let found = DOCS.iter().find(|d| d.source_path == resolved)?;
    let mut out = format!("/docs/{}", found.slug);
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    Some(out)
}

pub fn render_markdown(doc: &DocPage) -> String {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(doc.markdown, opts).map(|ev| match ev {
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => {
            let rewritten = rewrite_link(doc.source_path, &dest_url)
                .map(CowStr::from)
                .unwrap_or(dest_url);
            Event::Start(Tag::Link {
                link_type,
                dest_url: rewritten,
                title,
                id,
            })
        }
        other => other,
    });
    let mut html_out = String::with_capacity(doc.markdown.len() * HTML_EXPANSION);
    html::push_html(&mut html_out, parser);
    html_out
}
