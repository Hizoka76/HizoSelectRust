/// # effects.rs — Système de couleurs et effets ANSI
///
/// Équivalent de la fonction `EffectsSetUp` du bash.
/// Convertit les définitions d'effets (ex: "197", "185/bold") en séquences
/// d'échappement ANSI réelles (ex: "\x1b[38;5;197m", "\x1b[38;5;185m\x1b[1m").
///
/// ## Format des couleurs ANSI 256
/// `\x1b[38;5;Nm`  = couleur de texte N (0-255)
/// `\x1b[48;5;Nm`  = couleur de fond N (0-255)
/// `\x1b[1m`       = gras (bold)
/// `\x1b[2m`       = dim (sombre)
/// `\x1b[4m`       = souligné (smul)
/// `\x1b[5m`       = clignotant (blink)
/// `\x1b[7m`       = inversé (smso)
/// `\x1b[0m`       = remise à zéro (reset)
///
/// ## Lexique Rust spécifique
/// - `HashMap<String, String>` : table clé→valeur (les deux String)
/// - `for (key, value) in map` : itère sur les paires clé/valeur
/// - `format!("\x1b[...m")` : chaîne avec séquence d'échappement ANSI

use std::collections::HashMap;

/// Configure le système de couleurs ANSI.
/// Équivalent de `EffectsSetUp` en bash.
///
/// # Paramètres
/// - `enabled`        : true = couleurs actives, false = pas de couleur
/// - `define_effects` : map des définitions (ex: "Error" → "197")
///
/// # Retour
/// Un tuple `(HashMap<String,String>, String)` :
/// - premier élément  : map des séquences ANSI (ex: "Error" → "\x1b[38;5;197m")
/// - deuxième élément : séquence de reset ("\x1b[0m" ou "" si désactivé)
///
/// En Rust, une fonction peut retourner plusieurs valeurs via un tuple `(a, b)`.
pub fn effects_setup(enabled: bool, define_effects: &HashMap<String, String>)
    -> (HashMap<String, String>, String)
{
    // Déclare les variables de retour
    let mut effects: HashMap<String, String> = HashMap::new();
    let unset_str: String;

    if enabled {
        // Séquence ANSI de remise à zéro des couleurs
        unset_str = "\x1b[0m".to_string();

        // Traite chaque entrée de la map (ex: "Error" → "197", "n" → "97/bold")
        for (key, value) in define_effects {
            let mut code = String::new();

            // Découpe par '/' : "185/bold" → ["185", "bold"]
            // "97/bold" → couleur 97 ET gras
            for part in value.split('/') {
                let part = part.to_lowercase();  // normalise en minuscules

                if part.chars().all(|c| c.is_ascii_digit()) {
                    // C'est un nombre → couleur de texte ANSI 256
                    // ex: "197" → "\x1b[38;5;197m"
                    code.push_str(&format!("\x1b[38;5;{}m", part));

                } else if let Some(num) = part.strip_prefix("bg") {
                    // Commence par "bg" → couleur de fond
                    // ex: "bg10" → "\x1b[48;5;10m"
                    if num.chars().all(|c| c.is_ascii_digit()) {
                        code.push_str(&format!("\x1b[48;5;{}m", num));
                    }

                } else {
                    // Nom d'effet textuel
                    match part.as_str() {
                        "bold"  => code.push_str("\x1b[1m"),  // gras
                        "blink" => code.push_str("\x1b[5m"),  // clignotant
                        "dim"   => code.push_str("\x1b[2m"),  // sombre
                        "smso"  => code.push_str("\x1b[7m"),  // inversé
                        "smul"  => code.push_str("\x1b[4m"),  // souligné
                        _ => {}  // effet inconnu → ignoré
                    }
                }
            }

            // Stocke la séquence ANSI construite
            // `clone()` est nécessaire car on insère une copie de la clé
            effects.insert(key.clone(), code);
        }

        // Marque les effets comme actifs (utilisé pour l'affichage de la barre)
        effects.insert("Exists".to_string(), "1".to_string());

    } else {
        // Effets désactivés : séquences ANSI vides
        unset_str = String::new();
        // La HashMap reste vide → pas de couleur
    }

    // Retourne le tuple (effects, unset_str)
    // En Rust, la dernière expression sans `;` est la valeur de retour
    (effects, unset_str)
}

/// Retourne un effet ANSI par son nom, ou une chaîne vide si non trouvé.
///
/// # Paramètres
/// - `effects` : référence vers la map des effets (lecture seule, `&`)
/// - `key`     : nom de l'effet cherché (ex: "Error", "t")
///
/// # Retour
/// La séquence ANSI ou "" — la durée de vie `'a` garantit que la référence
/// retournée est valide aussi longtemps que `effects`.
pub fn get_effect<'a>(effects: &'a HashMap<String, String>, key: &str) -> &'a str {
    // `get` retourne Option<&String> : Some(&val) ou None
    // `map` transforme Some(&String) en Some(&str)
    // `unwrap_or` retourne la valeur ou "" si None
    effects.get(key).map(|s| s.as_str()).unwrap_or("")
}

// =============================================================================
// Tests unitaires
// =============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    /// Crée une map de définitions d'effets pour les tests
    fn default_define_effects() -> HashMap<String, String> {
        let mut m = HashMap::new();
        m.insert("Error".to_string(), "197".to_string());
        m.insert("n".to_string(),     "97/bold".to_string());
        m.insert("Title".to_string(), "167".to_string());
        m
    }

    #[test]
    fn test_effects_enabled() {
        let de = default_define_effects();
        let (effects, unset) = effects_setup(true, &de);

        // Reset ANSI correcte
        assert_eq!(unset, "\x1b[0m");
        // Couleur simple (197 → rouge)
        assert_eq!(effects.get("Error").unwrap(), "\x1b[38;5;197m");
        // Couleur + gras (97/bold)
        assert_eq!(effects.get("n").unwrap(), "\x1b[38;5;97m\x1b[1m");
        // La clé "Exists" doit être présente
        assert!(effects.contains_key("Exists"));
    }

    #[test]
    fn test_effects_disabled() {
        let de = default_define_effects();
        let (effects, unset) = effects_setup(false, &de);

        assert_eq!(unset, "");       // pas de reset
        assert!(effects.is_empty()); // map vide
    }

    #[test]
    fn test_bg_color() {
        let mut de = HashMap::new();
        de.insert("Test".to_string(), "5/bg10".to_string());
        let (effects, _) = effects_setup(true, &de);
        // Texte couleur 5 + fond couleur 10
        assert_eq!(effects.get("Test").unwrap(), "\x1b[38;5;5m\x1b[48;5;10m");
    }
}
