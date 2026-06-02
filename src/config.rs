/// # config.rs — Chargement du fichier de configuration
///
/// Équivalent de `ConfigLoad` et `config_default.sh` du bash.
/// Lit le fichier `~/.config/HizoSelect/default.cfg` au format INI.
///
/// ## Format du fichier .cfg
/// ```ini
/// [Global]
/// Debug=1          # valeur non quotée
/// Delimiter="\n"   # valeur quotée (guillemets doubles)
/// Bar='hcvdlse'    # valeur quotée (apostrophes)
///
/// [DefineEffects]
/// Error="197"
/// ```
///
/// ## Lexique Rust spécifique
/// - `PathBuf`            : chemin de fichier possédé (modifiable)
/// - `Result<T, String>`  : soit Ok(T) en cas de succès, soit Err(String) en cas d'erreur
/// - `?`                  : propagation d'erreur (équivalent de "si erreur, retourne l'erreur")
/// - `map_err(|e| ...)`   : transforme le type d'erreur
/// - `lines()`            : itérateur sur les lignes d'une chaîne
/// - `continue`           : passe à l'itération suivante

use std::path::PathBuf;

use crate::types::AppState;

// ── Liste blanche des clés autorisées par groupe ──────────────────────────────
// Sécurité : évite d'écraser des variables Rust arbitraires via le fichier de config.
// Équivalent de `_ConfigWhitelist` dans le bash.

/// Clés autorisées dans la section [Global]
fn global_whitelist() -> &'static [&'static str] {
    &["All", "Bar", "Columns", "Debug", "Delimiter", "Effect",
      "InputText", "InputDelimiter", "Min", "Max", "OutputText",
      "ProposalsOrigin", "Random", "Range", "Uniq", "UniqueItem",
      "SortType", "ClearTerminal"]
}

/// Clés autorisées dans la section [DefineEffects]
fn define_effects_whitelist() -> &'static [&'static str] {
    &["ActKey", "ActName", "Error", "n", "Prompt", "t", "Title", "OK", "Maybe", "Last"]
}

/// Charge un fichier de configuration INI et applique les valeurs à l'AppState.
/// Équivalent de `ConfigLoad` en bash.
///
/// # Paramètres
/// - `path`  : chemin vers le fichier de config
/// - `state` : référence mutable vers l'état (`&mut` = peut être modifié)
///
/// # Retour
/// `Ok(())` si succès, `Err(message)` si le fichier ne peut pas être lu.
/// Le `()` est le type "vide" en Rust (équivalent de void).
pub fn config_load(path: &PathBuf, state: &mut AppState) -> Result<(), String> {
    // Lit tout le fichier en une chaîne
    // `map_err` convertit l'erreur io::Error en String
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("Cannot read config file: {}", e))?;
    // Le `?` à la fin : si read_to_string retourne Err, cette fonction retourne aussi Err

    // Section courante (démarre dans [Global])
    let mut group = "Global".to_string();

    // Itère sur chaque ligne du fichier
    for line in content.lines() {
        let line = line.trim_start();  // supprime les espaces en début de ligne

        // Ligne de groupe : [NomGroupe]
        if line.starts_with('[') && line.contains(']') {
            let end = line.find(']').unwrap();  // unwrap : on sait que ']' est là
            group = line[1..end].to_string();
            continue;  // passe à la ligne suivante
        }

        // Commentaire ou ligne vide → ignoré
        if line.starts_with('#') || line.is_empty() {
            continue;
        }

        // Cherche le '=' séparateur clé=valeur
        if let Some(eq_pos) = line.find('=') {
            let key = line[..eq_pos].trim().to_string();
            let raw_val = line[eq_pos + 1..].to_string();

            // Validation du nom de clé (doit commencer par une lettre ou '_')
            if !key.chars().next().map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
                continue;
            }

            // Parse la valeur (gère les guillemets et commentaires)
            let value = parse_config_value(&raw_val);

            // Applique la valeur selon la section
            if group.to_lowercase() == "global" {
                if global_whitelist().contains(&key.as_str()) {
                    apply_global_value(&key, &value, state);
                }
            } else if group == "DefineEffects" {
                if define_effects_whitelist().contains(&key.as_str()) {
                    state.define_effects.insert(key, value);
                }
            }
        }
    }

    Ok(())  // succès
}

