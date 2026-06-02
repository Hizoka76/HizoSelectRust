/// # main.rs — Orchestration globale
///
/// Équivalent du script bash hizoselect principal.
/// Orchestre tous les modules pour implémenter le flux complet :
/// 1. Parse les arguments CLI
/// 2. Charge la configuration
/// 3. Configure les effets de couleur
/// 4. Prépare les propositions (stdin, stdin_reader, sort, uniq)
/// 5. Affiche le menu et rentre en boucle interactive
/// 6. Résout les réponses aléatoires
/// 7. Formate et retourne les résultats sur stdout
///
/// ## Chemins d'exécution
/// - **Mode `--help` / `--version`** : affiche et quitte
/// - **Mode `--examples`**          : affiche des exemples et quitte
/// - **Mode interactif normal**     : affiche le menu, attend l'entrée utilisateur
/// - **Mode non-interactif**        : pas de terminal → saut direct si --force suffisant
///
/// ## Ordre d'initialisation (critique)
/// 1. Parse args avant tout (détecte --help, --version)
/// 2. Charge config APRÈS args (args override config)
/// 3. Configure effets APRÈS config (uses define_effects)
/// 4. Lit stdin AVANT affichage (certains modes remplacent les props)
/// 5. Trie/dédoublonne APRÈS stdin (opèrent sur la liste complète)
///
/// ## Variables globales → AppState
/// Le bash original utilisait des variables globales avec des noms mnémoniques :
/// `$All`, `$Bar`, `$Columns`, `$Debug`, etc. En Rust, toutes ces valeurs
/// sont dans la struct `AppState` — plus sûr et plus explicite.

mod args;
mod config;
mod display;
mod effects;
mod file_reader;
mod history;
mod i18n;
mod input;
mod proposal;
mod selection;
mod sort;
mod stdin_reader;
mod types;
mod uniq;

use std::io::Write;
use std::process;

