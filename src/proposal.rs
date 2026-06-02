/// # proposal.rs — Parseur de format de proposition
///
/// Équivalent de la fonction `FormatReader` du bash (`functions.sh`).
/// Transforme une proposition brute et un format en ligne affichable.
///
/// ## Format des propositions
/// Une proposition est une chaîne de champs `%clé=valeur` :
/// ```
/// "%t=Sushis %c=Japanese %s=fish"
/// ```
/// Champs courants :
/// - `%t` = texte principal (title)
/// - `%c` = commentaire
/// - `%s` = valeur secrète
/// - `%n` = numéro de ligne (injecté automatiquement)
///
/// ## Format d'entrée/sortie
/// Le format peut contenir :
/// - `%t`, `%n`, `%c`, `%s` : remplacés par leur valeur
/// - `<texte>` : section optionnelle (affichée seulement si toutes les vars existent)
/// - `<opt1|opt2|opt3>` : alternatives (prend la première sans vars manquantes)
/// - `\%`, `\<`, `\>`, `\|` : caractères échappés (affichés tels quels)
///
/// ## Placeholders internes (évitent les conflits pendant le traitement)
/// Ces chaînes remplacent temporairement les caractères spéciaux :
/// - `\x00HIZO_PERCENT\x00` → `%`
/// - `\x00HIZO_LT\x00`      → `<`
/// - `\x00HIZO_GT\x00`      → `>`
/// - `\x00HIZO_PIPE\x00`    → `|`
/// - `\x00HIZO_NULL\x00`    → `\0` (null byte, uniquement en sortie)

use std::collections::HashMap;

// Constantes pour les placeholders internes (visibles seulement pendant le traitement)
const PLACEHOLDER_PERCENT: &str = "\x00HIZO_PERCENT\x00";
const PLACEHOLDER_LT:      &str = "\x00HIZO_LT\x00";
const PLACEHOLDER_GT:      &str = "\x00HIZO_GT\x00";
const PLACEHOLDER_PIPE:    &str = "\x00HIZO_PIPE\x00";
const PLACEHOLDER_NULL:    &str = "\x00HIZO_NULL\x00";

/// Retourne true si `c` est une lettre de champ "optionnelle" (tout sauf 'n').
/// Correspond à `LettresOK="a-mo-zA-Z"` en bash.
/// 'n' est exclu car %n (le numéro) est toujours présent.
fn is_optional_field_char(c: char) -> bool {
    c.is_ascii_alphabetic() && c != 'n'
}

/// Parse une proposition `%t=Sushis %c=Japanese` en table de champs.
///
/// # Exemple
/// `parse_proposal_fields("%t=Hello %c=World")` → `{'t': "Hello", 'c': "World"}`
///
/// # Retour
/// `HashMap<char, String>` : table associant lettre de champ → valeur
pub fn parse_proposal_fields(proposal: &str) -> HashMap<char, String> {
    let mut fields = HashMap::new();

    // Protège les \% (pourcentage échappé) avant le découpage
    let escaped = proposal.replace("\\%", PLACEHOLDER_PERCENT);

    // Découpe par '%' — splitn(100,...) = maximum 100 parties
    // "%t=Sushis %c=Japon" → ["", "t=Sushis ", "c=Japon"]
    let parts: Vec<&str> = escaped.splitn(100, '%').collect();

    for part in parts.iter().skip(1) {
        let part = part.trim();
        // Un champ valide a la forme "x=valeur" (lettre + signe égal + valeur)
        if part.len() >= 2 {
            let key = part.chars().next().unwrap();
            if part.chars().nth(1) == Some('=') && key.is_ascii_alphabetic() {
                let value = part[2..].replace(PLACEHOLDER_PERCENT, "%");
                fields.insert(key, value);
            }
        }
    }

    // Si aucun champ '%x=' trouvé → toute la chaîne devient le champ 't'
    if fields.is_empty() {
        let t_val = proposal.trim_end().replace(PLACEHOLDER_PERCENT, "%");
        fields.insert('t', t_val);
    }

    fields
}

