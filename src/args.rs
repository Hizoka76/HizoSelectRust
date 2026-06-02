/// # args.rs — Parseur d'arguments de la ligne de commande
///
/// Équivalent du script `arguments.sh` du bash.
/// Traite tous les arguments passés à la commande (--title, --force, --max, etc.)
/// et remplit l'AppState en conséquence.
///
/// ## Stratégie de parsing
/// Contrairement à la plupart des outils Rust qui utilisent `clap` ou `getopts`,
/// on implémente ici un parseur manuel pour coller exactement au comportement bash :
/// - Arguments courts (-t) et longs (--title) supportés
/// - Arguments longs en minuscules normalisés
/// - Gestion de "--" pour arrêter le parsing (tout ce suit = proposition)
/// - Valeur optionnelle pour -A, -b, -S (shift conditionnel)
///
/// ## Lexique Rust
/// - `&[String]` : référence vers un slice de String (lecture seule)
/// - `args[i]`   : accès à l'élément i du slice
/// - `shift`     : simulé par l'incrémentation de l'index `i`
/// - `Result<Option<i32>, String>` : Ok(Some(0)) = quitter normalement,
///                                   Ok(None) = continuer,
///                                   Err(msg) = erreur

use crate::types::AppState;
use crate::i18n::lang_text;

/// Liste de tous les arguments reconnus (pour détecter arg vs valeur)
const ARG_LIST: &[&str] = &[
    "--", "-?", "-a", "-A", "-b", "-c", "-C", "-d", "-D", "-e", "-E",
    "-f", "-F", "-h", "-i", "-I", "-m", "-M", "-n", "-o", "-p", "-P",
    "-s", "-S", "-t", "-T", "-u", "-v",
    "--actions", "--answers", "--bar", "--clear", "--config", "--default",
    "--delimiter", "--effects", "--examples", "--force", "--help",
    "--input", "--id", "--input-delimiter", "--info",
    "--min", "--max", "--multi", "--name", "--output", "--prompt",
    "--proposals", "--several", "--search", "--sort", "--symbols", "--title",
    "--text", "--timeout", "--no-colors", "--history", "--uniq-item", "--version",
    "--json-output", "--csv-output", "--read-file",
];

/// Retourne true si `s` est un argument connu
fn is_known_arg(s: &str) -> bool {
    ARG_LIST.contains(&s)
}

/// Détermine si l'élément suivant est une valeur ou un argument
fn next_is_value(args: &[String], pos: usize) -> bool {
    let next = pos + 1;
    if next >= args.len() {
        return false;
    }
    let s = &args[next];
    if s.starts_with('-') {
        // Commence par - : c'est un argument sauf si non reconnu
        !is_known_arg(s)
    } else {
        true
    }
}

