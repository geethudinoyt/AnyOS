//! Setup recipes (items 33 and 148).
//!
//! A recipe is a small safe JSON document that records the packs, apps and
//! role preset a machine was set up with - never passwords, tokens or files.
//! Recipes can be saved from a running machine, read from a local file or
//! fetched from a URL with a preview, then applied to another running machine
//! with a live progress log.

use crate::{apps, audit, clock, onboarding, packs, store, vm};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::ipc::Channel;

const MAX_RECIPE_BYTES: usize = 256 * 1024;
const MAX_ITEMS: usize = 32;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SetupRecipe {
    pub schema: u32,
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub packs: Vec<String>,
    #[serde(default)]
    pub apps: Vec<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub source: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct RecipeNamedItem {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct RecipePreview {
    pub recipe: SetupRecipe,
    pub pack_items: Vec<RecipeNamedItem>,
    pub app_items: Vec<RecipeNamedItem>,
    pub unknown_packs: Vec<String>,
    pub unknown_apps: Vec<String>,
    pub role_name: Option<String>,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct RecipeEvent {
    pub stage: String,
    pub line: String,
    pub done: bool,
    pub ok: bool,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn normalize_recipe(mut recipe: SetupRecipe) -> Result<SetupRecipe, String> {
    if recipe.schema != 1 || recipe.kind != "anyos-recipe" {
        return Err(
            "That file is not an AnyOS setup recipe (expected schema 1 and kind \"anyos-recipe\")."
                .into(),
        );
    }
    recipe.name = recipe.name.trim().to_string();
    if recipe.name.is_empty() || recipe.name.chars().count() > 80 {
        return Err("The recipe needs a name between 1 and 80 characters.".into());
    }
    recipe.description = recipe.description.trim().chars().take(500).collect();
    if recipe.packs.len() > MAX_ITEMS || recipe.apps.len() > MAX_ITEMS {
        return Err("The recipe lists too many packs or apps (32 each maximum).".into());
    }
    let mut seen = std::collections::HashSet::new();
    let mut packs = Vec::new();
    for id in recipe.packs.iter().map(|s| s.trim().to_string()) {
        if !valid_id(&id) {
            return Err(format!("The recipe contains an invalid pack id: {id}"));
        }
        if seen.insert(format!("p:{id}")) {
            packs.push(id);
        }
    }
    recipe.packs = packs;
    let mut seen = std::collections::HashSet::new();
    let mut apps = Vec::new();
    for id in recipe.apps.iter().map(|s| s.trim().to_string()) {
        if !valid_id(&id) {
            return Err(format!("The recipe contains an invalid app id: {id}"));
        }
        if seen.insert(format!("a:{id}")) {
            apps.push(id);
        }
    }
    recipe.apps = apps;
    recipe.role = recipe
        .role
        .take()
        .map(|r| r.trim().to_ascii_lowercase())
        .filter(|r| !r.is_empty())
        .map(|r| {
            if onboarding::valid_role(&r) {
                Ok(r)
            } else {
                Err(format!("The recipe uses an unknown role preset: {r}"))
            }
        })
        .transpose()?;
    recipe.source = recipe.source.chars().take(160).collect();
    Ok(recipe)
}

fn preview_inner(recipe: SetupRecipe, source_url: Option<String>) -> Result<RecipePreview, String> {
    let recipe = normalize_recipe(recipe)?;
    let pack_catalog = packs::list();
    let mut pack_items = Vec::new();
    let mut unknown_packs = Vec::new();
    for id in &recipe.packs {
        if let Some(p) = pack_catalog.iter().find(|p| p.id == *id) {
            pack_items.push(RecipeNamedItem {
                id: id.clone(),
                name: p.name.clone(),
            });
        } else {
            unknown_packs.push(id.clone());
        }
    }
    let mut app_items = Vec::new();
    let mut unknown_apps = Vec::new();
    for id in &recipe.apps {
        if let Some(a) = apps::catalog_entry(id) {
            app_items.push(RecipeNamedItem {
                id: id.clone(),
                name: a.name,
            });
        } else {
            unknown_apps.push(id.clone());
        }
    }
    let role_name = recipe
        .role
        .as_ref()
        .and_then(|r| onboarding::role_info(r))
        .map(|r| r.name);
    let mut parts = Vec::new();
    if !pack_items.is_empty() {
        parts.push(format!(
            "{} pack{}",
            pack_items.len(),
            if pack_items.len() == 1 { "" } else { "s" }
        ));
    }
    if !app_items.is_empty() {
        parts.push(format!(
            "{} app{}",
            app_items.len(),
            if app_items.len() == 1 { "" } else { "s" }
        ));
    }
    if let Some(role) = &role_name {
        parts.push(format!("{role} role"));
    }
    let summary = if parts.is_empty() {
        "No packs, apps or role are selected in this recipe.".to_string()
    } else {
        format!("Installs {} (no credentials or files).", parts.join(", "))
    };
    Ok(RecipePreview {
        recipe,
        pack_items,
        app_items,
        unknown_packs,
        unknown_apps,
        role_name,
        summary,
        source_url,
    })
}

fn parse_recipe(raw: &str) -> Result<SetupRecipe, String> {
    // Windows editors and Set-Content often add a UTF-8 BOM; accept it.
    let raw = raw.trim_start_matches('\u{feff}').trim();
    serde_json::from_str::<SetupRecipe>(raw)
        .map_err(|e| format!("That is not valid AnyOS recipe JSON: {e}"))
}

/// Save the running machine's installed packs, apps and role as a recipe.
#[tauri::command]
pub fn export_setup_recipe(id: String, dest_path: String) -> Result<String, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err(
            "Start the machine first - AnyOS reads its installed packs and apps while it runs."
                .into(),
        );
    }
    let installed_packs = packs::list_installed_packs(id.clone()).unwrap_or_default();
    let installed_apps = apps::list_installed_apps(id.clone()).unwrap_or_default();
    let recipe = SetupRecipe {
        schema: 1,
        kind: "anyos-recipe".into(),
        name: format!("{} setup", rec.name),
        description: format!(
            "Packs, apps and role preset from {} ({} on this PC).",
            rec.name, rec.distro_name
        ),
        created_at: clock::utc_rfc3339(),
        packs: installed_packs.clone(),
        apps: installed_apps.clone(),
        role: rec.role.clone().filter(|r| onboarding::valid_role(r)),
        source: format!("AnyOS {}", env!("CARGO_PKG_VERSION")),
    };
    let dest = {
        let trimmed = dest_path.trim();
        if trimmed.is_empty() {
            return Err("Choose where to save the recipe.".into());
        }
        let mut p = std::path::PathBuf::from(trimmed);
        if p.extension().is_none() {
            p.set_extension("json");
        }
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        p
    };
    std::fs::write(
        &dest,
        serde_json::to_string_pretty(&recipe).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Could not save the recipe: {e}"))?;
    let message = format!(
        "Saved recipe with {} pack{} and {} app{} (no credentials or files).",
        installed_packs.len(),
        if installed_packs.len() == 1 { "" } else { "s" },
        installed_apps.len(),
        if installed_apps.len() == 1 { "" } else { "s" }
    );
    audit::record("recipe.export", &format!("{message} from {}", rec.name));
    Ok(message)
}

/// Read a recipe JSON file and return a preview (unknown ids are listed,
/// never installed).
#[tauri::command]
pub fn read_setup_recipe_file(path: String) -> Result<RecipePreview, String> {
    let meta =
        std::fs::metadata(path.trim()).map_err(|e| format!("Could not read the recipe: {e}"))?;
    if meta.len() as usize > MAX_RECIPE_BYTES {
        return Err("That recipe file is too large (256 KB maximum).".into());
    }
    let raw = std::fs::read_to_string(path.trim())
        .map_err(|e| format!("Could not read the recipe: {e}"))?;
    preview_inner(parse_recipe(&raw)?, None)
}

fn allowed_recipe_url(raw: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(raw.trim()).map_err(|_| "That is not a valid URL.".to_string())?;
    match url.scheme() {
        "https" => {}
        "http" => {
            let host = url.host_str().unwrap_or("");
            if !(host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1") {
                return Err(
                    "Recipe URLs must use https:// (plain http:// is only allowed for localhost)."
                        .into(),
                );
            }
        }
        _ => return Err("Recipe URLs must start with https:// (or http://localhost).".into()),
    }
    Ok(url)
}

/// Fetch a recipe from a URL and return a preview without installing anything.
/// Only https URLs (or localhost for local testing) are allowed, and the
/// download is capped at 256 KB.
#[tauri::command]
pub async fn fetch_setup_recipe(url: String) -> Result<RecipePreview, String> {
    use futures_util::StreamExt;
    let parsed = allowed_recipe_url(&url)?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .user_agent(format!("AnyOS/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client
        .get(parsed.clone())
        .send()
        .await
        .map_err(|e| format!("Could not fetch the recipe: {e}"))?;
    if !res.status().is_success() {
        return Err(format!(
            "The recipe URL answered with HTTP {}.",
            res.status()
        ));
    }
    if let Some(len) = res.content_length() {
        if len as usize > MAX_RECIPE_BYTES {
            return Err("That recipe is too large (256 KB maximum).".into());
        }
    }
    let mut bytes: Vec<u8> = Vec::new();
    let mut stream = res.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Could not download the recipe: {e}"))?;
        if bytes.len() + chunk.len() > MAX_RECIPE_BYTES {
            return Err("That recipe is too large (256 KB maximum).".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let text = String::from_utf8(bytes).map_err(|_| "The recipe is not UTF-8 text.".to_string())?;
    preview_inner(parse_recipe(&text)?, Some(parsed.to_string()))
}

fn recipe_task_guard(vm_id: &str, recipe: &SetupRecipe) -> crate::storage::TaskGuard {
    let catalog = packs::list();
    let mut disk = 0u64;
    for id in &recipe.packs {
        if let Some(p) = catalog.iter().find(|p| p.id == *id) {
            disk = disk.saturating_add(p.disk_mb as u64);
        }
    }
    crate::storage::begin_task(
        vm_id,
        format!("Applying recipe: {}", recipe.name),
        if disk > 0 { Some(disk) } else { None },
    )
}

fn forward_script(
    ssh_port: u16,
    user: &str,
    script: &str,
    stage: &str,
    done_marker: &str,
    on_event: &Channel<RecipeEvent>,
) -> bool {
    let mut ok = false;
    let finished = vm::ssh_script(ssh_port, user, script, |line| {
        let done = line.contains(done_marker);
        if done {
            ok = true;
        }
        let _ = on_event.send(RecipeEvent {
            stage: stage.to_string(),
            line: line.to_string(),
            done,
            ok: done,
        });
    });
    finished && ok
}

/// Apply selected items from a recipe to a running machine, streaming one
/// progress log over `on_event`. The command returns immediately and works
/// in a background thread; nothing is installed unless listed here.
#[tauri::command]
pub fn apply_setup_recipe(
    id: String,
    recipe: SetupRecipe,
    packs_to_install: Vec<String>,
    apps_to_install: Vec<String>,
    apply_role: bool,
    on_event: Channel<RecipeEvent>,
) -> Result<(), String> {
    let recipe = normalize_recipe(recipe)?;
    let pack_ids: Vec<String> = recipe
        .packs
        .iter()
        .filter(|p| {
            packs_to_install.iter().any(|x| x == *p) && packs::list().iter().any(|k| k.id == **p)
        })
        .cloned()
        .collect();
    let app_ids: Vec<String> = recipe
        .apps
        .iter()
        .filter(|a| apps_to_install.iter().any(|x| x == *a) && apps::catalog_entry(a).is_some())
        .cloned()
        .collect();
    let role = if apply_role {
        recipe.role.clone().filter(|r| onboarding::valid_role(r))
    } else {
        None
    };
    if pack_ids.is_empty() && app_ids.is_empty() && role.is_none() {
        return Err("Select at least one pack, app or the role preset to apply.".into());
    }
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) {
        return Err(
            "Start the machine first - a recipe installs inside the running Linux machine.".into(),
        );
    }
    let ssh_port = rec.ssh_port;
    let user = rec.user();
    let vm_id = rec.id.clone();
    let vm_name = rec.name.clone();
    let recipe_name = recipe.name.clone();

    std::thread::spawn(move || {
        let _task = recipe_task_guard(&vm_id, &recipe);
        let total = pack_ids.len() + app_ids.len() + usize::from(role.is_some());
        let mut completed = 0usize;
        for pack_id in &pack_ids {
            let stage = format!("pack:{pack_id}");
            let _ = on_event.send(RecipeEvent {
                stage: stage.clone(),
                line: format!("Preparing pack {pack_id}..."),
                done: false,
                ok: false,
            });
            let plan = packs::recipe_install_plan(pack_id, None, &user);
            let (name, script, _) = match plan {
                Ok(v) => v,
                Err(e) => {
                    let _ = on_event.send(RecipeEvent {
                        stage,
                        line: e,
                        done: true,
                        ok: false,
                    });
                    return;
                }
            };
            let _ = on_event.send(RecipeEvent {
                stage: stage.clone(),
                line: format!("Installing {name}..."),
                done: false,
                ok: false,
            });
            if !forward_script(
                ssh_port,
                &user,
                &script,
                &stage,
                "ANYOS_PACK_DONE",
                &on_event,
            ) {
                let _ = on_event.send(RecipeEvent {
                    stage,
                    line: format!("The {name} pack did not finish installing."),
                    done: true,
                    ok: false,
                });
                return;
            }
            completed += 1;
        }
        for app_id in &app_ids {
            let stage = format!("app:{app_id}");
            let _ = on_event.send(RecipeEvent {
                stage: stage.clone(),
                line: format!("Preparing app {app_id}..."),
                done: false,
                ok: false,
            });
            let (name, script) = match apps::recipe_install_script(ssh_port, &user, app_id) {
                Ok(v) => v,
                Err(e) => {
                    let _ = on_event.send(RecipeEvent {
                        stage,
                        line: e,
                        done: true,
                        ok: false,
                    });
                    return;
                }
            };
            let _ = on_event.send(RecipeEvent {
                stage: stage.clone(),
                line: format!("Installing {name}..."),
                done: false,
                ok: false,
            });
            if !forward_script(
                ssh_port,
                &user,
                &script,
                &stage,
                "ANYOS_APP_DONE",
                &on_event,
            ) {
                let _ = on_event.send(RecipeEvent {
                    stage,
                    line: format!("{name} did not finish installing."),
                    done: true,
                    ok: false,
                });
                return;
            }
            completed += 1;
        }
        if let Some(role_id) = &role {
            let stage = "role".to_string();
            let _ = on_event.send(RecipeEvent {
                stage: stage.clone(),
                line: format!("Applying the {role_id} role preset..."),
                done: false,
                ok: false,
            });
            match onboarding::apply_role_preset(vm_id.clone(), role_id.clone()) {
                Ok(res) => {
                    let _ = on_event.send(RecipeEvent {
                        stage,
                        line: res.message,
                        done: true,
                        ok: true,
                    });
                    completed += 1;
                }
                Err(e) => {
                    let _ = on_event.send(RecipeEvent {
                        stage,
                        line: e,
                        done: true,
                        ok: false,
                    });
                    return;
                }
            }
        }
        audit::record(
            "recipe.apply",
            &format!(
                "Applied {completed} of {total} step(s) from recipe {recipe_name} to {vm_name}"
            ),
        );
        let _ = on_event.send(RecipeEvent {
            stage: "done".into(),
            line: format!(
                "Recipe {recipe_name} finished - {completed} step{} applied.",
                if completed == 1 { "" } else { "s" }
            ),
            done: true,
            ok: true,
        });
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SetupRecipe {
        SetupRecipe {
            schema: 1,
            kind: "anyos-recipe".into(),
            name: " Developer setup ".into(),
            description: "A test recipe".into(),
            packs: vec!["starter".into(), "starter".into(), "containers".into()],
            apps: vec!["git".into(), "git".into()],
            role: Some("developer".into()),
            ..Default::default()
        }
    }

    #[test]
    fn preview_dedupes_and_flags_unknown_ids() {
        let mut r = sample();
        r.packs.push("not-a-pack".into());
        r.apps.push("not-an-app".into());
        let preview = preview_inner(r, None).unwrap();
        assert_eq!(preview.recipe.packs.len(), 3);
        assert_eq!(preview.unknown_packs, vec!["not-a-pack".to_string()]);
        assert_eq!(preview.unknown_apps, vec!["not-an-app".to_string()]);
        assert_eq!(preview.pack_items.len(), 2);
        assert_eq!(preview.app_items.len(), 1);
        assert_eq!(preview.role_name.as_deref(), Some("Developer"));
        assert!(preview.summary.contains("2 packs"));
    }

    #[test]
    fn invalid_recipes_are_rejected() {
        let mut r = sample();
        r.schema = 2;
        assert!(preview_inner(r, None).is_err());
        let mut r = sample();
        r.packs = vec!["bad id!".into()];
        assert!(preview_inner(r, None).is_err());
        let mut r = sample();
        r.role = Some("wizard".into());
        assert!(preview_inner(r, None).is_err());
        let mut r = sample();
        r.name = " ".into();
        assert!(preview_inner(r, None).is_err());
    }

    #[test]
    fn recipe_urls_require_https_or_localhost() {
        assert!(allowed_recipe_url("https://example.com/recipe.json").is_ok());
        assert!(allowed_recipe_url("http://127.0.0.1:8000/recipe.json").is_ok());
        assert!(allowed_recipe_url("http://localhost:8000/recipe.json").is_ok());
        assert!(allowed_recipe_url("http://example.com/recipe.json").is_err());
        assert!(allowed_recipe_url("file:///C:/recipe.json").is_err());
        assert!(allowed_recipe_url("ftp://example.com/recipe.json").is_err());
    }
}
