mod cnv;
mod dosage;
mod editing;
mod evidence;
mod hgnc;
mod model;
mod omim;
mod rarity;
mod repeat;
mod scoring;
mod settings;
mod specification;
mod suggestions;
mod validity;
mod storage;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use cnv::{CnvCriterion, CnvKind, Coordinates, CopyNumberVariant};
use dosage::DosageLookup;
use ga4ghphetools::dto::hgvs_variant::HgvsVariant;
use model::{Criterion, CuratedVariant, Curation, CurationFile, Evaluation, Gene, RejectedEntry};
use rarity::FrequencyRule;
use validity::{GeneValidity, ValidityAssertion};
use repeat::{RepeatRanges, RepeatVariant};
use scoring::{Assessment, Verdict};
use specification::{PanelSummary, Thresholds};
use suggestions::SuggestionSet;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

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

fn settings_file(app: &AppHandle) -> Result<PathBuf, String> {
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    Ok(home.join(".acmg-curator").join("settings.json"))
}

/// Note where the curation file is. A failure must not stop the curator's work.
fn remember(app: &AppHandle, path: &str) {
    let settings = settings::Settings { curation: path.to_string() };
    if let Err(e) = settings_file(app).and_then(|file| settings::write(&file, &settings)) {
        eprintln!("{e}");
    }
}

#[tauri::command]
fn open_curation(path: String, app: AppHandle, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let file = storage::read(&path)?;
    *state.file()? = file.clone();
    remember(&app, &path);
    Ok(file)
}