/// Parse tous les arguments de la ligne de commande et remplit l'AppState.
/// Équivalent du script `arguments.sh` du bash.
///
/// ## Algorithme
/// 1. Boucle sur chaque argument avec un index `i`
/// 2. Si `--` rencontré → tout ce qui suit est une proposition (stop_args=true)
/// 3. Pour chaque argument reconnu : lit la valeur suivante si nécessaire (i += 2)
/// 4. Pour les textes sans `-` : ajoutés comme propositions
///
/// # Retour
/// - `Ok(None)`        : parsing OK, continuer l'exécution
/// - `Ok(Some(0))`     : --help, --version, --examples → quitter avec code 0
/// - `Err(message)`    : argument inconnu ou valeur manquante → afficher erreur + quitter
pub fn parse_args(args: &[String], state: &mut AppState) -> Result<Option<i32>, String> {
    let mut i = 0;
    let mut stop_args = false;

    while i < args.len() {
        let arg = &args[i];

        if stop_args {
            // Après -- : tout est une proposition
            add_proposal(arg, state);
            i += 1;
            continue;
        }

        // Normalise les arguments longs en minuscules
        let value = if arg.starts_with("--") {
            arg.to_lowercase()
        } else {
            arg.clone()
        };

        match value.as_str() {
            // Fin des arguments
            "--" => {
                stop_args = true;
                i += 1;
                continue;
            }

            // Arguments nécessitant une valeur
            "-a" | "--answers" | "-d" | "--default" => {
                let val = require_value(args, i, arg, state)?;
                state.answers.clear(); // sera rempli plus tard via answer_read
                // On stocke la valeur temporairement dans un champ dédié
                // (on ne peut pas appeler answer_read ici car les propositions ne sont pas encore toutes chargées)
                state._answers_temp = Some(val.to_string());
                i += 2;
            }

            "-D" | "--delimiter" => {
                let val = require_value(args, i, arg, state)?;
                state.delimiter = val.to_string();
                i += 2;
            }

            "-e" | "--effects" => {
                let val = require_value(args, i, arg, state)?;
                parse_effects(val, state);
                i += 2;
            }

            "-f" | "--force" => {
                let val = require_value(args, i, arg, state)?;
                state._force_temp = Some(val.to_string());
                i += 2;
            }

            "-i" | "--input" => {
                let val = require_value(args, i, arg, state)?;
                state.input_text = val.to_string();
                i += 2;
            }

            "--id" | "--input-delimiter" => {
                let val = require_value(args, i, arg, state)?;
                state.input_delimiter = Some(val.to_string());
                i += 2;
            }

            "-I" | "--info" => {
                let val = require_value(args, i, arg, state)?;
                state.info = Some(val.to_string());
                i += 2;
            }

            "-m" | "--min" => {
                let val = require_value(args, i, arg, state)?;
                state.min = val.parse().unwrap_or(0);
                i += 2;
            }

            "-M" | "--max" => {
                let val = require_value(args, i, arg, state)?;
                state.max = val.parse().unwrap_or(0);
                i += 2;
            }

            "-n" | "--name" => {
                let val = require_value(args, i, arg, state)?;
                state.name = Some(val.to_string());
                i += 2;
            }

            "-o" | "--output" => {
                let val = require_value(args, i, arg, state)?;
                state.output_text = val.to_string();
                i += 2;
            }

            "-p" | "--prompt" => {
                let val = require_value(args, i, arg, state)?;
                let mut pt = val.to_string();
                // Ajoute un espace si finit par un chiffre (pour le read)
                if pt.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    pt.push(' ');
                }
                state.prompt_text = Some(pt);
                i += 2;
            }

            "-P" | "--proposals" => {
                let val = require_value(args, i, arg, state)?;
                state.proposals_origin = val.parse().unwrap_or(2);
                i += 2;
            }

            "-t" | "--text" => {
                let val = require_value(args, i, arg, state)?;
                state.text = Some(val.to_string());
                i += 2;
            }

            "-T" | "--title" => {
                let val = require_value(args, i, arg, state)?;
                state.title = Some(val.to_string());
                i += 2;
            }

            // Arguments nécessitant des valeurs de type %x
            "--sort" => {
                let val = require_value(args, i, arg, state)?;
                validate_percent_arg(val, arg, state)?;
                state.sort_type = Some(val.to_string());
                i += 2;
            }

            "-u" | "--uniq-item" => {
                let val = require_value(args, i, arg, state)?;
                validate_percent_arg(val, arg, state)?;
                // Doit être exactement %x (2 caractères)
                let temp = val.replace(' ', "");
                if temp.len() != 2 {
                    return Err(format_error("error_arg_value", &[arg, val], state));
                }
                state.unique_item = Some(temp);
                i += 2;
            }

            // Actions au démarrage
            "-A" | "--actions" => {
                state.columns = false;
                state.debug = false;
                state.effect = false;

                if next_is_value(args, i) {
                    let val = &args[i + 1];
                    if val.contains('c') { state.effect = true; }
                    if val.contains('d') { state.debug = true; }
                    if state.column_exists && val.contains('v') { state.columns = true; }
                    i += 2;
                } else {
                    i += 1;
                }
            }

            "-b" | "--bar" => {
                state.bar = String::new();

                if next_is_value(args, i) {
                    let val = args[i + 1].replace(' ', "");
                    // Vérifie que les lettres sont valables
                    for ch in val.chars() {
                        if !state.bar_letters.contains(ch) {
                            return Err(format_error("error_arg_value", &[arg, &ch.to_string()], state));
                        }
                    }
                    state.bar = val;
                    i += 2;
                } else {
                    i += 1;
                }
            }

            // Config
            "-c" | "--config" => {
                if next_is_value(args, i) {
                    let val = &args[i + 1];
                    let path = resolve_config_path(val, state)?;
                    crate::config::config_load(&path, state)
                        .map_err(|e| e)?;
                    i += 2;
                } else {
                    // Fichier par défaut
                    if let Ok(path) = crate::config::default_config_path() {
                        let _ = crate::config::config_load(&path, state);
                    }
                    i += 1;
                }
            }

            // Clear terminal
            "-C" | "--clear" => {
                state.clear_terminal = true;
                i += 1;
            }

            // Search
            "--search" => {
                state.search_mode = true;
                i += 1;
            }

            // Historique des sélections
            "--history" => {
                if next_is_value(args, i) {
                    state.history_file = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    // Sans valeur : utilise le fichier par défaut
                    state.history_file = crate::history::default_history_path();
                    i += 1;
                }
            }

            // Désactive toutes les couleurs
            "--no-colors" => {
                state.effect = false;
                i += 1;
            }

            // Timeout (validation automatique)
            "--timeout" => {
                if next_is_value(args, i) {
                    state.timeout = args[i + 1].parse().unwrap_or(0);
                    i += 2;
                } else {
                    i += 1;
                }
            }

            // Lecture de propositions depuis un fichier
            "--read-file" => {
                if next_is_value(args, i) {
                    state.read_file = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    i += 1;
                }
            }

            // Format de sortie structuré
            "--json-output" => {
                state.json_output = true;
                state.csv_output  = false;
                i += 1;
            }

            "--csv-output" => {
                state.csv_output  = true;
                state.json_output = false;
                i += 1;
            }

            // Examples
            "-E" | "--ex" | "--eg" | "--examples" => {
                // Affichage des exemples (nécessite les effets chargés)
                return Ok(Some(0));
            }

            // Help
            "-h" | "-?" | "--help" => {
                return Ok(Some(0));  // Traité dans main
            }

            // Mode several (plusieurs fois la même valeur)
            "-s" | "--several" | "--multi" => {
                state.uniq = false;
                i += 1;
            }

            // Symboles
            "-S" | "--symbols" => {
                state.all = false;
                state.random = false;
                state.range = false;

                if next_is_value(args, i) {
                    let val = &args[i + 1];
                    if val.contains('a') { state.all = true; }
                    if val.contains('r') { state.random = true; }
                    if val.contains('R') { state.range = true; }
                    i += 2;
                } else {
                    i += 1;
                }
            }

            // Version
            "-v" | "--version" => {
                return Ok(Some(0));  // Traité dans main
            }

            // Argument inconnu
            s if s.starts_with('-') => {
                return Err(format_error("error_unknow", &[arg], state));
            }

            // Proposition
            _ => {
                add_proposal(arg, state);
                i += 1;
            }
        }
    }

    Ok(None)
}

