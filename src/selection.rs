/// # selection.rs — Logique de sélection des réponses
///
/// Équivalent des fonctions `AnswerCheck`, `RangeCheck`, `AnswerNumbers`,
/// `LimitCheck` et `AnswerRead` du fichier `functions.sh` bash.
///
/// Ce module contient toute la logique de validation des saisies :
/// - `answer_check`   : est-ce qu'un nombre est valide/disponible ?
/// - `range_check`    : est-ce qu'une plage "min-max" est valide ?
/// - `answer_numbers` : développe les réponses (plages, *, ?) en liste concrète
/// - `limit_check`    : reste-t-il de la place pour ajouter une réponse ?
/// - `answer_read`    : parse les valeurs de --force et --default
///
/// ## Lexique Rust
/// - `&[String]`     : référence vers un slice de String (lecture seule)
/// - `&[AnswerListEntry]` : référence vers un slice d'entrées de liste
/// - `iter()`        : crée un itérateur sur la collection
/// - `any(|x| ...)` : retourne true si au moins un élément satisfait la condition
/// - `filter(...)`  : garde seulement les éléments qui satisfont la condition
/// - `collect()`    : transforme un itérateur en Vec

use crate::types::{Answer, AnswerCheckCode, AnswerListEntry};

// =============================================================================
// answer_check
// =============================================================================

/// Vérifie si un nombre (partiellement tapé) est valide comme prochain chiffre.
/// Équivalent de la fonction `AnswerCheck` en bash (return 0..5).
///
/// ## Logique détaillée
/// Quand l'utilisateur tape "1", il faut savoir :
/// 1. Est-ce que "1" existe dans les propositions ?
/// 2. Est-ce que l'utilisateur pourrait taper "10", "12", etc. ?
/// 3. Est-ce que "1" est déjà sélectionné (en mode unique) ?
///
/// # Paramètres
/// - `proposals`    : liste des propositions (index 1-based)
/// - `answer_list`  : réponses déjà sélectionnées
/// - `uniq`         : mode unique actif (même item non sélectionnable 2 fois)
/// - `number_str`   : nombre en cours de saisie sous forme de chaîne (ex: "1", "12")
///
/// # Retour
/// Un `AnswerCheckCode` (défini dans types.rs) indiquant le statut.
pub fn answer_check(
    proposals:   &[String],
    answer_list: &[AnswerListEntry],
    uniq:        bool,
    number_str:  &str,
) -> AnswerCheckCode {

    // Code 5 : ne commence pas par 0 (ex: "01" est invalide)
    if number_str.starts_with('0') {
        return AnswerCheckCode::StartsWithZero;
    }

    // Parse la chaîne en nombre entier
    let number: usize = match number_str.parse() {
        Ok(n) if n > 0 => n,
        _ => return AnswerCheckCode::NotExists,
    };

    // Code 4 : le numéro n'existe pas dans les propositions
    if number >= proposals.len() || proposals[number].is_empty() {
        return AnswerCheckCode::NotExists;
    }

    // Vérifie si ce numéro est déjà dans la liste (seulement pertinent en mode uniq)
    let already_used = uniq && answer_list_contains_number(answer_list, number);

    // Cherche les numéros plus grands commençant par number_str
    // Ex: si number_str="1" et qu'il y a 10,11,12 dans les props → BiggerNumbers = [10,11,12]
    let bigger: Vec<usize> = (1..proposals.len())
        .filter(|&i| !proposals[i].is_empty())
        .filter(|&i| {
            let s = i.to_string();
            s.len() > number_str.len() && s.starts_with(number_str)
        })
        .collect();

    if !bigger.is_empty() {
        // Il existe des numéros plus grands (l'utilisateur peut continuer à taper)

        if !uniq {
            // Sans mode unique : toujours disponible (peut grandir ET est disponible)
            return AnswerCheckCode::CanGrowAndAvailable;
        }

        // Mode unique : vérifie s'il reste des numéros plus grands non utilisés
        let any_available = bigger.iter().any(|&i| !answer_list_contains_number(answer_list, i));

        if any_available {
            // Il reste des grands numéros dispo → peut encore grandir
            if already_used { AnswerCheckCode::CanGrowButUsed }
            else             { AnswerCheckCode::CanGrowAndAvailable }
        } else {
            // Tous les grands numéros sont pris → ne peut plus grandir
            if already_used { AnswerCheckCode::CantGrowAndUsed }
            else             { AnswerCheckCode::CantGrowButAvailable }
        }

    } else {
        // Aucun numéro plus grand (numéro terminal)
        if already_used { AnswerCheckCode::CantGrowAndUsed }
        else             { AnswerCheckCode::CantGrowButAvailable }
    }
}

