/// # uniq.rs — Dédoublonnage des propositions
///
/// Équivalent de `uniq.sh` du bash.
/// Supprime les propositions en doublon selon un champ donné.
///
/// ## Exemple
/// Avec --uniq-item %t :
///   - "%t=Apple %c=rouge"  → gardée (première occurrence)
///   - "%t=Banana"          → gardée
///   - "%t=Apple %c=vert"   → supprimée (Apple déjà présent)
///
/// ## Règle de conservation
/// Les propositions sans le champ de dédoublonnage sont TOUJOURS gardées.

/// Supprime les propositions en doublon selon un champ donné.
/// Équivalent du script `uniq.sh`.
///
/// # Paramètres
/// - `proposals`   : tableau modifié sur place
/// - `unique_item` : champ de dédoublonnage (ex: "%t")
pub fn uniq_proposals(proposals: &mut Vec<String>, unique_item: &str) {
    if proposals.len() <= 2 {
        return;
    }

    let mut seen: Vec<String> = Vec::new();           // valeurs déjà rencontrées
    let mut new_proposals: Vec<String> = vec!["".to_string()];  // placeholder index 0

    // Traite chaque proposition (à partir de l'index 1)
    for item in proposals[1..].iter() {
        // Si la proposition ne contient pas le champ unique_item → toujours gardée
        if !item.contains(unique_item) {
            new_proposals.push(item.clone());
            continue;
        }

        // Extrait la valeur du champ pour comparer
        if let Some(field_val) = extract_field(item, unique_item) {
            if !seen.contains(&field_val) {
                // Première occurrence → garde la proposition et mémorise la valeur
                seen.push(field_val);
                new_proposals.push(item.clone());
            }
            // Sinon : doublon → ignoré (pas de push)
        } else {
            // Champ trouvé dans le texte mais non parseable → garde par sécurité
            new_proposals.push(item.clone());
        }
    }

    // Ne remplace que si quelque chose a changé (économise une allocation)
    if new_proposals.len() != proposals.len() {
        *proposals = new_proposals;
    }
}

/// Extrait la valeur d'un champ `%x` depuis une proposition.
///
/// # Exemple
/// `extract_field("%t=Sushis %c=Japon", "%t")` → `Some("Sushis")`
/// `extract_field("%t=Sushis", "%s")` → `None`
///
/// # Retour
/// `Option<String>` : `Some(valeur)` si trouvé, `None` sinon
fn extract_field(item: &str, field: &str) -> Option<String> {
    // Extrait le caractère de champ (ex: "%t" → 't')
    let field_char = field.trim().trim_start_matches('%');
    if field_char.is_empty() || field_char.len() != 1 {
        return None;
    }
    let fc = field_char.chars().next().unwrap();

    // Protège les \% avant le découpage
    let escaped = item.replace("\\%", "\x00HIZO_PCT\x00");

    // Cherche le champ parmi tous les %x= de la proposition
    for part in escaped.split('%').skip(1) {
        // Supprime les espaces en fin
        let part = part.trim_end_matches(|c: char| c.is_whitespace());
        if !part.is_empty() {
            let key = part.chars().next().unwrap_or('_');
            // Vérifie que c'est bien "x=valeur"
            if key == fc && part.len() >= 2 && part.chars().nth(1) == Some('=') {
                // Retourne la valeur (après le "=") en remettant les \%
                return Some(part[2..].replace("\x00HIZO_PCT\x00", "\\%"));
            }
        }
    }
    None
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    fn make_proposals(items: &[&str]) -> Vec<String> {
        std::iter::once("".to_string())
            .chain(items.iter().map(|s| s.to_string()))
            .collect()
    }

    #[test]
    fn test_uniq_by_t() {
        let mut p = make_proposals(&[
            "%t=Apple %c=rouge",
            "%t=Banana %c=jaune",
            "%t=Apple %c=vert",  // doublon de Apple → supprimé
        ]);
        uniq_proposals(&mut p, "%t");
        assert_eq!(p.len(), 3);  // 0 + Apple + Banana (le 2e Apple supprimé)
        assert!(p[1].contains("Apple"));
        assert!(p[2].contains("Banana"));
    }

    #[test]
    fn test_uniq_no_duplicates() {
        // Aucun doublon → pas de changement
        let mut p = make_proposals(&["%t=Apple", "%t=Banana", "%t=Cherry"]);
        let original_len = p.len();
        uniq_proposals(&mut p, "%t");
        assert_eq!(p.len(), original_len);
    }

    #[test]
    fn test_uniq_keeps_items_without_field() {
        let mut p = make_proposals(&[
            "%t=Apple",
            "%c=commentary_only",  // pas de %t → toujours gardé
            "%t=Apple",            // doublon → supprimé
        ]);
        uniq_proposals(&mut p, "%t");
        // Apple (1) + commentary_only (1) = 2 propositions + placeholder
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn test_extract_field() {
        assert_eq!(extract_field("%t=Hello %c=World", "%t"), Some("Hello".to_string()));
        assert_eq!(extract_field("%t=Hello %c=World", "%c"), Some("World".to_string()));
        assert_eq!(extract_field("%t=Hello", "%s"), None);
    }
}