/// Parse la valeur d'une ligne de config en gérant les guillemets et commentaires.
///
/// Règles :
/// - `"valeur"` ou `'valeur'` → extrait le contenu entre guillemets
/// - `valeur # commentaire`   → garde seulement ce qui est avant `#`
/// - Simule `read` bash sans `-r` : `\\` → `\` (double-backslash → simple)
fn parse_config_value(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }

    // Détecte le type de délimiteur selon le premier caractère
    let separator = match raw.chars().next() {
        Some('"')  => '"',
        Some('\'') => '\'',
        _ => {
            // Pas de guillemet : prend tout jusqu'au '#' (commentaire inline)
            let value = raw.split('#').next().unwrap_or("").trim();
            return value.to_string();
        }
    };

    // Supprime le guillemet d'ouverture
    let inner = &raw[1..];

    // Protège les guillemets échappés (ex: `\"` → placeholder)
    let escaped_sep = format!("\\{}", separator);
    let temp = inner.replace(&escaped_sep, "\x00HIZO_SEP\x00");

    // Trouve la position du guillemet de fermeture
    let end_pos = temp.find(separator).unwrap_or(temp.len());
    let value = &temp[..end_pos];

    // Remet les guillemets échappés
    let value = value.replace("\x00HIZO_SEP\x00", &separator.to_string());

    // Simule le comportement de `read` bash sans `-r` :
    // chaque `\X` → `X` (consomme le backslash)
    // Exemple : `\\n` (deux backslashes) → `\n` (un backslash + n)
    unescape_backslashes(&value)
}

/// Simule bash `read` sans `-r` : chaque `\X` → `X`
/// Cas spécial : `\\` → `\` (deux backslashes → un seul)
fn unescape_backslashes(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    // `peekable()` permet de "regarder" le caractère suivant sans le consommer
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\\' {
            // Consomme le backslash et garde le caractère suivant tel quel
            if let Some(&next) = chars.peek() {
                result.push(next);
                chars.next();  // consomme le caractère suivant
            }
        } else {
            result.push(c);
        }
    }
    result
}

/// Applique une valeur de la section [Global] à l'AppState.
/// Chaque clé correspond à un champ de la structure AppState.
fn apply_global_value(key: &str, value: &str, state: &mut AppState) {
    match key {
        "All"            => state.all            = parse_bool(value),
        "Bar"            => state.bar            = value.to_string(),
        "Columns"        => state.columns        = parse_bool(value),
        "Debug"          => state.debug          = parse_bool(value),
        "Delimiter"      => state.delimiter      = value.to_string(),
        "Effect"         => state.effect         = parse_bool(value),
        "InputText"      => state.input_text     = value.to_string(),
        // `if value.is_empty() { None } else { Some(...) }` : Option idiomatique
        "InputDelimiter" => state.input_delimiter = if value.is_empty() { None } else { Some(value.to_string()) },
        "Min"            => state.min            = value.parse().unwrap_or(0),
        "Max"            => state.max            = value.parse().unwrap_or(0),
        "OutputText"     => state.output_text    = value.to_string(),
        "ProposalsOrigin"=> state.proposals_origin = value.parse().unwrap_or(2),
        "Random"         => state.random         = parse_bool(value),
        "Range"          => state.range          = parse_bool(value),
        "Uniq"           => state.uniq           = parse_bool(value),
        "UniqueItem"     => state.unique_item    = if value.is_empty() { None } else { Some(value.to_string()) },
        "SortType"       => state.sort_type      = if value.is_empty() { None } else { Some(value.to_string()) },
        "ClearTerminal"  => state.clear_terminal = parse_bool(value),
        _ => {}  // clé inconnue → ignorée
    }
}

