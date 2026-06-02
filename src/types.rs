/// # types.rs — Structures de données globales
///
/// Ce fichier définit toutes les structures et énumérations partagées
/// entre les différents modules de l'application.
///
/// ## Lexique Rust pour ce fichier
/// - `pub`          : public (visible depuis les autres fichiers)
/// - `struct`       : structure de données (équivalent d'une classe sans méthodes)
/// - `enum`         : énumération (liste de valeurs possibles)
/// - `impl`         : bloc de méthodes associées à une struct/enum
/// - `#[derive]`    : génération automatique de traits (Clone = copie, Debug = affichage debug)
/// - `Vec<T>`       : tableau dynamique (vecteur), équivalent de ArrayList
/// - `HashMap<K,V>` : table de hachage clé→valeur
/// - `Option<T>`    : valeur optionnelle : Some(valeur) ou None (pas de valeur)
/// - `String`       : chaîne de caractères possédée (modifiable)
/// - `&str`         : référence vers une chaîne (non modifiable, légère)
/// - `usize`        : entier non signé de la taille d'un pointeur (index, taille)
/// - `bool`         : booléen true/false
/// - `u8`           : entier non signé sur 8 bits (0..255)

use std::collections::HashMap;

/// Version et licence affichées par --version
pub const VERSION: &str = "4.0.0 - 01/06/2026";
pub const LICENCE: &str = "GNU GPL v3";

// =============================================================================
// Énumérations
// =============================================================================

/// Représente une réponse saisie par l'utilisateur (avant résolution des plages).
///
/// ## Variantes
/// - `Number(n)`  : un numéro de proposition (ex: 3)
/// - `Range(a,b)` : une plage de numéros (ex: 1-5 → propositions 1,2,3,4,5)
/// - `Random`     : tirage aléatoire (touche '?')
/// - `All`        : toutes les propositions (touche '*')
///
/// `Clone` permet de copier la valeur, `Debug` permet l'affichage de débogage.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Number(usize),
    Range(usize, usize),
    Random,
    All,
}

/// Élément de la liste résolue `answer_list`.
///
/// Contrairement à `Answer`, cette liste ne contient que des numéros concrets
/// et des marqueurs aléatoires (résolus juste avant la sortie).
#[derive(Clone, Debug, PartialEq)]
pub enum AnswerListEntry {
    /// Numéro de proposition concret (ex: 3)
    Number(usize),
    /// Emplacement à remplir par un numéro aléatoire (marqueur '?')
    Random,
}

/// Codes de retour de la fonction `answer_check`.
/// Indique si un nombre tapé est valide et peut être complété par d'autres chiffres.
///
/// ## Correspondance avec la version bash (return 0..5)
/// | Code Rust              | Valeur | Signification                                          |
/// |------------------------|--------|--------------------------------------------------------|
/// | CanGrowAndAvailable    | 0      | Peut avoir plus de chiffres ET est disponible          |
/// | CanGrowButUsed         | 1      | Peut avoir plus de chiffres MAIS déjà utilisé          |
/// | CantGrowButAvailable   | 2      | Ne peut plus grandir MAIS est disponible               |
/// | CantGrowAndUsed        | 3      | Ne peut plus grandir ET déjà utilisé                   |
/// | NotExists              | 4      | Le numéro n'existe pas dans les propositions           |
/// | StartsWithZero         | 5      | Le numéro commence par 0 (invalide)                    |
#[derive(Debug, PartialEq)]
pub enum AnswerCheckCode {
    CanGrowAndAvailable,
    CanGrowButUsed,
    CantGrowButAvailable,
    CantGrowAndUsed,
    NotExists,
    StartsWithZero,
}

// =============================================================================
// Structure principale
// =============================================================================

/// État complet de l'application. Contient toutes les variables globales
/// du script bash original rassemblées dans une seule structure.
///
/// En Rust, on préfère passer l'état explicitement plutôt que d'utiliser
/// des variables globales — c'est plus sûr et plus lisible.
#[derive(Clone, Debug)]
pub struct AppState {

    // ── Options de configuration (depuis le fichier .cfg ou les arguments CLI) ──

    /// Active la touche '*' (sélectionner tout). Bash: $All
    pub all: bool,

    /// Lettres actives dans la barre d'actions (ex: "hcvdle"). Bash: $Bar
    pub bar: String,