/// Ajoute une proposition à la liste
fn add_proposal(s: &str, state: &mut AppState) {
    let s = s.trim();
    if s.is_empty() {
        return;
    }
    let proposal = if s.starts_with('%') {
        s.to_string()
    } else {
        format!("%t={}", s)
    };
    state.proposals.push(proposal);
}

/// Exige une valeur pour l'argument courant
fn require_value<'a>(args: &'a [String], i: usize, arg: &str, state: &AppState) -> Result<&'a str, String> {
    if i + 1 < args.len() && !is_known_arg(&args[i + 1]) || next_is_value(args, i) {
        if i + 1 < args.len() {
            return Ok(&args[i + 1]);
        }
    }
    Err(format_error("argument", &[arg], state))
}

/// Valide les arguments de type %x (pour --sort, --uniq-item)
fn validate_percent_arg(val: &str, arg: &str, state: &AppState) -> Result<(), String> {
    for part in val.split('%') {
        let part = part.trim();
        if !part.is_empty() && !part.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
            return Err(format_error("error_arg_value", &[arg, val], state));
        }
    }
    Ok(())
}

/// Parse les effets visuels depuis l'argument -e
fn parse_effects(val: &str, state: &mut AppState) {
    // Format: %ActKey=185/bold %Error=197 %n=27/bold
    // ou: %a=185 (lettre simple)
    for part in val.split('%') {
        let part = part.trim();
        if part.is_empty() { continue; }

        if let Some(eq_pos) = part.find('=') {
            let key = &part[..eq_pos];
            let effects_val = &part[eq_pos + 1..];

            // Vérifie si c'est un mot-clé ou une lettre simple
            let key = if is_effects_keyword(key) {
                key.to_string()
            } else if key.len() == 1 && key.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
                key.to_string()
            } else {
                continue;
            };

            state.define_effects.insert(key, effects_val.to_lowercase());
        }
    }
}

