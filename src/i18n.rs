/// # i18n.rs — Système de traduction EN/FR
///
/// Équivalent de la fonction `LangText` du bash, qui appelait `gettext`.
/// Ici les traductions sont embarquées directement dans le binaire (pas de fichiers .mo).
///
/// ## Pourquoi embarquer les traductions ?
/// En bash, `gettext` cherche les fichiers .mo au runtime.
/// En Rust, on les inclut à la compilation → le binaire est autonome.
///
/// ## Lexique Rust spécifique à ce fichier
/// - `match key { ... }` : équivalent d'un switch/case, mais exhaustif en Rust
/// - `if fr { ... } else { ... }` : expression conditionnelle (retourne une valeur)
/// - `return format!("...", n)` : retour anticipé avec une chaîne formatée
/// - `&str` : référence vers une chaîne (légère, pas de copie)
/// - `String` : chaîne possédée (allouée, modifiable)
/// - `.to_string()` : convertit un &str en String

/// Retourne le texte traduit pour une clé donnée dans la langue demandée.
///
/// # Paramètres
/// - `key`  : identifiant du texte (ex: "prompt_text", "error_choice")
/// - `lang` : langue cible : "fr" pour français, autre = anglais
/// - `n`    : valeur numérique pour les formes plurielles (ngettext)
///
/// # Retour
/// La chaîne traduite. Les `%s` et `%d` sont des marqueurs de substitution
/// à remplacer avec `format_msg()`.
pub fn lang_text(key: &str, lang: &str, n: usize) -> String {
    let fr = lang == "fr";  // booléen : true si langue française

    // La construction `let s = match key { ... }` associe une valeur &str à `s`
    // selon la clé. À la fin, `s.to_string()` convertit en String possédée.
    let s = match key {

        // ── Erreurs ───────────────────────────────────────────────────────────
        "argument" =>
            if fr { "L'argument %s nécessite une valeur." }
            else  { "The %s argument needs a value." },

        "error_choice" =>
            if fr { "Le nombre %s est hors sélection." }
            else  { "The number %s is out of selection." },

        "error_arg_value" =>
            if fr { "%s : %s n'est pas une valeur acceptée." }
            else  { "%s: %s is not an accepted value." },

        "error_default_check" =>
            if fr { "%s : %s n'est pas dans la liste des propositions." }
            else  { "%s: %s is not in the proposals list." },

        "error_default_limit" =>
            if fr { "%s : Le nombre de valeur est plus élevé que le nombre de proposition." }
            else  { "%s: The number of values is greater than the number of items." },

        "error_default_mode" =>
            if fr { "%s : Impossible d'utiliser %s car le mode %s est désactivé." }
            else  { "%s: Impossible to use %s because %s mode is disabled." },

        "error_default_star" =>
            if fr { "%s : Impossible de coupler * avec une autre valeur." }
            else  { "%s: Impossible to associate * with another value." },

        "error_effects" =>
            if fr { "Les effets sont définis par un nombre entre 0 et 255 pour les couleurs ou par bold dim smul smso." }
            else  { "The effects are define by a number between 0 and 255 for effects or by bold dim smul smso." },

        "error_file_not_founded" =>
            if fr { "%s : fichier introuvable." }
            else  { "%s: file not founded." },

        "error_input" =>
            if fr { "L'argument input nécessite obligatoirement l'utilisation de %%n." }
            else  { "The input argument must have %%n." },

        "error_insufficient" =>
            if fr { "Nombre de proposition insuffisant." }
            else  { "Insufficient number of items." },

        "error_key" =>
            if fr { "La touche %s n'est pas utilisable." }
            else  { "%s key isn't usable." },

        "error_limit_max" =>
            if fr { "Limite maximale atteinte." }
            else  { "Maximum limit reached." },

        "error_min" =>
            if fr { "Nombre de réponse insufisant." }
            else  { "Number of answer insufficient." },

        "error_min_sup_max" =>
            if fr { "La valeur de --min ne peut être plus grande que celle de --max." }
            else  { "The --min value cannot be greater than the --max value." },

        "error_range" =>
            if fr { "%s : - nécessite une valeur MIN avant et une valeur MAX après." }
            else  { "%s: - needs a MIN value before and a MAX value after." },

        "error_numbers" =>
            if fr { "Le 2ème nombre doit être plus grand que le 1er." }
            else  { "The second number must be greater than the first." },

        "error_range_max" =>
            if fr { "La plage nécessite un 2ème nombre." }
            else  { "The range needs a second number." },

        "error_range_limit" =>
            if fr { "La plage excédera la limite du nombre de réponse." }
            else  { "The range will exceed the maximum answer number." },

        "error_sign" =>
            if fr { "Un nombre doit obligatoirement précéder le signe -." }
            else  { "A number must precede the - sign." },

        "error_sign_already" =>
            if fr { "Impossible de cumuler les signes -." }
            else  { "Impossible to add more - signs." },

        "error_sign_duplicate" =>
            if fr { "Cette nouvelle plage va faire doublon." }
            else  { "This value range will unnecessarily duplicate." },

        "error_unknow" =>
            if fr { "L'argument %s est inconnu." }
            else  { "The %s argument is unknow." },

        "error_used" =>
            if fr { "Nombre %s déjà inscrit." }
            else  { "%s number already entered." },

        "error_wtf" =>
            if fr { "Merci d'indiquer ce que vous avez fait à hizo@free.fr." }
            else  { "Please explain to hizo@free.fr how this error happened." },

        "error_zero" =>
            if fr { "%s : Un nombre ne peut commencer par 0." }
            else  { "%s: A number cannot start by 0." },

        // ── Textes généraux ───────────────────────────────────────────────────
        "prompt_text" => if fr { "Sélection : " } else { "Selection: " },
        "answer"      => if fr { "Réponse" }      else { "Answer" },
        "search_prompt" => if fr { "Filtre : " }  else { "Search: " },
        "search_no_results" => if fr { "Aucun résultat pour : " } else { "No results for: " },

        // ── Formes plurielles (ngettext) ──────────────────────────────────────
        // Ces clés utilisent `n` pour choisir singulier ou pluriel.
        // `return` ici sort de la fonction directement (court-circuit du match).
        "title_min_max_equal" => {
            return if fr {
                if n <= 1 { "Une réponse attendue".to_string() }
                else      { format!("{} réponses attendues", n) }
            } else {
                if n <= 1 { "One expected answer".to_string() }
                else      { format!("{} expected answers", n) }
            };
        }
        "title_min" => {
            return if fr {
                if n <= 1 { format!("Minimum d'{}réponse attendue", n) }
                else      { format!("Minimum de {} réponses attendues", n) }
            } else {
                if n <= 1 { format!("Minimum of {} expected answer", n) }
                else      { format!("Minimum of {} expected answers", n) }
            };
        }
        "title_max" => {
            return if fr {
                if n <= 1 { format!("Maximum d'{}réponse attendue", n) }
                else      { format!("Maximum de {} réponses attendues", n) }
            } else {
                if n <= 1 { format!("Maximum of {} expected answer", n) }
                else      { format!("Maximum of {} expected answers", n) }
            };
        }
        "title_min_max" => return "%d / %d".to_string(),

        // ── Aide dynamique (touche h/a) ───────────────────────────────────────
        "help1"  => if fr { "Aide à l'utilisation de HizoSelect" }
                    else  { "Help with the use of HizoSelect" },
        "help2"  => if fr { "Nombre de réponses attendues :" }
                    else  { "Number of expected answers:" },
        "help3"  => if fr { "Réponses possibles :" }
                    else  { "Possible answers:" },
        "help4"  => if fr { "Les nombres renvoient les valeurs correspondantes." }
                    else  { "The numbers select their items." },
        "help5"  => if fr { "Les ? renvoient des valeurs aléatoires." }
                    else  { "The ? select random items." },
        "help6"  => if fr { "Les plages de valeurs renvoient les valeurs entre x et y compris." }
                    else  { "The range select items starts from the first number to the second number included." },
        "help7"  => if fr { "Le * renvoie toutes les valeurs" }
                    else  { "The * select all items." },
        "help8"  => if fr { "Appuyer sur une touche pour quitter l'aide." }
                    else  { "Press any key for exiting the help." },
        "help9"  => if fr { "Il est possible de sélectionner plusieurs fois une même valeur." }
                    else  { "It's possible to select several times a same item." },
        "help10" => if fr { "Chaque proposition ne peut être sélectionnée qu'une seule fois." }
                    else  { "Each item can be only select one time." },
        "help11" => if fr { "Information :" }
                    else  { "Information:" },

        // ── Aide --help ───────────────────────────────────────────────────────
        "arg_help1"  => if fr { "Options :" }            else { "Options:" },
        "arg_help2"  => if fr { "Effets visuels des actions, commentaires, des erreurs, des nombres, du texte du prompt, des textes secrets, des textes et du titre." }
                        else  { "Effects of actions, commentaries, errors, numbers, prompt text, secret texts, texts and title." },
        "arg_help3"  => if fr { "Actions actives au démarrage. Si l'action est visible dans la barre, l'utilisateur peut la modifier." }
                        else  { "Enabled actions on start. If the action is visible in the bar, the user can change it." },
        "arg_help4"  => if fr { "Cache les messages d'erreur." }   else { "Hides error messages." },
        "arg_help5"  => if fr { "Réponses pré-rentrées." }          else { "Pre-filled answers." },
        "arg_help6"  => if fr { "Démonstration de commandes." }     else { "Demonstration of commands." },
        "arg_help7"  => if fr { "Affiche cette aide." }             else { "Displays this help." },
        "arg_help8"  => if fr { "Réponses obligatoires." }          else { "Mandatory answers." },
        "arg_help9"  => if fr { "Formatage des propositions." }     else { "Format of the items." },
        "arg_help10" => if fr { "Nombre maximal de réponse attendue." }
                        else  { "Maximal number of answers." },
        "arg_help11" => if fr { "Nombre minimal de réponse attendue." }
                        else  { "Minimal number of answers." },
        "arg_help12" => if fr { "Renvoi plusieurs fois la même réponse possible." }
                        else  { "Allows to return the same answer several times." },
        "arg_help13" => if fr { "Active l'utilisation des symboles dans les réponses." }
                        else  { "Enables the use of symbols in the answers." },
        "arg_help14" => if fr { "Texte affiché entre le titre et la liste de propositions." }
                        else  { "Displayed text between the title and the list of items." },
        "arg_help15" => if fr { "Range les propositions de l'argument choisi." }
                        else  { "Sort the proposals by the choiced argument." },
        "arg_help16" => if fr { "Formatage des réponses retournées." }
                        else  { "Format of the returned answers." },
        "arg_help17" => if fr { "Texte affiché lors de l'attente de réponse." }
                        else  { "Displayed text while waiting for the choice." },
        "arg_help18" => if fr { "Premier texte affiché comme un titre." }
                        else  { "First displayed text like a title." },
        "arg_help19" => if fr { "Supprime les propositions en doublon de l'argument choisi." }
                        else  { "Delete redundant items by the choiced argument." },
        "arg_help20" => if fr { "Version de la commande hizoselect" }
                        else  { "Version of the hizoselect command." },
        "arg_help21" => if fr { "Exemples :" }              else { "Examples:" },
        "arg_help22" => if fr { "Plus d'informations :" }   else { "More informations:" },
        "arg_help23" => if fr { "proposition(s)" }          else { "item(s)     " },
        "arg_help24" => if fr { "entier" }                  else { "int   " },
        "arg_help25" => if fr { "texte" }                   else { "text " },
        "arg_help26" => if fr { "Gestion du contenu de la barre et de ses actions." }
                        else  { "Management of the content of the bar and its actions." },
        "arg_help27" => if fr { "Origine des propositions, commande ET/OU stdin." }
                        else  { "Origin of the proposals, command AND/OR stdin." },
        "arg_help28" => if fr { "Délimiteur à utiliser entre les réponses retournées." }
                        else  { "Delimiter to use between of the returned items." },
        "arg_help29" => if fr { "Texte à ajouter dans l'écran d'aide." }
                        else  { "Text to add in the help screen." },
        "arg_help30" => if fr { "Aide de la commande HizoSelect" }
                        else  { "HizoSelect command help" },
        "arg_help31" => if fr { "Nom de la commande affiché dans les messages d'erreur." }
                        else  { "Name of the command displayed in error messages." },
        "arg_help32" => if fr { "Efface le terminal avant d'afficher les textes." }
                        else  { "Clear the terminal before display the texts." },
        "arg_help33" => if fr { "fichier" }    else { "file" },
        "arg_help34" => if fr { "Charge un fichier de configuration contenant des valeurs." }
                        else  { "Load a config file who contains some values." },
        "arg_help35" => if fr { "Délimiteur entre les propositions depuis stdin." }
                        else  { "Delimiter between the proposals from stdin" },
        "arg_help36" => if fr { "Active le filtrage incrémental (recherche en temps réel)." }
                        else  { "Enable incremental filtering (live search)." },

        "arg_help37" => if fr { "Charge des propositions depuis un fichier (.txt/.json/.csv, détection automatique)." }
                        else  { "Load proposals from a file (.txt/.json/.csv, auto-detected by extension)." },

        "arg_help40" => if fr { "Retourne les résultats en JSON (tableau d'objets avec tous les champs)." }
                        else  { "Return results as JSON (array of objects with all fields)." },

        "arg_help38" => if fr { "Retourne les résultats en CSV (entête + lignes, séparateur virgule)." }
                        else  { "Return results as CSV (header + rows, comma separator)." },

        "arg_help39" => if fr { "fichier" } else { "file" },

        "arg_help41" => if fr { "Valide automatiquement après N secondes avec ce qui est déjà sélectionné." }
                        else  { "Auto-validate after N seconds using whatever is already selected." },

        "arg_help43" => if fr { "Active l'historique des sélections (↑↓ pour naviguer). Fichier optionnel." }
                        else  { "Enable selection history (↑↓ to navigate). Optional file path." },

        "arg_help42" => if fr { "Désactive toutes les couleurs et effets ANSI." }
                        else  { "Disable all colors and ANSI effects." },

        // ── Lettres des touches de la barre d'actions ─────────────────────────
        // Ces lettres viennent du fichier fr/hizoselect.po
        "info_help_letter"   => if fr { "a" } else { "h" },  // aide / help
        "info_help_on"       => if fr { "Aide" }              else { "Help" },
        "info_effect_letter" => if fr { "e" } else { "e" },  // effets / effects
        "info_effect_on"     => if fr { "Activer les effets" }    else { "Enable effects" },
        "info_effect_off"    => if fr { "Désactiver les effets" } else { "Disable effects" },
        "info_view_letter"   => if fr { "c" } else { "v" },  // colonnes / view
        "info_view_on"       => if fr { "Vue en colonnes" }   else { "View in columns" },
        "info_view_off"      => if fr { "Vue en lignes" }     else { "View in lines" },
        "info_debug_letter"  => if fr { "d" } else { "d" },  // identique
        "info_debug_on"      => if fr { "Activer le debug" }  else { "Enable debug" },
        "info_debug_off"     => if fr { "Désactiver le debug" } else { "Disable debug" },
        "info_lang_letter"   => if fr { "l" } else { "l" },  // identique
        "info_lang_on"       => if fr { "Traduction française" }  else { "French translation" },
        "info_lang_off"      => if fr { "Traduction anglaise" }   else { "English translation" },
        "info_search_letter" => if fr { "r" } else { "s" },  // rechercher / search
        "info_search_on"     => if fr { "Rechercher" }        else { "Search" },
        "info_exit_letter"   => if fr { "q" } else { "q" },  // quitter / quit
        "info_exit_on"       => if fr { "Quitter" }           else { "Quit" },

        // Clé inconnue : retourne la clé entourée de crochets pour faciliter le debug
        _ => return format!("[{}]", key),
    };

    // Convertit le &str en String possédée (crée une copie en mémoire)
    s.to_string()
}