    /// Affichage en colonnes si true, en lignes si false. Bash: $Columns
    pub columns: bool,

    /// Affiche les messages d'erreur si true. Bash: $Debug
    pub debug: bool,

    /// Délimiteur entre les réponses retournées (ex: "\\n" pour retour à la ligne). Bash: $Delimiter
    pub delimiter: String,

    /// Active les effets de couleur ANSI. Bash: $Effect
    pub effect: bool,

    /// Format d'affichage des propositions (ex: "%n) %t"). Bash: $InputText
    pub input_text: String,

    /// Délimiteur des propositions lues depuis stdin. Bash: $InputDelimiter
    pub input_delimiter: Option<String>,

    /// Nombre minimum de réponses attendues (0 = pas de minimum). Bash: $Min
    pub min: usize,

    /// Nombre maximum de réponses autorisées (0 = pas de limite). Bash: $Max
    pub max: usize,

    /// Format des réponses retournées sur stdout (ex: "%t"). Bash: $OutputText
    pub output_text: String,

    /// Origine des propositions : 1=stdin seul, 2=commande+stdin, 3=stdin+commande. Bash: $ProposalsOrigin
    pub proposals_origin: u8,

    /// Active la touche '?' (réponse aléatoire). Bash: $Random
    pub random: bool,

    /// Active la syntaxe de plage "x-y". Bash: $Range
    pub range: bool,

    /// Mode unique : chaque proposition ne peut être choisie qu'une fois. Bash: $Uniq
    pub uniq: bool,

    /// Champ utilisé pour le dédoublonnage (ex: "%t"). Bash: $UniqueItem
    pub unique_item: Option<String>,

    /// Champ utilisé pour le tri (ex: "%t"). Bash: $SortType
    pub sort_type: Option<String>,

    /// Efface le terminal avant l'affichage si true. Bash: $ClearTerminal
    pub clear_terminal: bool,

    /// Active le filtrage incrémental par frappe. Bash: $SearchMode
    pub search_mode: bool,

    /// Fichier à lire pour charger des propositions supplémentaires. Bash: $ReadFile
    pub read_file: Option<String>,

    /// Chemin du fichier d'historique (None = désactivé). Bash: $HistoryFile
    pub history_file: Option<String>,

    /// Entrées chargées depuis le fichier d'historique.
    pub history_entries: Vec<String>,

    /// Index de navigation dans l'historique (None = saisie courante).
    pub history_index: Option<usize>,

    /// Sauvegarde des réponses courantes lors de la navigation dans l'historique.
    pub history_saved_answers: Vec<Answer>,

    /// Délai en secondes avant validation automatique (0 = désactivé). Bash: $Timeout
    pub timeout: u64,

    /// Secondes restantes avant timeout (mis à jour à chaque seconde pour l'affichage).
    pub timeout_remaining: u64,

    /// Sortie en JSON (un objet par réponse, tableau). Bash: $JsonOutput
    pub json_output: bool,

    /// Sortie en CSV (entête + lignes). Bash: $CsvOutput
    pub csv_output: bool,

    /// Tampon de caractères saisis pour le filtre actif. Bash: $SearchBuffer
    pub search_buffer: String,

    /// Indices des propositions actuellement visibles après filtre. Bash: $FilteredIndices
    pub filtered_indices: Vec<usize>,

    // ── Données des propositions et réponses ────────────────────────────────

    /// Liste des propositions indexée à partir de 1.
    /// L'index 0 contient une chaîne vide (placeholder).
    /// Ex: proposals[1] = "%t=Sushis %c=Japanese". Bash: $Proposals[]
    pub proposals: Vec<String>,

    /// Réponses en cours de saisie par l'utilisateur. Bash: $Answers[]
    pub answers: Vec<Answer>,

    /// Réponse partielle en cours de frappe (ex: "12" ou "3-"). Bash: $AnswerTemp
    pub answer_temp: String,

    /// Liste résolue des réponses (plages développées, * expandé). Bash: $AnswerList[]
    pub answer_list: Vec<AnswerListEntry>,

    /// Réponses forcées par --force (toujours incluses, non supprimables). Bash: $ForceAnswers[]
    pub force_answers: Vec<Answer>,

    // ── Effets visuels ──────────────────────────────────────────────────────