use types::{AppState, Answer, AnswerListEntry, VERSION, LICENCE};
use i18n::lang_text;
use effects::effects_setup;
use selection::{answer_numbers, answer_read};
use display::{display_texts, display_arg_help, error_message};
use input::{run_input_loop, update_action_letters};
use proposal::{format_reader, parse_proposal_fields};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Détecte le dossier du binaire
    let folder = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().to_string()))
        .unwrap_or_default();

    // État par défaut
    let mut state = AppState::default();
    state.folder = folder;

    // La langue est déjà correctement détectée dans AppState::default()
    // qui prend en compte LANGUAGE, LC_ALL, LC_MESSAGES, LANG avec fallback

    // Crée le fichier de config par défaut si absent
    if let Err(_) = config::create_default_config() {
        // Non fatal
    }

    // Charge la config par défaut
    if let Ok(cfg_path) = config::default_config_path() {
        if cfg_path.exists() {
            let _ = config::config_load(&cfg_path, &mut state);
        }
    }

    // Parse les arguments (peut modifier state)
    let exit_signal = match args::parse_args(&args, &mut state) {
        Ok(Some(code)) => Some(code),
        Ok(None) => None,
        Err(e) => {
            // Initialise les effets pour afficher l'erreur en couleur
            let (effects, unset) = effects_setup(state.effect, &state.define_effects);
            state.effects = effects;
            state.unset_str = unset;
            eprintln!("{}{}{}", state.effects.get("Error").map(|s| s.as_str()).unwrap_or(""),
                      e, state.unset_str);
            eprintln!();
            process::exit(1);
        }
    };

    // Initialise les effets
    let (effects, unset) = effects_setup(state.effect, &state.define_effects);
    state.effects = effects;
    state.unset_str = unset;

    // Gestion de --version
    if args.iter().any(|a| a == "-v" || a == "--version") {
        eprintln!("HizoSelect version {}.", VERSION);
        eprintln!("{}.", LICENCE);
        process::exit(0);
    }

    // Gestion de --help
    if args.iter().any(|a| a == "-h" || a == "-?" || a.to_lowercase() == "--help") {
        display_arg_help(&state);
        process::exit(0);
    }

    // Gestion de --examples
    if args.iter().any(|a| matches!(a.as_str(), "-E" | "--examples" | "--ex" | "--eg")) {
        eprintln!("{}--examples not implemented in this version.", state.effects.get("Error").unwrap_or(&String::new()));
        process::exit(0);
    }

    // Lit les propositions depuis stdin si configuré
    stdin_reader::read_stdin_proposals(&mut state);

    // Lit les propositions depuis un fichier si --read-file est spécifié
    if let Some(ref path) = state.read_file.clone() {
        match file_reader::read_proposals_from_file(path) {
            Ok(props) => state.proposals.extend(props),
            Err(e) => {
                error_message(true, &format!("error_file_not_founded@{}", e), false, &state);
                process::exit(1);
            }
        }
    }

    // Dédoublonnage
    if let Some(ref ui) = state.unique_item.clone() {
        uniq::uniq_proposals(&mut state.proposals, ui);
    }

    // Tri
    if let Some(ref st) = state.sort_type.clone() {
        sort::sort_proposals(&mut state.proposals, st);
    }

    // Supprime l'index 0 placeholder (il est déjà là depuis le début)
    // state.proposals[0] == "" — on le laisse

    // Configuration des effets activés/désactivés
    // (déjà fait plus haut)

    // Ajustements automatiques des options incompatibles
    let proposal_count = state.proposal_count();

    // Si max non défini, mode unique et min < nombre de propositions
    if state.max == 0 && state.uniq && state.min < proposal_count {
        state.max = proposal_count;
    }

    // Bloque all si max < nb propositions
    if state.all && state.max > 0 && state.max > proposal_count {
        state.all = false;
    }

    // Bloque all si force + uniq
    if state.uniq && state.all && !state.force_answers.is_empty() {
        state.all = false;
    }

    // Bloque range si max == 1
    if state.range && state.max == 1 {
        state.range = false;
    }

    // Débloque several si min > nb propositions
    if state.min > 0 && state.min > proposal_count {
        state.uniq = false;
    }

    // Vérifications
    if proposal_count < 1 {
        error_message(true, "error_insufficient", false, &state);
        process::exit(1);
    }

    if state.min > 0 && state.max > 0 && state.min > state.max {
        error_message(true, "error_min_sup_max", false, &state);
        process::exit(1);
    }

    if !state.input_text.contains("%n") {
        error_message(true, "error_input", false, &state);
        process::exit(1);
    }

    // Traitement des réponses par défaut
    if let Some(answers_temp) = state._answers_temp.clone() {
        let ans = answer_read(&answers_temp, "default", &state.proposals, state.uniq, &state.answer_list);
        state.answers = ans;
        state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
    }

    // Traitement des réponses forcées
    if let Some(force_temp) = state._force_temp.clone() {
        let force = answer_read(&force_temp, "force", &state.proposals, state.uniq, &[]);
        state.force_answers = force;

        // Sauvegarde des réponses par défaut
        let saved_answers = state.answers.clone();
        state.answers.clear();

        state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);

        // Vérification : le nombre de valeurs forcées ne dépasse pas le max
        if state.max > 0 && state.answer_list.len() > state.max {
            error_message(true, "error_default_limit@--force", false, &state);
            process::exit(1);
        }

        // Vérification : pas de * combiné avec autre chose
        let has_all = state.force_answers.iter().any(|a| matches!(a, Answer::All));
        if has_all && state.force_answers.len() > 1 {
            error_message(true, "error_default_star@--force", false, &state);
            process::exit(1);
        }

        // Reprend les réponses par défaut
        state.answers = saved_answers;

        // Texte du prompt force
        if !state.force_answers.is_empty() {
            let force_strs: Vec<String> = state.force_answers.iter().map(|a| match a {
                Answer::Number(n) => n.to_string(),
                Answer::Range(min, max) => format!("{}-{}", min, max),
                Answer::Random => "?".to_string(),
                Answer::All => "*".to_string(),
            }).collect();
            state.prompt_text_force = format!("{} ", force_strs.join(" "));
        }
    }

    // Recalcule answer_list avec tout
    state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);

    // Charge l'historique si activé
    if let Some(ref path) = state.history_file.clone() {
        state.history_entries = history::load_history(path);
    }

    // Initialise les lettres des actions selon la langue
    update_action_letters(&mut state);
    state.original_bar = state.bar.clone();

    // Nettoyage du terminal si demandé
    if state.clear_terminal {
        eprint!("\x1b[H\x1b[2J");
        let _ = std::io::stderr().flush();
    }

    // Affichage du titre et des propositions
    display_texts(&state);

    // Mode non-interactif: si force_answers = toutes les réponses possibles sans ? ni *
    // La boucle interactive gère le reste

    // Mode non-interactif : si pas de terminal et que les réponses forcées/défaut
    // suffisent (sans boucle interactive), on sort directement
    let non_interactive = input::is_non_interactive();
    if non_interactive {
        // Simule une validation directe (comme si l'utilisateur avait appuyé sur Entrée)
        // Vérifie le minimum
        if state.min > 0 && state.answer_list.len() < state.min {
            error_message(true, "error_min", false, &state);
            process::exit(1);
        }
        // Sort directement sans boucle interactive
        if state.answer_list.is_empty() {
            if state.debug {
                eprintln!("\nExit");
            }
            eprintln!();
            process::exit(1);
        }
        if let Some(ref path) = state.history_file.clone() {
            let entry = history::answers_to_history_string(&state);
            if !entry.is_empty() { history::save_entry(path, &entry); }
        }
        resolve_random_answers(&mut state);
        output_results(&state);
        eprintln!();
        process::exit(0);
    }

    // Lance la boucle interactive
    let input_result = run_input_loop(&mut state);

    eprintln!();

    match input_result {
        Err(e) if e == "exit" => {
            // handle_action_key a déjà affiché le message d'exit sur la ligne du prompt.
            // On n'affiche rien de plus pour éviter le doublon.
            eprintln!();
            process::exit(1);
        }
        Err(e) => {
            if state.debug {
                eprintln!("\nExit ({})", e);
            }
            eprintln!();
            process::exit(1);
        }
        Ok(()) => {}
    }

    // Si aucune réponse sélectionnée
    if state.answer_list.is_empty() {
        if state.debug {
            eprintln!("\nExit");
        }
        eprintln!();
        process::exit(1);
    }

    // Sauvegarde dans l'historique si activé
    if let Some(ref path) = state.history_file.clone() {
        let entry = history::answers_to_history_string(&state);
        if !entry.is_empty() {
            history::save_entry(path, &entry);
        }
    }

    // Résolution des ? aléatoires
    resolve_random_answers(&mut state);

    // Affichage des résultats sur stdout
    output_results(&state);

    eprintln!();
    process::exit(0);
}

