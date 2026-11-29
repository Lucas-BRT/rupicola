use crate::components::{
    display::{moment, section_head},
    form::{field, select_field, stack_form, text_area},
};
use crate::views::design_system::design_studio;
use crate::{Account, auth::Role, media, project::AssetOption, records, systems::Studio};
use rupicola_api::{DesignEntry, DesignKind};
use std::collections::BTreeSet;
use topcoat::{
    Result,
    context::{Cx, context},
    view::{View, attributes, component, view},
};

/// The design tab's content: the studio, then the records.
#[component]
pub async fn design_tab(
    cx: &Cx,
    base: &str,
    role: Role,
    tab: &str,
    records: Vec<DesignEntry>,
    all_assets: Vec<AssetOption>,
    studio: Studio,
) -> Result<impl View> {
    let account = context::<Account>(cx);
    Ok(view! {
        let superseded: BTreeSet<&str> = records::superseded_design(&records);
        design_studio(account: account, role: role, base: base, tab: tab, studio: &studio)
        if tab == "records" {
            if role == Role::Owner {
                record_editor(base: base, token: &account.csrf, records: &records, superseded: &superseded, all_assets: &all_assets)
            }
            if records.is_empty() {
                <section class="empty">
                    <h2>"No design records yet"</h2>
                    <p>"Record the brief, art direction, tactics, and decisions as the design takes shape."</p>
                    if role == Role::Owner {
                        <div class="empty-action">
                            <button class="button primary" type="button" data-open-target="design-record-editor">"Add first design record"</button>
                        </div>
                    }
                </section>
            }
            for kind in DesignKind::ALL {
                if records.iter().any(|entry| entry.entry.kind == *kind && !superseded.contains(entry.id.as_str())) {
                    design_chapter(kind: *kind, records: &records, superseded: &superseded)
                }
            }
            if !superseded.is_empty() {
                history(records: &records, superseded: &superseded)
            }
        }
    })
}

/// The form that records a design brief, direction, tactic or decision.
#[component]
async fn record_editor(
    cx: &Cx,
    base: &str,
    token: &str,
    records: &[DesignEntry],
    superseded: &BTreeSet<&str>,
    all_assets: &[AssetOption],
) -> Result<impl View> {
    Ok(view! {
        <details id="design-record-editor" class="surface panel-padding design-editor">
            <summary>"Add or revise a design record"</summary>
            stack_form(action: format!("{base}/design/record"), token: token,
                select_field(id: "design-kind", name: "kind", label: "Record type",
                    <option value="brief">"Brief"</option><option value="direction">"Art direction"</option>
                    <option value="tactic">"Tactic"</option><option value="decision">"Decision"</option>
                )
                field(id: "design-title", name: "title", label: "Title",
                    attrs: attributes! { required="" maxlength="200" })
                text_area(id: "design-note", name: "note", label: "Rationale",
                    attrs: attributes! { required="" maxlength="4000" rows="5" })
                select_field(id: "design-status", name: "status", label: "Status",
                    <option value="proposed">"Proposed"</option><option value="adopted">"Adopted"</option><option value="rejected">"Rejected"</option>
                )
                field(id: "design-surface", name: "surface", label: "Surface (optional)",
                    attrs: attributes! { maxlength="200" })
                field(id: "design-reference", name: "reference", label: "Reference URL (optional)",
                    attrs: attributes! { type="url" maxlength="2048" })
                select_field(id: "design-evidence", name: "evidence", label: "Capture evidence (optional)",
                    <option value="">"None"</option>
                    for asset in all_assets.iter().take(80) {
                        <option value=(records::artifact_of(&asset.url))>(asset.kind) " · " (&asset.name) " (" (&asset.scenario) ")"</option>
                    }
                )
                if !records.is_empty() {
                    select_field(id: "design-replaces", name: "supersedes", label: "Replace an active record of the same type (optional)",
                        <option value="">"None"</option>
                        for entry in records.iter().filter(|entry| !superseded.contains(entry.id.as_str())) {
                            <option value=(&entry.id)>(entry.entry.kind.label()) " · " (&entry.entry.title)</option>
                        }
                    )
                }
                <button class="button primary" type="submit">"Save design record"</button>
            )
        </details>
    })
}

/// The active records of one kind.
#[component]
async fn design_chapter(
    cx: &Cx,
    kind: DesignKind,
    records: &[DesignEntry],
    superseded: &BTreeSet<&str>,
) -> Result<impl View> {
    Ok(view! {
        <section class="surface captures-ledger design-chapter">
            section_head(title: kind.label().to_owned())
            <ul class="findings-list">
                for entry in records.iter().filter(|entry| entry.entry.kind == kind && !superseded.contains(entry.id.as_str())) {
                    record_item(entry: entry)
                }
            </ul>
        </section>
    })
}

/// One design record with its status, author, time and links.
#[component]
async fn record_item(cx: &Cx, entry: &DesignEntry) -> Result<impl View> {
    Ok(view! {
        <li>
            <h3>(&entry.entry.title)</h3>
            <p class="muted">(entry.entry.status.label())
                if let Some(surface) = &entry.entry.surface { " · " (surface) }
                if let Some(author) = &entry.author { " · " (author.as_str()) }
                " · " moment(epoch_ms: records::millis(entry.created_at))
            </p>
            <p class="whitespace-pre-wrap">(&entry.entry.note)</p>
            if let Some(url) = entry.entry.reference.as_deref().filter(|url| url.starts_with("https://") || url.starts_with("http://")) {
                <a href=(url) rel="noreferrer">"Design reference"</a>
            }
            if let Some(artifact) = entry.entry.evidence.as_ref() {
                " " <a href=(media::url(artifact.as_str()))>"Capture evidence"</a>
            }
        </li>
    })
}

/// The records that later ones replaced.
#[component]
async fn history(
    cx: &Cx,
    records: &[DesignEntry],
    superseded: &BTreeSet<&str>,
) -> Result<impl View> {
    Ok(view! {
        <section class="surface panel-padding">
            <details>
                <summary>"Decision and design history"</summary>
                <ul class="findings-list">
                    for entry in records.iter().filter(|entry| superseded.contains(entry.id.as_str())) {
                        <li>
                            <h3>(&entry.entry.title)</h3>
                            <p class="muted">(entry.entry.kind.label()) " · " (entry.entry.status.label()) " · Superseded"</p>
                            <p class="whitespace-pre-wrap">(&entry.entry.note)</p>
                        </li>
                    }
                </ul>
            </details>
        </section>
    })
}