/// Formate un message en remplaçant les marqueurs `%s` et `%d` par des arguments.
///
/// # Exemple
/// ```
/// format_msg("L'argument %s nécessite une valeur.", &["--title"])
/// // → "L'argument --title nécessite une valeur."
/// ```
///
/// # Paramètres
/// - `template` : chaîne avec des marqueurs `%s` ou `%d`
/// - `args`     : slice de références vers des chaînes (`&[&str]`)
pub fn format_msg(template: &str, args: &[&str]) -> String {
    let mut result = template.to_string();
    // Remplace chaque marqueur par l'argument correspondant (dans l'ordre)
    for arg in args {
        // `find` retourne Option<usize> : Some(position) ou None
        if let Some(pos) = result.find("%s").or_else(|| result.find("%d")) {
            let end = pos + 2;  // "%s" fait 2 caractères
            // Concatène : avant le marqueur + argument + après le marqueur
            result = format!("{}{}{}", &result[..pos], arg, &result[end..]);
        }
    }
    result
}

// =============================================================================
// Tests unitaires
// =============================================================================
// En Rust, les tests s'écrivent directement dans le fichier source.
// `#[cfg(test)]` = compilé seulement lors des tests
// `#[test]`      = marque une fonction comme test
// `assert_eq!`   = vérifie l'égalité (panique si faux)