/// Formate une proposition selon un format donné.
/// Équivalent de `FormatReader` en bash.
///
/// # Paramètres
/// - `proposal`      : texte brut de la proposition (ex: `"%t=Sushis %c=Japon"`)
/// - `format`        : format d'entrée ou de sortie (ex: `"%n) %t"`, `"<%t - %c|%t>"`)
/// - `number`        : numéro de la proposition (1-based)
/// - `proposals_len` : nombre total de propositions (pour aligner %n)
/// - `effects`       : map des séquences ANSI (vide = pas de couleur)
/// - `unset_str`     : séquence ANSI de reset
/// - `is_input`      : true = mode InputText (avec couleurs), false = mode OutputText
///
/// # Retour
/// La ligne formatée prête à l'affichage.
pub fn format_reader(
    proposal:      &str,
    format:        &str,
    number:        usize,
    proposals_len: usize,
    effects:       &HashMap<String, String>,
    unset_str:     &str,
    is_input:      bool,
) -> String {
    // Parse la proposition en champs
    let mut fields = parse_proposal_fields(proposal);

    // Injecte le champ %n (numéro de ligne)
    // En mode input : aligné à droite sur la largeur du nombre maximal
    // En mode output : numéro brut
    let n_width = proposals_len.to_string().len();
    if is_input {
        // `{:>width$}` = aligne à droite sur `width` caractères
        fields.insert('n', format!("{:>width$}", number, width = n_width));
    } else {
        fields.insert('n', number.to_string());
    }

    // Protection des caractères spéciaux échappés dans le format
    let fmt = format
        .replace("\\<", PLACEHOLDER_LT)
        .replace("\\>", PLACEHOLDER_GT)
        .replace("\\|", PLACEHOLDER_PIPE);

    // Découpe le format en segments :
    // - segments normaux   : "%n) %t"
    // - segments optionnels: "<contenu>" ou "<opt1|opt2>"
    let segments = split_format_segments(&fmt);

    let mut line = String::new();

    for seg in &segments {
        let is_optional = seg.starts_with('<') && seg.ends_with('>');

        // Retire les < > encadrants pour le segment optionnel
        let inner = if is_optional {
            &seg[1..seg.len() - 1]
        } else {
            seg.as_str()
        };

        // Remplace tous les %x par leurs valeurs
        let resolved = replace_fields(inner, &fields, effects, unset_str, is_input);

        // Sélectionne l'alternative appropriée si présent des |
        let chosen = if resolved.contains('|') {
            choose_alternative(&resolved)
        } else if is_optional && has_unresolved_fields(&resolved) {
            // Segment optionnel sans '|' mais avec des vars non résolues → ignoré
            None
        } else {
            Some(resolved)
        };

        if let Some(text) = chosen {
            // Déprotège les caractères spéciaux
            let text = text
                .replace(PLACEHOLDER_LT,  "<")
                .replace(PLACEHOLDER_GT,  ">")
                .replace(PLACEHOLDER_PIPE, "|")
                .replace(PLACEHOLDER_PERCENT, "%");

            // En mode output, -----Hizo----- (ancienne version bash) devient \0
            let text = if is_input {
                text.replace(PLACEHOLDER_NULL, "")
            } else {
                text.replace(PLACEHOLDER_NULL, "\0")
            };

            line.push_str(&text);
        }
        // None → segment optionnel ignoré (pas de push)
    }

    line
}

/// Découpe un format en segments : textes ordinaires et sections `<...>`.
///
/// # Exemple
/// `"%n <%t and %c|%t>"` → `["%n ", "<%t and %c|%t>"]`
fn split_format_segments(fmt: &str) -> Vec<String> {
    let mut segments = Vec::new();

    // Si pas de '<' → un seul segment (cas le plus courant)
    if !fmt.contains('<') {
        segments.push(fmt.to_string());
        return segments;
    }

    let mut remaining = fmt;

    // Texte avant le premier '<'
    if let Some(lt_pos) = remaining.find('<') {
        if lt_pos > 0 {
            segments.push(remaining[..lt_pos].to_string());
        }
        remaining = &remaining[lt_pos..];
    }

    // Boucle sur les segments <...>
    while remaining.contains('<') || remaining.contains('>') {
        if let Some(gt_pos) = remaining.find('>') {
            // Ajoute le segment optionnel "<...>"
            segments.push(remaining[..=gt_pos].to_string());
            remaining = &remaining[gt_pos + 1..];

            // Texte entre la fin '>' et le prochain '<'
            if let Some(lt_pos) = remaining.find('<') {
                if lt_pos > 0 {
                    segments.push(remaining[..lt_pos].to_string());
                }
                remaining = &remaining[lt_pos..];
            } else {
                if !remaining.is_empty() {
                    segments.push(remaining.to_string());
                }
                remaining = "";
            }
        } else {
            // Plus de '>' → le reste est un segment simple
            segments.push(remaining.to_string());
            remaining = "";
        }
    }

    if !remaining.is_empty() {
        segments.push(remaining.to_string());
    }

    segments
}