// =============================================================================
// range_check
// =============================================================================

/// Vérifie qu'une plage "min-max" est valide.
/// Équivalent de `RangeCheck` en bash.
///
/// # Paramètres
/// - `proposals`  : liste des propositions
/// - `range_str`  : plage sous forme "min-max" (ex: "2-5")
///
/// # Retour
/// `Ok(())` si la plage est valide, `Err(clé_erreur)` sinon.
/// La clé d'erreur est passée à `lang_text` pour afficher le message localisé.
pub fn range_check(proposals: &[String], range_str: &str) -> Result<(), &'static str> {
    // Découpe "min-max" en deux parties
    let parts: Vec<&str> = range_str.splitn(2, '-').collect();
    if parts.len() != 2 {
        return Err("error_range_max");
    }

    let min_val: usize = parts[0].parse().unwrap_or(0);
    let max_str = parts[1];

    if max_str.is_empty() {
        return Err("error_range_max");  // pas de max
    }

    let max_val: usize = max_str.parse().unwrap_or(0);

    if min_val >= max_val {
        return Err("error_numbers");  // min doit être < max
    }

    // Le max doit exister dans les propositions
    if max_val == 0 || max_val >= proposals.len() || proposals[max_val].is_empty() {
        return Err("error_choice");
    }

    Ok(())
}

// =============================================================================
// answer_numbers
// =============================================================================

/// Reconstruit `answer_list` à partir des réponses courantes.
/// Développe les plages, * et ? en liste concrète.
/// Équivalent de `AnswerNumbers` en bash.
///
/// # Paramètres
/// - `force_answers` : réponses forcées (--force), traitées en premier
/// - `answers`       : réponses de l'utilisateur
/// - `proposals`     : liste des propositions (pour développer *)
///
/// # Retour
/// Nouveau vecteur de `AnswerListEntry` (liste résolue).
pub fn answer_numbers(
    force_answers: &[Answer],
    answers:       &[Answer],
    proposals:     &[String],
) -> Vec<AnswerListEntry> {
    let mut list = Vec::new();

    // Traite les forcées d'abord, puis les réponses normales
    // `chain` enchaîne deux itérateurs comme s'ils n'en formaient qu'un
    for answer in force_answers.iter().chain(answers.iter()) {
        match answer {
            Answer::Number(n)      => list.push(AnswerListEntry::Number(*n)),
            Answer::Random         => list.push(AnswerListEntry::Random),
            Answer::All            => {
                // * → ajoute tous les indices valides (1 à N)
                for i in 1..proposals.len() {
                    if !proposals[i].is_empty() {
                        list.push(AnswerListEntry::Number(i));
                    }
                }
            }
            Answer::Range(min, max) => {
                // min-max → développe en séquence : min, min+1, ..., max
                for n in *min..=*max {
                    list.push(AnswerListEntry::Number(n));
                }
            }
        }
    }

    list
}

// =============================================================================
// limit_check
// =============================================================================

/// Vérifie s'il reste de la place pour ajouter une réponse.
/// Équivalent de `LimitCheck` en bash.
///
/// # Retour
/// `true` = on peut encore ajouter, `false` = limite atteinte.
pub fn limit_check(answer_list: &[AnswerListEntry], max: usize) -> bool {
    // max == 0 signifie pas de limite
    max == 0 || answer_list.len() < max
}

// =============================================================================
// answer_list_contains_number (utilitaire interne)
// =============================================================================

/// Retourne true si `number` est dans la liste (ignore les entrées Random).
pub fn answer_list_contains_number(list: &[AnswerListEntry], number: usize) -> bool {
    // `matches!` : macro qui vérifie si une expression correspond à un pattern
    // `if let AnswerListEntry::Number(n) = e` déstructure l'enum
    list.iter().any(|e| matches!(e, AnswerListEntry::Number(n) if *n == number))
}

// =============================================================================
// answer_read
// =============================================================================