#[cfg(test)]
mod tests {
    use super::*;  // importe tout ce qui est dans le module parent

    #[test]
    fn test_lang_text_en() {
        assert_eq!(lang_text("prompt_text", "en", 0), "Selection: ");
        assert_eq!(lang_text("error_insufficient", "en", 0), "Insufficient number of items.");
        assert_eq!(lang_text("answer", "en", 0), "Answer");
    }

    #[test]
    fn test_lang_text_fr() {
        assert_eq!(lang_text("prompt_text", "fr", 0), "Sélection : ");
        assert_eq!(lang_text("error_insufficient", "fr", 0), "Nombre de proposition insuffisant.");
        assert_eq!(lang_text("answer", "fr", 0), "Réponse");
    }

    #[test]
    fn test_plural_en() {
        assert_eq!(lang_text("title_max", "en", 1), "Maximum of 1 expected answer");
        assert_eq!(lang_text("title_max", "en", 3), "Maximum of 3 expected answers");
    }

    #[test]
    fn test_plural_fr() {
        assert_eq!(lang_text("title_max", "fr", 1), "Maximum d'1réponse attendue");
        assert_eq!(lang_text("title_max", "fr", 3), "Maximum de 3 réponses attendues");
    }

    #[test]
    fn test_format_msg() {
        assert_eq!(
            format_msg("The %s argument needs a value.", &["--foo"]),
            "The --foo argument needs a value."
        );
        assert_eq!(
            format_msg("%s: %s is not an accepted value.", &["--bar", "xyz"]),
            "--bar: xyz is not an accepted value."
        );
    }

    #[test]
    fn test_lettres_fr() {
        // Vérifie que les lettres FR correspondent au fichier .po
        assert_eq!(lang_text("info_help_letter",   "fr", 0), "a"); // aide
        assert_eq!(lang_text("info_effect_letter", "fr", 0), "e"); // effets
        assert_eq!(lang_text("info_view_letter",   "fr", 0), "c"); // colonnes
        assert_eq!(lang_text("info_exit_letter",   "fr", 0), "q"); // quitter
    }

    #[test]
    fn test_lettres_en() {
        // Vérifie que les lettres EN sont correctes
        assert_eq!(lang_text("info_help_letter",   "en", 0), "h"); // help
        assert_eq!(lang_text("info_effect_letter", "en", 0), "e"); // effects
        assert_eq!(lang_text("info_view_letter",   "en", 0), "v"); // view
        assert_eq!(lang_text("info_exit_letter",   "en", 0), "q"); // quit
    }
}