/// Convertit une chaîne en booléen.
/// "1", "true", "yes" → true ; tout le reste → false.
fn parse_bool(s: &str) -> bool {
    matches!(s.trim(), "1" | "true" | "yes")
    // `matches!` vérifie si l'expression correspond à l'un des patterns
}

/// Crée le fichier de config par défaut si absent.
/// Équivalent de `config_default.sh`.
pub fn create_default_config() -> Result<(), String> {
    let config_dir = dirs_config_path()?;
    let config_file = config_dir.join("default.cfg");

    if !config_file.exists() {
        // Crée le dossier si nécessaire (équivalent de `mkdir -p`)
        std::fs::create_dir_all(&config_dir)
            .map_err(|e| format!("Cannot create config dir: {}", e))?;

        // Contenu du fichier par défaut (identique à config_default.sh)
        let content = r#"[Global]
All=1 # Enable * answer
Bar="hcvdlse" # Items of the bar
Columns=0 # Column mode
Debug=1 # Debug mode
Delimiter="\\n" # Output delimiter
Effect=1 # Enable color effects
InputText="%n) %t" # Input format
InputDelimiter= # Delimiter of the answers from stdin
Min=0 # Minimum answer number
Max=0 # Maximum answer number
OutputText="%t" # Output format
ProposalsOrigin=2 # Origin of the answers
Random=1 # Enable ? answer
Range=1 # Enable x-y answer
Uniq=1 # Enable uniq answer
UniqueItem= # Disable uniq proposal
SortType= # Disable answer sort
ClearTerminal=0 # Disable cleaning terminal before display texts


[DefineEffects]
# Color / Background Color / Style (bold|blink|dim|rev|smul|smso)
# eg: 25/bg12/bold
ActKey="185/bold" # Key actions
ActName="27" # Key descriptions
Error="197" # Error messages
n="97/bold" # Answer number
Prompt="31"
t="27" # Default answer
Title="167"
OK="35" # Answer OK
Maybe="131" # Answer can be update
Last="97"
"#;
        std::fs::write(&config_file, content)
            .map_err(|e| format!("Cannot write config file: {}", e))?;
    }

    Ok(())
}

/// Retourne le chemin du répertoire de configuration HizoSelect.
/// Équivalent de `${HOME}/.config/HizoSelect/`
pub fn dirs_config_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME")
        .map_err(|_| "HOME variable not set".to_string())?;
    // `PathBuf::from(home).join("subdir")` construit le chemin
    Ok(PathBuf::from(home).join(".config").join("HizoSelect"))
}

/// Retourne le chemin du fichier de config par défaut.
pub fn default_config_path() -> Result<PathBuf, String> {
    Ok(dirs_config_path()?.join("default.cfg"))
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_config_value_quoted() {
        // "\\n" (deux backslashes dans le fichier) → "\n" (un backslash + n)
        assert_eq!(parse_config_value(r#""\\n""#), "\\n");
        assert_eq!(parse_config_value(r#""%n) %t""#), "%n) %t");
        assert_eq!(parse_config_value(r#""hcvdlse""#), "hcvdlse");
    }

    #[test]
    fn test_parse_config_value_unquoted() {
        assert_eq!(parse_config_value("1 # some comment"), "1");
        assert_eq!(parse_config_value("0"), "0");
        assert_eq!(parse_config_value(""), "");
    }

    #[test]
    fn test_parse_config_value_empty() {
        assert_eq!(parse_config_value(""), "");
        assert_eq!(parse_config_value("   "), "");
    }

    #[test]
    fn test_apply_global_values() {
        let mut state = AppState::default();
        apply_global_value("All", "0", &mut state);
        assert!(!state.all);
        apply_global_value("Min", "2", &mut state);
        assert_eq!(state.min, 2);
        apply_global_value("Max", "5", &mut state);
        assert_eq!(state.max, 5);
        apply_global_value("Delimiter", "\\t", &mut state);
        assert_eq!(state.delimiter, "\\t");
    }
}