    /// Table des séquences ANSI par nom (ex: "Error" → "\x1b[38;5;197m").
    /// Vide si les effets sont désactivés. Bash: $Effects[]
    pub effects: HashMap<String, String>,

    /// Définition des effets avant conversion ANSI (ex: "Error" → "197").
    /// Sert à recalculer effects[] quand on active/désactive les couleurs. Bash: $DefineEffects[]
    pub define_effects: HashMap<String, String>,

    /// Séquence ANSI de remise à zéro des couleurs ("\x1b[0m" ou ""). Bash: $Unset
    pub unset_str: String,

    // ── Métadonnées d'interface ─────────────────────────────────────────────

    /// Nom de la commande affiché dans les erreurs (--name). Bash: $Name
    pub name: Option<String>,

    /// Titre affiché en haut (--title). Bash: $Title
    pub title: Option<String>,

    /// Texte explicatif entre le titre et la liste (--text). Bash: $Text
    pub text: Option<String>,

    /// Texte additionnel dans l'aide dynamique (--info). Bash: $Info
    pub info: Option<String>,

    /// Texte du prompt de saisie (--prompt). Bash: $PromptText
    pub prompt_text: Option<String>,

    /// Préfixe du prompt pour les réponses forcées (ex: "1 2 "). Bash: $PromptTextForce
    pub prompt_text_force: String,

    // ── Barre d'actions ─────────────────────────────────────────────────────

    /// Lettres disponibles pour la barre (référence fixe "hcvdle"). Bash: $BarLetters
    pub bar_letters: String,

    /// Lettre active pour l'aide (h en EN, a en FR). Bash: $HelpLetter
    pub help_letter: char,

    /// Lettre active pour les effets (e en EN et FR). Bash: $EffectLetter
    pub effect_letter: char,

    /// Lettre active pour la vue colonnes (v en EN, c en FR). Bash: $ViewLetter
    pub view_letter: char,

    /// Lettre active pour le debug (d dans les deux langues). Bash: $DebugLetter
    pub debug_letter: char,

    /// Lettre active pour la langue (l dans les deux langues). Bash: $LangLetter
    pub lang_letter: char,

    /// Lettre active pour quitter (q dans les deux langues). Bash: $ExitLetter
    pub exit_letter: char,

    /// Lettre active pour le search (s dans les deux langues). Bash: $SearchLetter
    pub search_letter: char,

    /// Barre originale en lettres anglaises (sert de référence pour la traduction). Bash: $OriginalBar
    pub original_bar: String,

    // ── Variables système ───────────────────────────────────────────────────

    /// Le mode colonnes est toujours disponible (implémenté en Rust). Bash: $ColumnExists
    pub column_exists: bool,

    /// Langue active : "en" ou "fr". Bash: $LANGUAGE
    pub language: String,

    /// Chemin du dossier contenant le binaire. Bash: $Folder
    pub folder: String,

    // ── Variables temporaires (utilisées pendant le parsing des arguments) ──

    /// Valeur brute de --answers/--default avant traitement. Bash: $AnswersTemp
    pub _answers_temp: Option<String>,

    /// Valeur brute de --force avant traitement. Bash: $ForceAnswersTemp
    pub _force_temp: Option<String>,
}

/// Implémentation du trait `Default` pour `AppState`.
/// `Default::default()` crée une instance avec toutes les valeurs par défaut
/// du script bash (équivalent des initialisations en haut de hizoselect).
impl Default for AppState {
    fn default() -> Self {
        // Initialisation des effets de couleur par défaut
        // (nombre = code couleur ANSI 256, "bold" = gras)
        let mut define_effects = HashMap::new();
        define_effects.insert("ActKey".to_string(),  "185/bold".to_string()); // Jaune gras
        define_effects.insert("ActName".to_string(), "27".to_string());       // Bleu
        define_effects.insert("Error".to_string(),   "197".to_string());      // Rouge
        define_effects.insert("n".to_string(),       "97/bold".to_string());  // Mauve gras
        define_effects.insert("Prompt".to_string(),  "31".to_string());       // Bleu-vert
        define_effects.insert("t".to_string(),       "27".to_string());       // Bleu
        define_effects.insert("Title".to_string(),   "167".to_string());      // Orange
        define_effects.insert("OK".to_string(),      "35".to_string());       // Vert pomme
        define_effects.insert("Maybe".to_string(),   "131".to_string());      // Orange doux
        define_effects.insert("Last".to_string(),    "97".to_string());       // Mauve

        // Le mode colonnes est toujours disponible (implémenté en pur Rust)
        let column_exists = true;

        // Détecte la langue depuis les variables d'environnement
        // Essaie dans l'ordre : LANGUAGE, LC_ALL, LC_MESSAGES, LANG
        // Important: vérifier aussi si la variable est vide, pas seulement si elle n'existe pas

        let lang_raw = std::env::var("LANGUAGE")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("LC_ALL").ok().filter(|s| !s.is_empty()))
            .or_else(|| std::env::var("LC_MESSAGES").ok().filter(|s| !s.is_empty()))
            .or_else(|| std::env::var("LANG").ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "en".to_string());