/// Remplace les entrées Random dans answer_list par des numéros aléatoires
fn resolve_random_answers(state: &mut AppState) {
    let mut rng_state: u64 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(12345);

    // Collecte d'abord les indices à remplacer
    let random_indices: Vec<usize> = state.answer_list.iter().enumerate()
        .filter(|(_, e)| matches!(e, AnswerListEntry::Random))
        .map(|(i, _)| i)
        .collect();

    for idx in random_indices {
        // Collecte les numéros déjà utilisés avant de modifier
        let used: Vec<usize> = state.answer_list.iter().filter_map(|e| {
            if let AnswerListEntry::Number(n) = e { Some(*n) } else { None }
        }).collect();

        let valid: Vec<usize> = if state.uniq {
            (1..state.proposals.len())
                .filter(|&i| !state.proposals[i].is_empty() && !used.contains(&i))
                .collect()
        } else {
            (1..state.proposals.len())
                .filter(|&i| !state.proposals[i].is_empty())
                .collect()
        };

        if !valid.is_empty() {
            rng_state ^= rng_state << 13;
            rng_state ^= rng_state >> 7;
            rng_state ^= rng_state << 17;
            let chosen = (rng_state % valid.len() as u64) as usize;
            state.answer_list[idx] = AnswerListEntry::Number(valid[chosen]);
        }
    }
}