/// Remplace tous les `%x` dans `text` par leurs valeurs depuis `fields`.
/// En mode input : ajoute les séquences ANSI autour des valeurs.
fn replace_fields(
    text:      &str,
    fields:    &HashMap<char, String>,
    effects:   &HashMap<String, String>,
    unset_str: &str,
    is_input:  bool,
) -> String {
    let mut result = text.to_string();

    for (key, value) in fields {
        let placeholder = format!("%{}", key);
        if result.contains(&placeholder) {
            if is_input {
                // Mode input : encadre la valeur de la séquence ANSI
                let effect = effects.get(&key.to_string()).map(|s| s.as_str()).unwrap_or("");
                let replacement = format!("{}{}{}", effect, value, unset_str);
                result = result.replace(&placeholder, &replacement);
            } else {
                // Mode output : valeur brute (pas de couleur)
                result = result.replace(&placeholder, value);
            }
        }
    }

    result
}

/// Gère les alternatives `|` dans un segment optionnel.
/// Retourne la première alternative dont tous les `%x` sont résolus.
/// Retourne `None` si toutes les alternatives ont des variables non résolues.
fn choose_alternative(text: &str) -> Option<String> {
    // Découpe par '|' (les | protégés ont déjà été remplacés par PLACEHOLDER_PIPE)
    let parts: Vec<&str> = text.split('|').collect();

    for part in &parts {
        if !has_unresolved_fields(part) {
            return Some(part.to_string());
        }
    }

    None  // toutes les alternatives ont des variables non résolues
}

/// Retourne true s'il reste des `%x` non résolus (x ≠ 'n').
/// `n` est exclu car il est toujours présent (numéro de ligne).
fn has_unresolved_fields(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            if let Some(&next) = chars.peek() {
                if is_optional_field_char(next) {
                    return true;  // trouvé un %x non résolu
                }
            }
        }
    }
    false
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    /// Map vide = pas d'effets ANSI (pour simplifier les tests)
    fn no_effects() -> HashMap<String, String> { HashMap::new() }

    #[test]
    fn test_parse_proposal_simple() {
        let fields = parse_proposal_fields("%t=Sushis %c=Japanese %s=fish");
        assert_eq!(fields.get(&'t'), Some(&"Sushis".to_string()));
        assert_eq!(fields.get(&'c'), Some(&"Japanese".to_string()));
        assert_eq!(fields.get(&'s'), Some(&"fish".to_string()));
    }

    #[test]
    fn test_parse_proposal_no_percent() {
        // Proposition sans % → tout devient 't'
        let fields = parse_proposal_fields("Item simple");
        assert_eq!(fields.get(&'t'), Some(&"Item simple".to_string()));
    }

    #[test]
    fn test_format_reader_basic_input() {
        let line = format_reader("%t=Sushis %c=Japanese", "%n) %t", 1, 5, &no_effects(), "", true);
        assert_eq!(line, "1) Sushis");
    }

    #[test]
    fn test_format_reader_basic_output() {
        let line = format_reader("%t=Sushis %c=Japanese", "%t", 1, 5, &no_effects(), "", false);
        assert_eq!(line, "Sushis");
    }

    #[test]
    fn test_format_reader_number_alignment() {
        // 10 propositions → %n aligné sur 2 caractères
        let line = format_reader("%t=Item", "%n) %t", 1, 10, &no_effects(), "", true);
        assert_eq!(line, " 1) Item");
    }

    #[test]
    fn test_format_reader_output_with_secret() {
        let line = format_reader("%t=Oui %s=y", "%s", 1, 2, &no_effects(), "", false);
        assert_eq!(line, "y");
    }

    #[test]
    fn test_optional_segment_present() {
        // <> section : %c existe → s'affiche
        let line = format_reader("%t=Bonjour %c=French", "%t <%c>", 1, 5, &no_effects(), "", false);
        assert_eq!(line, "Bonjour French");
    }

    #[test]
    fn test_optional_segment_absent() {
        // <> section : %c absent → section ignorée
        let line = format_reader("%t=Bonjour", "%t <%c>", 1, 5, &no_effects(), "", false);
        assert_eq!(line, "Bonjour ");
    }

    #[test]
    fn test_alternative_pipe_t_c() {
        // <%t and %c|%t> : t et c présents → prend la 1ère alternative
        let line = format_reader("%t=Hello %c=World", "<%t and %c|%t>", 1, 2, &no_effects(), "", false);
        assert_eq!(line, "Hello and World");
    }

    #[test]
    fn test_alternative_pipe_t_only() {
        // <%t and %c|%t> : seulement t → prend la 2ème alternative
        let line = format_reader("%t=Hello", "<%t and %c|%t>", 1, 2, &no_effects(), "", false);
        assert_eq!(line, "Hello");
    }

    #[test]
    fn test_split_format_segments() {
        let segs = split_format_segments("%n <%t and %c|%t>");
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0], "%n ");
        assert_eq!(segs[1], "<%t and %c|%t>");
    }

    #[test]
    fn test_escaped_percent() {
        // \% doit apparaître comme % dans la sortie
        let line = format_reader("%t=100\\%", "%t", 1, 1, &no_effects(), "", false);
        assert_eq!(line, "100%");
    }
}