/// Open the file used last time, and return it with its location.
#[tauri::command]
fn open_last_curation(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<(String, CurationFile)>, String> {
    let path = settings::read(&settings_file(&app)?)?.curation;
    if path.is_empty() {
        return Ok(None);
    }
    if !Path::new(&path).is_file() {
        return Err(format!("The curation file used last time is not there any more: {path}"));
    }
    let file = storage::read(&path)?;
    *state.file()? = file.clone();
    Ok(Some((path, file)))
}

#[tauri::command]
fn save_curation(path: String, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    storage::write(&path, &*state.file()?)?;
    remember(&app, &path);
    Ok(())
}

#[tauri::command]
fn add_rejected(entry: RejectedEntry, state: State<'_, AppState>) -> Result<CurationFile, String> {
    entry.validate()?;
    let mut file = state.file()?;
    file.rejected_entries.push(entry);
    Ok(file.clone())
}

#[tauri::command]
fn remove_rejected(index: usize, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    if index < file.rejected_entries.len() {
        file.rejected_entries.remove(index);
    }
    Ok(file.clone())
}

/// Write the results table to a file the curator chose.
#[tauri::command]
fn export_tsv(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|e| format!("Could not write {path}: {e}"))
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

/// Look up what ClinGen says about a gene; nothing is stored.
#[tauri::command]
async fn fetch_validity(symbol: String, date: String, state: State<'_, AppState>) -> Result<GeneValidity, String> {
    let hgnc_id = state
        .file()?
        .genes
        .get(&symbol)
        .ok_or_else(|| format!("Look up the gene {symbol} first"))?
        .hgnc_id
        .clone();
    validity::fetch(&hgnc_id, date).await
}

/// Keep an assertion that the curator confirmed with its gene.
#[tauri::command]
fn confirm_validity(
    symbol: String,
    assertion: ValidityAssertion,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    let gene = file
        .genes
        .get_mut(&symbol)
        .ok_or_else(|| format!("Look up the gene {symbol} first"))?;
    validity::store(&mut gene.validity_assertions, assertion);
    Ok(file.clone())
}

#[tauri::command]
fn remove_validity(
    symbol: String,
    disease_id: String,
    moi: String,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    if let Some(gene) = file.genes.get_mut(&symbol) {
        gene.validity_assertions
            .retain(|a| a.entry.disease_id != disease_id || a.entry.moi != moi);
    }
    Ok(file.clone())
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
        evidence: None,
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
) -> Result<Option<Verdict>, String> {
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
fn assess(
    criteria: BTreeMap<Criterion, Evaluation>,
    gene: String,
    use_general: bool,
    state: State<'_, AppState>,
) -> Result<Assessment, String> {
    let file = state.file()?;
    let spec = file.specifications.get(&gene).filter(|_| !use_general);
    Ok(scoring::assess(&criteria, spec))
}

#[tauri::command]
fn cnv_criteria(kind: CnvKind) -> Vec<CnvCriterion> {
    cnv::criteria(kind)
}

#[tauri::command]
fn add_cnv(
    symbol: String,
    kind: CnvKind,
    description: String,
    coordinates: Option<Coordinates>,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    let description = description.trim();
    if description.is_empty() {
        return Err("Enter the variant as it was published".to_string());
    }
    if coordinates.as_ref().is_some_and(|c| c.chr.trim().is_empty() || c.start >= c.end) {
        return Err("Give the chromosome, and a start before the end".to_string());
    }
    let mut file = state.file()?;
    let gene = file
        .genes
        .get(&symbol)
        .ok_or_else(|| format!("Look up the gene {symbol} first"))?;
    let chromosome = coordinates.as_ref().map_or_else(String::new, |c| c.chr.clone());
    let variant = cnv::new_variant(
        description,
        &gene.symbol,
        &gene.hgnc_id,
        gene.mane_select.as_deref().unwrap_or_default(),
        kind,
        chromosome,
    )?;
    // a renamed entry keeps its key, so compare the labels too
    let existing = file
        .copy_number_variants
        .iter()
        .find(|v| v.variant.variant_key() == variant.variant_key())
        .or_else(|| cnv::called(&file.copy_number_variants, variant.gene_symbol(), kind, description));
    if let Some(existing) = existing {
        return Err(format!("This variant is already in the file as \"{}\"", existing.variant.label()));
    }
    file.copy_number_variants.push(CopyNumberVariant {
        variant,
        kind,
        coordinates,
        assumed_region: None,
        dosage: None,
        clinvar_id: String::new(),
        curations: Vec::new(),
    });
    Ok(file.clone())
}

/// Replace the entry with the same key, and return it with its new verdicts.
#[tauri::command]
fn update_cnv(
    mut entry: CopyNumberVariant,
    state: State<'_, AppState>,
) -> Result<CopyNumberVariant, String> {
    cnv::finish(&mut entry)?;
    let mut file = state.file()?;
    let existing = file
        .copy_number_variants
        .iter_mut()
        .find(|v| v.variant.variant_key() == entry.variant.variant_key())
        .ok_or("The variant is no longer in the file")?;
    *existing = entry.clone();
    Ok(entry)
}

#[tauri::command]
fn rename_cnv(key: String, label: String, state: State<'_, AppState>) -> Result<CopyNumberVariant, String> {
    cnv::rename(&mut state.file()?.copy_number_variants, &key, &label)
}

#[tauri::command]
fn remove_cnv(key: String, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    file.copy_number_variants.retain(|v| v.variant.variant_key() != key);
    Ok(file.clone())
}

#[tauri::command]
async fn fetch_dosage(symbol: String, date: String) -> Result<DosageLookup, String> {
    dosage::fetch(&symbol, date).await
}

#[tauri::command]
async fn add_repeat(
    symbol: String,
    transcript: String,
    hgvs: String,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    let gene = state
        .file()?
        .genes
        .get(&symbol)
        .cloned()
        .ok_or_else(|| format!("Look up the gene {symbol} first"))?;
    let transcript = transcript.trim().to_string();
    if !(transcript.starts_with("NM_")
        && transcript.contains('.')
        && transcript.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.'))
    {
        return Err("Enter a transcript with its version, such as NM_004409.5".to_string());
    }
    let variant = repeat::build(&gene.symbol, &gene.hgnc_id, &transcript, &hgvs).await?;
    let mut file = state.file()?;
    if file.repeat_variants.iter().any(|v| v.key == variant.key) {
        return Err("This variant is already in the file".to_string());
    }
    file.repeat_variants.push(variant);
    Ok(file.clone())
}

/// Replace the entry with the same key, and return it with its verdicts.
#[tauri::command]
fn update_repeat(mut entry: RepeatVariant, state: State<'_, AppState>) -> Result<RepeatVariant, String> {
    if entry.curations.iter().any(|c| c.disease_id.trim().is_empty() || c.disease_label.trim().is_empty()) {
        return Err("Disease ID and name are required".to_string());
    }
    let mut file = state.file()?;
    repeat::classify(&mut entry, &file.repeat_ranges);
    let existing = file
        .repeat_variants
        .iter_mut()
        .find(|v| v.key == entry.key)
        .ok_or("The variant is no longer in the file")?;
    *existing = entry.clone();
    Ok(entry)
}

#[tauri::command]
fn remove_repeat(key: String, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    file.repeat_variants.retain(|v| v.key != key);
    Ok(file.clone())
}

/// Add the ranges, or replace those for the same gene and disease.
#[tauri::command]
fn set_repeat_ranges(ranges: RepeatRanges, state: State<'_, AppState>) -> Result<CurationFile, String> {
    ranges.validate()?;
    let mut guard = state.file()?;
    let file = &mut *guard;
    file.repeat_ranges
        .retain(|r| r.gene != ranges.gene || r.disease_id != ranges.disease_id);
    file.repeat_ranges.push(ranges);
    for variant in &mut file.repeat_variants {
        repeat::classify(variant, &file.repeat_ranges);
    }
    Ok(file.clone())
}

#[tauri::command]
fn parse_omim(text: String) -> Result<omim::Disease, String> {
    omim::parse(&text)
}

#[tauri::command]
async fn fetch_evidence(
    key: String,
    date: String,
    state: State<'_, AppState>,
) -> Result<evidence::Evidence, String> {
    let gone = || "The variant is no longer in the file".to_string();
    let variant = state
        .file()?
        .variants
        .iter()
        .find(|v| v.variant.variant_key() == key)
        .map(|v| v.variant.clone())
        .ok_or_else(gone)?;
    let found = evidence::fetch(&variant, date).await?;
    state
        .file()?
        .variants
        .iter_mut()
        .find(|v| v.variant.variant_key() == key)
        .ok_or_else(gone)?
        .evidence = Some(found.clone());
    Ok(found)
}

/// Add the rule, or replace the one for the same gene and disease.
#[tauri::command]
fn set_frequency_rule(
    rule: FrequencyRule,
    state: State<'_, AppState>,
) -> Result<Vec<FrequencyRule>, String> {
    rule.validate()?;
    let mut file = state.file()?;
    file.frequency_rules
        .retain(|r| r.gene != rule.gene || r.disease_id != rule.disease_id);
    file.frequency_rules.push(rule);
    Ok(file.frequency_rules.clone())
}

#[tauri::command]
fn suggest(
    key: String,
    disease_id: String,
    use_general: bool,
    state: State<'_, AppState>,
) -> Result<SuggestionSet, String> {
    Ok(suggestions::suggest(&*state.file()?, &key, &disease_id, use_general))
}

#[tauri::command]
async fn find_specifications(gene: String) -> Result<Vec<PanelSummary>, String> {
    specification::find(&gene).await
}

#[tauri::command]
async fn import_specification(
    gene: String,
    input: String,
    date: String,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    let id = specification::parse_id(&input)?;
    let found = specification::fetch(&id, &gene, date).await?;
    let mut file = state.file()?;
    file.specifications.insert(gene, found);
    Ok(file.clone())
}

#[tauri::command]
fn confirm_thresholds(
    gene: String,
    thresholds: Thresholds,
    state: State<'_, AppState>,
) -> Result<CurationFile, String> {
    thresholds.validate()?;
    let mut file = state.file()?;
    let spec = file
        .specifications
        .get_mut(&gene)
        .ok_or("The specification is no longer in the file")?;
    spec.thresholds = thresholds;
    spec.confirmed = true;
    Ok(file.clone())
}

#[tauri::command]
fn remove_specification(gene: String, state: State<'_, AppState>) -> Result<CurationFile, String> {
    let mut file = state.file()?;
    file.specifications.remove(&gene);
    Ok(file.clone())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            open_curation,
            open_last_curation,
            save_curation,
            lookup_gene,
            add_variant,
            remove_variant,
            update_curation,
            remove_curation,
            assess,
            parse_omim,
            cnv_criteria,
            add_cnv,
            update_cnv,
            rename_cnv,
            remove_cnv,
            fetch_dosage,
            fetch_validity,
            export_tsv,
            add_rejected,
            remove_rejected,
            confirm_validity,
            remove_validity,
            add_repeat,
            update_repeat,
            remove_repeat,
            set_repeat_ranges,
            fetch_evidence,
            set_frequency_rule,
            suggest,
            find_specifications,
            import_specification,
            confirm_thresholds,
            remove_specification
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