/// Affiche les résultats sur stdout (format normal, JSON ou CSV)
fn output_results(state: &AppState) {
    if state.json_output {
        output_results_json(state);
    } else if state.csv_output {
        output_results_csv(state);
    } else {
        output_results_plain(state);
    }
}

fn output_results_plain(state: &AppState) {
    let delimiter = resolve_delimiter(&state.delimiter);
    let count = state.answer_list.len();

    for (i, entry) in state.answer_list.iter().enumerate() {
        if let AnswerListEntry::Number(n) = entry {
            let n = *n;
            if n > 0 && n < state.proposals.len() {
                let line = format_reader(
                    &state.proposals[n],
                    &state.output_text,
                    n,
                    state.proposal_count(),
                    &state.effects,
                    &state.unset_str,
                    false,
                );
                if i < count - 1 {
                    print!("{}{}", line, delimiter);
                } else {
                    print!("{}", line);
                }
            }
        }
    }
    println!();
    let _ = std::io::stdout().flush();
}

fn output_results_json(state: &AppState) {
    let entries: Vec<String> = state.answer_list.iter().filter_map(|entry| {
        if let AnswerListEntry::Number(n) = entry {
            let n = *n;
            if n > 0 && n < state.proposals.len() {
                let fields = parse_proposal_fields(&state.proposals[n]);
                let mut pairs: Vec<String> = vec![format!("\"n\":{}", n)];
                // Trie les champs pour un ordre stable
                let mut keys: Vec<char> = fields.keys().cloned().collect();
                keys.sort();
                for k in keys {
                    let v = json_escape(&fields[&k]);
                    pairs.push(format!("\"{}\":\"{}\"", k, v));
                }
                return Some(format!("{{{}}}", pairs.join(",")));
            }
        }
        None
    }).collect();

    println!("[{}]", entries.join(","));
    let _ = std::io::stdout().flush();
}

fn output_results_csv(state: &AppState) {
    // Collecte tous les champs présents dans les réponses sélectionnées
    let mut all_keys: std::collections::BTreeSet<char> = std::collections::BTreeSet::new();
    let rows: Vec<(usize, std::collections::HashMap<char, String>)> = state.answer_list.iter().filter_map(|entry| {
        if let AnswerListEntry::Number(n) = entry {
            let n = *n;
            if n > 0 && n < state.proposals.len() {
                let fields = parse_proposal_fields(&state.proposals[n]);
                for k in fields.keys() { all_keys.insert(*k); }
                return Some((n, fields));
            }
        }
        None
    }).collect();

    // En-tête : n + champs triés
    let keys: Vec<char> = all_keys.into_iter().collect();
    let header: Vec<String> = std::iter::once("n".to_string())
        .chain(keys.iter().map(|k| k.to_string()))
        .collect();
    println!("{}", header.join(","));

    // Lignes
    for (n, fields) in &rows {
        let mut cells: Vec<String> = vec![n.to_string()];
        for k in &keys {
            cells.push(csv_escape(fields.get(k).map(|s| s.as_str()).unwrap_or("")));
        }
        println!("{}", cells.join(","));
    }
    let _ = std::io::stdout().flush();
}

/// Échappe une valeur pour JSON (guillemets doubles et caractères spéciaux)
fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
     .replace('"',  "\\\"")
     .replace('\n', "\\n")
     .replace('\r', "\\r")
     .replace('\t', "\\t")
}

/// Échappe une valeur pour CSV (entourage de guillemets si nécessaire)
fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Résout les séquences d'échappement du délimiteur
fn resolve_delimiter(delim: &str) -> String {
    match delim {
        "\\n" => "\n".to_string(),
        "\\t" => "\t".to_string(),
        "\\0" => "\0".to_string(),
        "\\r" => "\r".to_string(),
        other => other.to_string(),
    }
}