        let language = lang_raw
            .chars()
            .take(2)                             // garde seulement les 2 premiers caractères (ex: "fr" depuis "fr_FR.UTF-8")
            .collect::<String>()
            .to_lowercase();

        let language = if language == "fr" { "fr".to_string() } else { "en".to_string() };

        AppState {
            // Options par défaut (identiques à la version bash)
            all:              true,
            bar:              "hcvdlse".to_string(),
            columns:          false,
            debug:            true,
            delimiter:        "\\n".to_string(),
            effect:           true,
            input_text:       "%n) %t".to_string(),
            input_delimiter:  None,
            min:              0,
            max:              0,
            output_text:      "%t".to_string(),
            proposals_origin: 2,
            random:           true,
            range:            true,
            uniq:             true,
            unique_item:      None,
            sort_type:        None,
            clear_terminal:   false,
            search_mode:      false,
            history_file:          None,
            history_entries:       Vec::new(),
            history_index:         None,
            history_saved_answers: Vec::new(),
            timeout:          0,
            timeout_remaining: 0,
            read_file:        None,
            json_output:      false,
            csv_output:       false,
            search_buffer:    String::new(),
            filtered_indices: Vec::new(),

            // Le tableau proposals commence à l'index 1 (index 0 = placeholder vide)
            proposals:         vec!["".to_string()],
            answers:           Vec::new(),
            answer_temp:       String::new(),
            answer_list:       Vec::new(),
            force_answers:     Vec::new(),

            effects:           HashMap::new(),
            define_effects,
            unset_str:         String::new(),

            name:              None,
            title:             None,
            text:              None,
            info:              None,
            prompt_text:       None,
            prompt_text_force: String::new(),

            bar_letters:  "hcvdlse".to_string(),
            help_letter:  'h',
            effect_letter:'e',
            view_letter:  'v',
            debug_letter: 'd',
            lang_letter:  'l',
            exit_letter:  'q',
            search_letter:'s',
            original_bar: "hcvdlse".to_string(),

            column_exists,
            language,
            folder: String::new(),

            _answers_temp: None,
            _force_temp:   None,
        }
    }
}

/// Méthodes utilitaires sur AppState.
/// En Rust, `impl StructName { ... }` ajoute des méthodes à une structure,
/// comme les méthodes d'une classe en Python/Java/C++.
impl AppState {
    /// Retourne le nombre de propositions (sans compter le placeholder à l'index 0).
    /// `self` = instance courante (équivalent de `this` en Java/Python)
    pub fn proposal_count(&self) -> usize {
        self.proposals.len().saturating_sub(1)
    }

    /// Retourne true si l'index donné est une proposition valide (non vide).
    pub fn is_valid_proposal(&self, index: usize) -> bool {
        index > 0 && index < self.proposals.len() && !self.proposals[index].is_empty()
    }

    /// Retourne la liste de tous les indices valides (1, 2, 3...).
    /// `filter` est un itérateur qui ne garde que les éléments satisfaisant la condition.
    /// `collect()` transforme l'itérateur en Vec<usize>.
    pub fn valid_proposal_indices(&self) -> Vec<usize> {
        (1..self.proposals.len())
            .filter(|&i| !self.proposals[i].is_empty())
            .collect()
    }

    /// Retourne les numéros concrets de answer_list (ignore les Random).
    /// `filter_map` combine filter + map : garde et transforme en même temps.
    pub fn resolved_answer_numbers(&self) -> Vec<usize> {
        self.answer_list.iter().filter_map(|e| {
            if let AnswerListEntry::Number(n) = e { Some(*n) } else { None }
        }).collect()
    }
}