fn is_effects_keyword(s: &str) -> bool {
    matches!(s, "ActKey" | "ActName" | "Error" | "Prompt" | "Title"
             | "OK" | "Maybe" | "Last" | "n" | "t")
}

/// Résout le chemin d'un fichier de config
fn resolve_config_path(val: &str, state: &AppState) -> Result<std::path::PathBuf, String> {
    let p = std::path::Path::new(val);
    if p.exists() {
        return Ok(p.to_path_buf());
    }

    // Cherche dans ~/.config/HizoSelect/
    if let Ok(config_dir) = crate::config::dirs_config_path() {
        let name = val.trim_end_matches(".cfg");
        let config_file = config_dir.join(format!("{}.cfg", name));
        if config_file.exists() {
            return Ok(config_file);
        }
    }

    Err(format_error("error_file_not_founded", &[val], state))
}

/// Formate un message d'erreur
pub fn format_error(key: &str, args: &[&str], state: &AppState) -> String {
    let template = lang_text(key, &state.language, 0);
    crate::i18n::format_msg(&template, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_state() -> AppState {
        AppState::default()
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_basic_proposals() {
        let mut state = make_state();
        let a = args(&["item1", "item2", "item3"]);
        parse_args(&a, &mut state).unwrap();
        assert_eq!(state.proposals.len(), 4); // index 0 + 3 items
        assert_eq!(state.proposals[1], "%t=item1");
        assert_eq!(state.proposals[2], "%t=item2");
    }

    #[test]
    fn test_title_max() {
        let mut state = make_state();
        let a = args(&["--title", "My Title", "--max", "3", "a", "b", "c"]);
        parse_args(&a, &mut state).unwrap();
        assert_eq!(state.title, Some("My Title".to_string()));
        assert_eq!(state.max, 3);
        assert_eq!(state.proposals.len(), 4);
    }

    #[test]
    fn test_delimiter() {
        let mut state = make_state();
        let a = args(&["-D", ",", "a", "b"]);
        parse_args(&a, &mut state).unwrap();
        assert_eq!(state.delimiter, ",");
    }

    #[test]
    fn test_several() {
        let mut state = make_state();
        let a = args(&["--several", "a", "b"]);
        parse_args(&a, &mut state).unwrap();
        assert!(!state.uniq);
    }

    #[test]
    fn test_stop_args() {
        let mut state = make_state();
        let a = args(&["--", "--not-an-arg", "item"]);
        parse_args(&a, &mut state).unwrap();
        assert_eq!(state.proposals.len(), 3); // 0 + 2 items
        assert_eq!(state.proposals[1], "%t=--not-an-arg");
    }

    #[test]
    fn test_unknown_arg() {
        let mut state = make_state();
        let a = args(&["--unknown-arg"]);
        let result = parse_args(&a, &mut state);
        assert!(result.is_err());
    }

    #[test]
    fn test_percent_proposal() {
        let mut state = make_state();
        let a = args(&["%t=Hello %c=World"]);
        parse_args(&a, &mut state).unwrap();
        assert_eq!(state.proposals[1], "%t=Hello %c=World");
    }
}