/// Parse la valeur d'un argument --answers/--default ou --force en liste de réponses.
/// Équivalent de `AnswerRead` en bash.
///
/// # Paramètres
/// - `value`            : valeur brute de l'argument (ex: "1 3 5-7 ?")
/// - `mode`             : "default" ou "force" (cherche aussi %default/%force dans les props)
/// - `proposals`        : liste des propositions
/// - `uniq`             : mode unique (dédoublonne le résultat)
/// - `existing_answers` : réponses déjà présentes (non utilisé actuellement)
///
/// # Retour
/// Vecteur de `Answer` à utiliser comme réponses pré-remplies.
pub fn answer_read(
    value:            &str,
    mode:             &str,
    proposals:        &[String],
    uniq:             bool,
    _existing_answers: &[AnswerListEntry],  // préfixe _ = paramètre intentionnellement ignoré
) -> Vec<Answer> {
    let mut result: Vec<Answer> = Vec::new();

    // Cherche les propositions marquées %default ou %force
    let marker = format!("%{}", mode);  // "%default" ou "%force"
    for (i, prop) in proposals.iter().enumerate().skip(1) {
        if prop.contains(&marker) {
            result.push(Answer::Number(i));
        }
    }

    if value.is_empty() {
        return result;
    }

    // ── Normalisation du séparateur ──────────────────────────────────────────
    // Protège les | présents dans les textes
    let temp = value.replace('|', "\x00HIZO_PIPE\x00");
    // Protège les espaces échappés (\ espace)
    let temp = temp.replace("\\ ", "\x00HIZO_SPACE\x00");
    // Normalise les séparateurs : espace, virgule, point-virgule → |
    let temp = temp.replace(' ', "|").replace(',', "|").replace(';', "|");

    // Découpe par |
    let parts: Vec<&str> = temp.split('|').collect();

    // Compte les ? disponibles
    let random_count = value.chars().filter(|&c| c == '?').count();
    let mut random_used = 0;

    for part in &parts {
        // Nettoie chaque partie
        let part = part.trim();
        let part = part.trim_start_matches('0');  // supprime les 0 en tête
        let part = part.replace("\x00HIZO_PIPE\x00", "|")
                       .replace("\x00HIZO_SPACE\x00", " ");
        let part = part.as_str();

        if part.is_empty() { continue; }

        // * = toutes les propositions
        if part == "*" {
            for i in 1..proposals.len() {
                if !proposals[i].is_empty() {
                    result.push(Answer::Number(i));
                }
            }
            continue;
        }

        // Mode numérique : seulement des chiffres, tirets et ?
        let is_numeric = part.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '?');

        if is_numeric {
            for sub in part.split_whitespace() {
                let sub = sub.trim_start_matches('0');

                if sub.contains('-') {
                    // Plage numérique : "1-5" → Number(1)..Number(5)
                    let bounds: Vec<&str> = sub.splitn(2, '-').collect();
                    if bounds.len() == 2 {
                        let min: usize = bounds[0].parse().unwrap_or(0);
                        let max_str = bounds[1].trim_start_matches('0');
                        let max: usize = max_str.parse().unwrap_or(0);
                        for n in min..=max {
                            if n > 0 && n < proposals.len() && !proposals[n].is_empty() {
                                result.push(Answer::Number(n));
                            }
                        }
                    }
                } else if sub == "?" {
                    // Réponse aléatoire
                    if random_used < random_count {
                        result.push(Answer::Random);
                        random_used += 1;
                    }
                } else if let Ok(n) = sub.parse::<usize>() {
                    // Numéro simple
                    if n > 0 && n < proposals.len() && !proposals[n].is_empty() {
                        result.push(Answer::Number(n));
                    }
                }
            }
        } else {
            // Mode texte : recherche par contenu dans les propositions
            for (i, prop) in proposals.iter().enumerate().skip(1) {
                if prop.contains(part) {
                    result.push(Answer::Number(i));
                }
            }
        }
    }

    // Mode unique : supprime les doublons
    if uniq {
        let mut seen = std::collections::HashSet::new();
        result.retain(|a| {
            if let Answer::Number(n) = a {
                seen.insert(*n)  // insert retourne false si déjà présent
            } else {
                true
            }
        });
    }

    result
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    /// Crée un Vec de propositions (index 0 = vide, index 1.. = items)
    fn make_proposals(items: &[&str]) -> Vec<String> {
        let mut v = vec!["".to_string()];
        for item in items { v.push(item.to_string()); }
        v
    }

    // ── Tests answer_check ────────────────────────────────────────────────────

    #[test]
    fn test_answer_check_starts_zero() {
        let p = make_proposals(&["a", "b", "c"]);
        assert_eq!(answer_check(&p, &[], true, "0"),  AnswerCheckCode::StartsWithZero);
        assert_eq!(answer_check(&p, &[], true, "01"), AnswerCheckCode::StartsWithZero);
    }

    #[test]
    fn test_answer_check_not_exists() {
        let p = make_proposals(&["a", "b"]);
        assert_eq!(answer_check(&p, &[], true, "5"), AnswerCheckCode::NotExists);
        assert_eq!(answer_check(&p, &[], true, "3"), AnswerCheckCode::NotExists);
    }

    #[test]
    fn test_answer_check_available_no_bigger() {
        let p = make_proposals(&["a", "b", "c"]);
        // "1" existe, pas de "10", "11" etc. dans 3 items
        assert_eq!(answer_check(&p, &[], true, "1"), AnswerCheckCode::CantGrowButAvailable);
    }

    #[test]
    fn test_answer_check_already_used() {
        let p = make_proposals(&["a", "b", "c"]);
        let list = vec![AnswerListEntry::Number(1)];
        assert_eq!(answer_check(&p, &list, true, "1"), AnswerCheckCode::CantGrowAndUsed);
    }

    #[test]
    fn test_answer_check_can_grow() {
        // 15 items : "1" peut devenir "10", "11", "12", "13", "14", "15"
        let items: Vec<&str> = (0..15).map(|_| "item").collect();
        let p = make_proposals(&items);
        assert_eq!(answer_check(&p, &[], true, "1"), AnswerCheckCode::CanGrowAndAvailable);
    }

    // ── Tests range_check ─────────────────────────────────────────────────────

    #[test]
    fn test_range_check_valid() {
        let p = make_proposals(&["a", "b", "c", "d"]);
        assert!(range_check(&p, "1-3").is_ok());
        assert!(range_check(&p, "2-4").is_ok());
    }

    #[test]
    fn test_range_check_min_ge_max() {
        let p = make_proposals(&["a", "b", "c"]);
        assert_eq!(range_check(&p, "3-2"), Err("error_numbers"));
        assert_eq!(range_check(&p, "2-2"), Err("error_numbers"));
    }

    #[test]
    fn test_range_check_max_not_exists() {
        let p = make_proposals(&["a", "b"]);
        assert_eq!(range_check(&p, "1-5"), Err("error_choice"));
    }

    // ── Tests answer_numbers ──────────────────────────────────────────────────

    #[test]
    fn test_answer_numbers_basic() {
        let p = make_proposals(&["a", "b", "c"]);
        let answers = vec![Answer::Number(1), Answer::Number(3)];
        let list = answer_numbers(&[], &answers, &p);
        assert_eq!(list, vec![AnswerListEntry::Number(1), AnswerListEntry::Number(3)]);
    }

    #[test]
    fn test_answer_numbers_range() {
        let p = make_proposals(&["a", "b", "c", "d"]);
        let answers = vec![Answer::Range(1, 3)];
        let list = answer_numbers(&[], &answers, &p);
        assert_eq!(list, vec![
            AnswerListEntry::Number(1),
            AnswerListEntry::Number(2),
            AnswerListEntry::Number(3),
        ]);
    }

    #[test]
    fn test_answer_numbers_all() {
        let p = make_proposals(&["a", "b", "c"]);
        let answers = vec![Answer::All];
        let list = answer_numbers(&[], &answers, &p);
        assert_eq!(list, vec![
            AnswerListEntry::Number(1),
            AnswerListEntry::Number(2),
            AnswerListEntry::Number(3),
        ]);
    }

    // ── Tests limit_check ─────────────────────────────────────────────────────

    #[test]
    fn test_limit_check() {
        let list = vec![AnswerListEntry::Number(1), AnswerListEntry::Number(2)];
        assert!(limit_check(&list, 0));   // 0 = sans limite
        assert!(!limit_check(&list, 2));  // limite atteinte (2 >= 2)
        assert!(limit_check(&list, 3));   // sous la limite
    }
}
