/// # sort.rs — Tri alphabétique des propositions
///
/// Équivalent de `sort.sh` du bash.
/// Réordonne les propositions en mettant le champ de tri en premier,
/// puis trie alphabétiquement. Utile quand les propositions viennent
/// de sources désordonnées.
///
/// ## Exemple
/// Avec --sort %t, la proposition "%c=Japon %t=Sushis" devient
/// "%t=Sushis %c=Japon" (le champ t passe en tête) avant le tri.
///
/// ## Comportement identique au bash
/// Le tri n'a lieu QUE si au moins une proposition nécessite un réordonnancement.
/// Si toutes les propositions ont déjà le champ de tri en première position,
/// l'ordre alphabétique n'est PAS appliqué (comportement bash fidèle).

/// Trie les propositions selon un champ donné.
/// Équivalent du script `sort.sh`.
///
/// # Paramètres
/// - `proposals` : tableau des propositions (modifié sur place, `&mut`)
///                 Index 0 = placeholder vide, propositions à partir de 1
/// - `sort_type` : champ de tri, ex: "%t" ou "%c"
pub fn sort_proposals(proposals: &mut Vec<String>, sort_type: &str) {
    // Rien à trier si moins de 2 propositions réelles
    if proposals.len() <= 2 {
        return;
    }

    // Extrait la lettre du champ de tri (ex: "%t" → 't', "%c" → 'c')
    let sort_char = sort_type.trim().replace('%', "");
    let sort_char = sort_char.trim();
    let sort_key = if sort_char.len() == 1 {
        sort_char.chars().next().unwrap_or('t')
    } else {
        't'  // défaut : tri par %t
    };

    // Reconstruit chaque proposition en mettant le champ de tri en premier.
    // On travaille sur proposals[1..] pour ignorer le placeholder de l'index 0.
    let items = &proposals[1..];
    let reordered: Vec<String> = items.iter()
        .map(|item| reorder_item(item, sort_key))
        .collect();

    // Le tri n'est appliqué QUE si le réordonnancement a changé quelque chose
    // (comportement identique au bash : `[[ "${Proposals[*]}" != "${NewAnswers[*]}" ]]`)
    let original_different = reordered != items;
    if original_different {
        let mut sorted = reordered;
        sorted.sort();  // tri alphabétique standard

        // Reconstruit le tableau complet avec le placeholder en index 0
        *proposals = std::iter::once("".to_string())
            .chain(sorted)
            .collect();
    }
}

/// Réordonne les champs d'une proposition pour mettre `sort_key` en premier.
///
/// # Exemple
/// `reorder_item("%c=Japon %t=Sushis", 't')` → `"%t=Sushis %c=Japon"`
fn reorder_item(item: &str, sort_key: char) -> String {
    // Protège les \% échappés avant le découpage
    let escaped = item.replace("\\%", "\x00HIZO_PCT\x00");

    // Découpe par '%' pour isoler chaque champ
    // "%t=Sushis %c=Japon" → ["", "t=Sushis ", "c=Japon"]
    let parts: Vec<&str> = escaped.split('%').collect();

    let mut sort_part = String::new();  // contiendra le champ de tri
    let mut rest = String::new();       // contiendra les autres champs

    // On saute parts[0] car c'est ce qui précède le premier '%' (vide ou espace)
    for part in parts.iter().skip(1) {
        // Supprime les espaces en fin de partie
        let part_trimmed = part.trim_end();
        if !part_trimmed.is_empty() {
            let key = part_trimmed.chars().next().unwrap_or('_');
            if key == sort_key {
                // C'est le champ de tri : il ira en tête
                sort_part = format!("%{}", part_trimmed);
            } else {
                // Autre champ : il sera mis après
                rest.push_str(&format!("%{}", part_trimmed));
            }
        }
    }

    if sort_part.is_empty() {
        // Le champ de tri n'existe pas dans cette proposition → retour sans modification
        item.to_string()
    } else {
        // Reconstruit : champ de tri + espace + reste
        // `.replace(...)` remet les \% en place
        format!("{} {}", sort_part, rest.trim())
            .replace("\x00HIZO_PCT\x00", "\\%")
    }
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    /// Crée un Vec de propositions à partir d'un slice de &str
    fn make_proposals(items: &[&str]) -> Vec<String> {
        std::iter::once("".to_string())  // placeholder index 0
            .chain(items.iter().map(|s| s.to_string()))
            .collect()
    }

    #[test]
    fn test_sort_by_t() {
        // Les items ont %c en premier → le réordonnancement les change → tri alphabétique
        let mut p = make_proposals(&[
            "%c=z %t=Zebra",
            "%c=a %t=Apple",
            "%c=m %t=Mango",
        ]);
        sort_proposals(&mut p, "%t");
        assert!(p[1].contains("Apple"), "p[1] = {}", p[1]);
        assert!(p[2].contains("Mango"), "p[2] = {}", p[2]);
        assert!(p[3].contains("Zebra"), "p[3] = {}", p[3]);
    }

    #[test]
    fn test_sort_no_change_needed() {
        // Items avec %t déjà en premier → pas de changement d'ordre
        let mut p = make_proposals(&["%t=Apple", "%t=Zebra"]);
        let original = p.clone();
        sort_proposals(&mut p, "%t");
        assert_eq!(p.len(), original.len());
    }

    #[test]
    fn test_reorder_item() {
        let item = "%c=World %t=Hello %s=secret";
        let reordered = reorder_item(item, 't');
        // %t doit être en première position
        assert!(reordered.starts_with("%t=Hello"), "reordered = {}", reordered);
    }
}
