/// # stdin_reader.rs — Lecture des propositions depuis stdin
///
/// Équivalent de `stdin.sh` du bash.
/// Permet d'alimenter hizoselect depuis un pipe : `ls | hizoselect`
///
/// ## Fonctionnement selon ProposalsOrigin
/// - 1 : stdin remplace complètement les propositions de la commande
/// - 2 : propositions de la commande + stdin en fin de liste (défaut)
/// - 3 : stdin en début de liste + propositions de la commande
///
/// ## Lexique Rust
/// - `use std::io::Read` : importe le trait Read (méthodes de lecture)
/// - `unsafe { ... }`   : bloc de code non-vérifié par le compilateur
///                         (ici pour appeler libc::isatty)
/// - `Vec<u8>`          : tableau d'octets (bytes)
/// - `&[u8]`            : référence vers une tranche (slice) d'octets

use std::io::Read;
use crate::types::AppState;

/// Lit les propositions depuis stdin et les ajoute à l'AppState.
/// Équivalent du script `stdin.sh`.
///
/// N'est appelée que si stdin n'est pas un terminal (c'est un pipe ou fichier).
pub fn read_stdin_proposals(state: &mut AppState) {
    // Vérifie que le mode stdin est activé (1, 2, ou 3)
    if !matches!(state.proposals_origin, 1 | 2 | 3) {
        return;
    }

    // Ne lit pas stdin si c'est un terminal interactif
    // (isatty(0) retourne 1 si fd 0 est un terminal, 0 si c'est un pipe/fichier)
    if is_stdin_tty() {
        return;
    }

    // Lit tout stdin dans un buffer d'octets
    let mut stdin_data = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut stdin_data);

    if stdin_data.is_empty() {
        return;
    }

    // Supprime le '\n' final ajouté par echo dans les pipes
    // Ex : `echo "item1" | hizoselect` ajoute un \n à la fin
    if stdin_data.last() == Some(&b'\n') {
        stdin_data.pop();
    }

    // Découpe selon le délimiteur configuré
    let proposals = split_stdin_data(&stdin_data, state.input_delimiter.as_deref());

    if proposals.is_empty() {
        return;
    }

    // Convertit chaque tranche d'octets en proposition formatée
    let new_props: Vec<String> = proposals.into_iter()
        .filter_map(|bytes| {
            // Convertit les octets en chaîne UTF-8 (avec remplacement si invalide)
            let s = String::from_utf8_lossy(&bytes).to_string();
            let s = s.trim().to_string();
            if s.is_empty() { return None; }  // None = ignoré par filter_map
            // Si la proposition ne commence pas par %, on lui ajoute "%t="
            Some(if s.starts_with('%') { s } else { format!("%t={}", s) })
        })
        .collect();

    if new_props.is_empty() {
        return;
    }

    // Insère les propositions selon l'origine configurée
    match state.proposals_origin {
        1 => {
            // Stdin uniquement : remplace tout sauf le placeholder index 0
            state.proposals = std::iter::once("".to_string())
                .chain(new_props)
                .collect();
        }
        2 => {
            // Ajout en FIN de liste (après les propositions de la commande)
            state.proposals.extend(new_props);
        }
        3 => {
            // Ajout en DÉBUT de liste (avant les propositions de la commande)
            // `drain(1..)` retire les éléments de l'index 1 à la fin
            let existing = state.proposals.drain(1..).collect::<Vec<_>>();
            state.proposals.extend(new_props);
            state.proposals.extend(existing);
        }
        _ => {}
    }
}

/// Découpe les données stdin selon le délimiteur configuré.
///
/// # Paramètres
/// - `data`      : données brutes (octets)
/// - `delimiter` : délimiteur optionnel
///   - None ou "\\n" → sépare par newline (défaut)
///   - "\\0"         → sépare par octet nul
///   - autre         → sépare par la chaîne fournie
fn split_stdin_data(data: &[u8], delimiter: Option<&str>) -> Vec<Vec<u8>> {
    match delimiter {
        Some("\\0") | Some("\0") => {
            // Délimiteur null byte (0x00)
            data.split(|&b| b == 0)
                .map(|s| s.to_vec())
                .filter(|s| !s.is_empty())
                .collect()
        }
        Some(delim) if !delim.is_empty() && delim != "\\n" => {
            // Délimiteur personnalisé (chaîne arbitraire)
            split_by_delimiter(data, delim.as_bytes())
        }
        _ => {
            // Délimiteur newline (défaut) : remplace aussi les null bytes par \n
            let replaced: Vec<u8> = data.iter()
                .map(|&b| if b == 0 { b'\n' } else { b })
                .collect();
            replaced.split(|&b| b == b'\n')
                .map(|s| s.to_vec())
                .filter(|s| !s.is_empty())
                .collect()
        }
    }
}

/// Découpe un buffer par un délimiteur multi-octets arbitraire.
fn split_by_delimiter(data: &[u8], delim: &[u8]) -> Vec<Vec<u8>> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut i = 0;

    while i + delim.len() <= data.len() {
        if &data[i..i + delim.len()] == delim {
            result.push(data[start..i].to_vec());
            i += delim.len();
            start = i;
        } else {
            i += 1;
        }
    }
    result.push(data[start..].to_vec());
    result
}

/// Retourne true si stdin est un terminal (pas un pipe ou fichier).
fn is_stdin_tty() -> bool {
    // `libc::isatty(0)` : 0 = fd de stdin
    // Retourne 1 si c'est un terminal, 0 sinon
    unsafe { libc::isatty(0) != 0 }
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_newline() {
        let data = b"item1\nitem2\nitem3";
        let parts = split_stdin_data(data, None);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], b"item1");
    }

    #[test]
    fn test_split_custom_delimiter() {
        let data = b"item1|item2|item3";
        let parts = split_stdin_data(data, Some("|"));
        assert_eq!(parts.len(), 3);
    }

    #[test]
    fn test_split_null() {
        let data = b"item1\x00item2\x00item3";
        let parts = split_stdin_data(data, Some("\\0"));
        assert_eq!(parts.len(), 3);
    }
}
