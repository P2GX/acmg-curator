mod editing;
mod hgnc;
mod model;
mod omim;
mod scoring;
mod storage;

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use ga4ghphetools::dto::hgvs_variant::HgvsVariant;
use model::{Criterion, CuratedVariant, Curation, CurationFile, Evaluation, Gene};
use scoring::Assessment;
use tauri::{Emitter, State, WindowEvent};

/// The curation file that is being edited.
#[derive(Default)]
struct AppState(Mutex<CurationFile>);

impl AppState {
    fn file(&self) -> Result<MutexGuard<'_, CurationFile>, String> {
        self.0.lock().map_err(|e| e.to_string())
    }
}

/// Check a variant with VariantValidator. Blocks, so keep it off the async runtime.
fn validate(gene: &Gene, transcript: &str, allele: &str) -> Result<HgvsVariant, String> {
    let variant =
        ga4ghphetools::validate_hgvs_variant(&gene.symbol, &gene.hgnc_id, transcript, allele)?;
    if variant.symbol() != gene.symbol {
        return Err(format!(
            "{transcript} belongs to {}, not {}",
            variant.symbol(),
            gene.symbol
        ));
    }
    Ok(variant)
}

#[tauri::command]
fn open_curation(path: String, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let file = storage::read(&path)?;
    *state.file()? = file.clone();
    Ok(file)
}

#[tauri::command]
fn save_curation(path: String, state: State<'_, AppState>) -> Result<(), String> {
    storage::write(&path, &*state.file()?)
}

/// Return the gene from the file, or fetch it from HGNC and remember it.
#[tauri::command]
async fn lookup_gene(symbol: String, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let symbol = symbol.trim().to_string();
    let known = state
        .file()?
        .genes
        .keys()
        .any(|k| k.eq_ignore_ascii_case(&symbol));
    if !known {
        let gene = hgnc::fetch_gene(&symbol).await?;
        state.file()?.genes.insert(gene.symbol.clone(), gene);
    }
    Ok(state.file()?.clone())
}

#[tauri::command]
async fn add_variant(
    symbol: String,
    transcript: String,
    allele: String,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    let gene = state
        .file()?
        .genes
        .get(&symbol)
        .cloned()
        .ok_or_else(|| format!("Look up the gene {symbol} first"))?;
    let transcript = transcript.trim().to_string();
    let allele = allele.trim().to_string();
    if !(transcript.starts_with("NM_") || transcript.starts_with("NR_")) || !transcript.contains('.')
    {
        return Err("Enter a transcript with its version, such as NM_002834.5".to_string());
    }
    if !(allele.starts_with("c.") || allele.starts_with("n.")) || !allele.is_ascii() {
        return Err("The variant must start with c. or n.".to_string());
    }
    let variant = tauri::async_runtime::spawn_blocking(move || {
        validate(&gene, &transcript, &allele)
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut file = state.file()?;
    let key = variant.variant_key();
    if file.variants.iter().any(|v| v.variant.variant_key() == key) {
        return Err("This variant is already in the file".to_string());
    }
    file.variants.push(CuratedVariant {
        variant,
        curations: Vec::new(),
    });
    Ok(file.clone())
}

#[tauri::command]
fn remove_variant(key: String, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    file.variants.retain(|v| v.variant.variant_key() != key);
    Ok(file.clone())
}

#[tauri::command]
fn update_curation(
    key: String,
    curation: Curation,
    state: State<'_, AppState>,
) -> Result<(), String> {
    editing::upsert(&mut *state.file()?, &key, curation)
}

#[tauri::command]
fn remove_curation(
    key: String,
    disease_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    editing::remove(&mut *state.file()?, &key, &disease_id)
}

#[tauri::command]
fn assess(criteria: BTreeMap<Criterion, Evaluation>) -> Assessment {
    scoring::assess(&criteria)
}

#[tauri::command]
fn parse_omim(text: String) -> Result<omim::Disease, String> {
    omim::parse(&text)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            open_curation,
            save_curation,
            lookup_gene,
            add_variant,
            remove_variant,
            update_curation,
            remove_curation,
            assess,
            parse_omim
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window.emit("close-requested", ()).unwrap_or_default();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
