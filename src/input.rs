/// # input.rs — Boucle interactive de saisie clavier
///
/// Équivalent de la boucle `while IFS='' read -r -u 2 -sn 1 Touche` du bash.
/// C'est le cœur de l'interface utilisateur : attend les touches une par une
/// et met à jour l'état en conséquence.
///
/// ## Architecture
/// 1. `RawTty` ouvre `/dev/tty` en mode raw (lit les touches sans attendre Entrée)
/// 2. `read_key` lit un octet et le convertit en `KeyInput`
/// 3. `run_input_loop` boucle sur les touches et gère chaque cas
/// 4. Des fonctions dédiées gèrent chaque type de touche
///
/// ## Mode raw terminal
/// En mode normal (cooked), le terminal attend Entrée avant d'envoyer les données.
/// En mode raw (`cfmakeraw`), chaque touche est envoyée immédiatement.
/// `cfmakeraw` désactive aussi `ISIG`, donc Ctrl+C envoie `0x03` (ETX) au lieu
/// du signal SIGINT — on le gère explicitement comme un exit.
///
/// ## /dev/tty vs stdin
/// On ouvre `/dev/tty` plutôt que stdin car stdin peut être un pipe
/// (ex: `ls | hizoselect`). `/dev/tty` est toujours le terminal de l'utilisateur.
///
/// ## Lexique Rust
/// - `impl Drop for RawTty` : restaure le terminal automatiquement quand RawTty
///   sort de portée (équivalent d'un destructeur C++)
/// - `unsafe { ... }`       : appel de fonction C (libc) non vérifié par Rust
/// - `libc::tcgetattr`      : lit les paramètres du terminal
/// - `libc::cfmakeraw`      : configure le mode raw
/// - `libc::tcsetattr`      : applique les paramètres au terminal

use std::io::{Read, Write};
use std::fs::OpenOptions;
use std::os::unix::io::AsRawFd;

use crate::types::{Answer, AnswerCheckCode, AnswerListEntry, AppState};
use crate::selection::{answer_check, answer_numbers, limit_check, range_check, answer_list_contains_number, answer_read};
use crate::display::{error_message, last_text, display_texts, display_help, filter_proposals, CLEAR_LINE};
use crate::i18n::lang_text;
use crate::effects::effects_setup;

/// Représente une touche lue depuis le terminal en mode raw.
/// Chaque variante correspond à une action dans la boucle principale.
#[derive(Debug, PartialEq)]
pub enum KeyInput {
    Digit(char),      // '0'-'9' : construction d'un numéro
    Dash,             // '-'     : séparateur de plage (ex: 2-5)
    Question,         // '?'     : réponse aléatoire
    Star,             // '*'     : toutes les réponses
    Separator,        // ' ',',',';','+',Tab : valide la saisie en cours
    Enter,            // Entrée  : validation finale
    Backspace,        // ⌫       : supprime le dernier caractère saisi
    Escape,           // Échap   : quitte sans valider (aussi Ctrl+C)
    ActionKey(char),  // h/c/v/d/l/e : actions de la barre
    HistoryUp,        // ↑ : entrée précédente dans l'historique
    HistoryDown,      // ↓ : entrée suivante dans l'historique
    Special,          // Fx, etc. : ignorées
    Unknown(char),    // Autre touche : ignorée avec message d'erreur
}

/// Gère le terminal en mode raw.
/// Ouvre `/dev/tty`, active le mode raw pour la saisie caractère par caractère.
/// Le terminal est AUTOMATIQUEMENT restauré quand cette struct est détruite
/// (grâce au trait `Drop`).
pub struct RawTty {
    tty:      std::fs::File,  // descripteur de fichier /dev/tty
    original: libc::termios,  // paramètres originaux (pour restauration)
}

impl RawTty {
    /// Ouvre /dev/tty et active le mode raw.
    ///
    /// ## Paramètres du mode raw (cfmakeraw)
    /// - ICANON désactivé : lecture caractère par caractère (sans buffer de ligne)
    /// - ECHO désactivé   : les touches ne sont pas réaffichées
    /// - ISIG désactivé   : Ctrl+C envoie 0x03 au lieu de SIGINT
    /// - OPOST maintenu   : la sortie est traitée normalement (\n → \r\n)
    pub fn open() -> Result<Self, std::io::Error> {
        let tty = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
        let fd = tty.as_raw_fd();

        let mut original: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(fd, &mut original) } != 0 {
            return Err(std::io::Error::last_os_error());
        }

        // Mode raw
        let mut raw = original;
        unsafe { libc::cfmakeraw(&mut raw) };
        // Garde OPOST pour que les sorties stderr fonctionnent normalement
        raw.c_oflag |= libc::OPOST;

        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
            return Err(std::io::Error::last_os_error());
        }

        Ok(RawTty { tty, original })
    }

    /// Lit un octet depuis le terminal.
    /// Retourne `Some(octet)` ou `None` si erreur/EOF.
    /// `[0u8]` = tableau d'un seul octet initialisé à 0.
    pub fn read_byte(&mut self) -> Option<u8> {
        let mut buf = [0u8];
        self.tty.read_exact(&mut buf).ok()?;
        Some(buf[0])
    }

    /// Vérifie si des octets sont disponibles immédiatement (poll avec timeout 0 ms).
    /// `libc::poll` est l'appel système Unix pour surveiller des descripteurs de fichiers.
    pub fn has_input(&self) -> bool {
        self.wait_for_input(0)
    }

    /// Attend une entrée jusqu'à `timeout_ms` millisecondes.
    /// Retourne `true` si une entrée est disponible, `false` si timeout écoulé.
    pub fn wait_for_input(&self, timeout_ms: i32) -> bool {
        let fd = self.tty.as_raw_fd();
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        unsafe { libc::poll(&mut pfd, 1, timeout_ms) > 0 }
    }

    /// Lit et jette tous les octets disponibles immédiatement
    pub fn drain(&mut self) {
        let mut buf = [0u8; 32];
        while self.has_input() {
            let _ = self.tty.read(&mut buf);
        }
    }
}

/// `Drop` = destructeur automatique.
/// Rust appelle `drop()` automatiquement quand `RawTty` sort de portée
/// (fin de fonction, return, ou panic). Cela garantit la restauration du terminal.
impl Drop for RawTty {
    fn drop(&mut self) {
        let fd = self.tty.as_raw_fd();
        // Restaure les paramètres originaux du terminal
        unsafe { libc::tcsetattr(fd, libc::TCSANOW, &self.original) };
    }
}

/// Lit une touche du terminal et la convertit en `KeyInput`.
/// Équivalent de `read -sn 1` en bash.
///
/// ## Gestion des séquences d'échappement
/// Les touches spéciales (flèches, Fx, Début, Fin...) envoient plusieurs octets
/// commençant par `\x1b` (ESC). On les détecte en vérifiant s'il y a d'autres
/// octets disponibles immédiatement après l'ESC (`has_input()`).
fn read_key(tty: &mut RawTty, _state: &AppState) -> KeyInput {
    let byte = match tty.read_byte() {
        Some(b) => b,
        None => return KeyInput::Special,
    };

    match byte {
        // Entrée
        b'\r' | b'\n' => KeyInput::Enter,

        // Backspace
        0x7f | 0x08 => KeyInput::Backspace,

        // Ctrl+C (0x03) : cfmakeraw désactive ISIG, donc Ctrl+C envoie ETX
        // au lieu de SIGINT — on le traite comme un exit propre
        0x03 => KeyInput::Escape,

        // ESC ou séquence de touche spéciale (\x1b[A = ↑, \x1b[B = ↓, etc.)
        0x1b => {
            if tty.has_input() {
                let b2 = tty.read_byte().unwrap_or(0);
                if b2 == b'[' && tty.has_input() {
                    let b3 = tty.read_byte().unwrap_or(0);
                    // Vide les octets restants éventuels (ex: \x1b[1;5A)
                    while tty.has_input() { tty.read_byte(); }
                    match b3 {
                        b'A' => KeyInput::HistoryUp,
                        b'B' => KeyInput::HistoryDown,
                        _ => KeyInput::Special,
                    }
                } else {
                    while tty.has_input() { tty.read_byte(); }
                    KeyInput::Special
                }
            } else {
                KeyInput::Escape
            }
        }

        // Espace, tab, virgule, point-virgule, plus
        b' ' | b'\t' | b',' | b';' | b'+' => KeyInput::Separator,

        b'-' => KeyInput::Dash,
        b'?' => KeyInput::Question,
        b'*' => KeyInput::Star,

        // Chiffres
        b'0'..=b'9' => KeyInput::Digit(byte as char),

        // Lettres (potentielles touches d'action)
        b'a'..=b'z' | b'A'..=b'Z' => {
            let c = (byte as char).to_lowercase().next().unwrap_or(byte as char);
            KeyInput::ActionKey(c)
        }

        _ => KeyInput::Unknown(byte as char),
    }
}

/// Retourne true si l'environnement est non-interactif (pas de terminal).
/// Vérifie que stderr (fd 2) ET stdin (fd 0) ne sont pas des terminaux.
pub fn is_non_interactive() -> bool {
    unsafe { libc::isatty(2) == 0 && libc::isatty(0) == 0 }
}

/// Boucle principale d'interaction avec l'utilisateur.
/// Équivalent de la boucle `while IFS='' read -r -u 2 -sn 1 Touche` du bash.
///
/// ## Flux principal
/// 1. Affiche le prompt initial
/// 2. Boucle infinie : lit une touche, la traite, met à jour l'affichage
/// 3. Si l'utilisateur appuie sur Entrée ET les réponses valident min/max → retour Ok(())
/// 4. Si l'utilisateur appuie sur Échap/Ctrl+C → retour Err("exit")
///
/// ## Gestion du mode unique
/// En mode unique (`state.uniq = true`), les réponses sont dédoublonnées :
/// si l'utilisateur tape "1 1", la deuxième saisie "1" est ignorée avec un message.
///
/// ## Affichage
/// `last_text(level, state)` met à jour la barre inférieure :
/// - level 0 = erreur (restée jusqu'à la touche suivante)
/// - level 1 = prompt normal (remplacé à la prochaine touche)
/// - level 2 = initial (juste un prompt)

/// Réaffiche l'écran en mode recherche (efface + redessine avec filtre)
fn refresh_search(state: &mut AppState) {
    // Met à jour les indices filtrés
    if state.search_buffer.is_empty() {
        state.filtered_indices.clear();
    } else {
        state.filtered_indices = filter_proposals(&state.proposals, &state.search_buffer);
    }

    eprint!("\x1b[H\x1b[2J");
    display_texts(state);
    last_text(1, state);
}

pub fn run_input_loop(state: &mut AppState) -> Result<(), String> {
    let mut tty = RawTty::open()
        .map_err(|e| format!("Cannot open /dev/tty: {}", e))?;

    // Deadline pour le timeout (Instant::now() + durée)
    let deadline = if state.timeout > 0 {
        state.timeout_remaining = state.timeout;
        Some(std::time::Instant::now() + std::time::Duration::from_secs(state.timeout))
    } else {
        None
    };

    // Affichage initial du prompt
    eprintln!();
    last_text(2, state);

    loop {
        // Gestion du timeout : poll par tranches d'1 seconde pour le countdown
        let key = if let Some(deadline) = deadline {
            let now = std::time::Instant::now();
            if now >= deadline {
                // Timeout expiré : valider l'état courant
                state.timeout_remaining = 0;
                last_text(1, state);
                if handle_enter(state) { break; }
                // Si handle_enter retourne false (min non atteint), on quitte quand même
                return Ok(());
            }
            let remaining_secs = deadline.saturating_duration_since(now).as_secs();
            if remaining_secs != state.timeout_remaining {
                state.timeout_remaining = remaining_secs;
                last_text(1, state);
            }
            // Poll 1 seconde max pour mettre à jour le countdown
            if !tty.wait_for_input(1000) {
                continue; // pas d'entrée, reboucle pour mettre à jour le countdown
            }
            read_key(&mut tty, state)
        } else {
            read_key(&mut tty, state)
        };

        let _ = std::io::stderr().flush();

        // Toute touche de saisie quitte la navigation historique
        match key {
            KeyInput::Digit(_) | KeyInput::ActionKey(_) | KeyInput::Dash |
            KeyInput::Question | KeyInput::Star | KeyInput::Separator |
            KeyInput::Backspace => {
                if state.history_index.is_some()
                    && !matches!(key, KeyInput::Backspace)
                {
                    // Quitte la navigation sans restaurer : l'utilisateur commence une nouvelle saisie
                    state.history_index = None;
                    state.history_saved_answers.clear();
                }
            }
            _ => {}
        }

        match key {
            // --- Chiffre ---
            KeyInput::Digit(c) => {
                if state.search_mode {
                    // En mode recherche, ajoute le chiffre au buffer
                    state.search_buffer.push(c);
                    refresh_search(state);
                } else {
                    if !limit_check(&state.answer_list, state.max) {
                        error_message(false, "error_limit_max", true, state);
                        continue;
                    }

                    handle_digit(c, state);
                    last_text(1, state);
                }
            }

            // --- Tiret (début de range) ---
            KeyInput::Dash => {
                handle_dash(state);
                last_text(1, state);
            }

            // --- ? (aléatoire) ---
            KeyInput::Question => {
                if !state.random {
                    let ans = lang_text("answer", &state.language, 0);
                    error_message(false, &format!("error_default_mode@{}@?@random", ans), true, state);
                    continue;
                }

                // Si * était utilisé et mode unique, réinitialise
                let has_star = state.answers.iter().any(|a| matches!(a, Answer::All));
                if has_star && state.uniq {
                    state.answers.clear();
                }

                if !limit_check(&state.answer_list, state.max) {
                    error_message(false, "error_limit_max", true, state);
                    continue;
                }

                state.answers.push(Answer::Random);
                state.answer_temp.clear();
                state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
                last_text(1, state);
            }

            // --- * (tout sélectionner) ---
            KeyInput::Star => {
                if !state.all {
                    let ans = lang_text("answer", &state.language, 0);
                    error_message(false, &format!("error_default_mode@{}@*@all", ans), true, state);
                    continue;
                }

                if state.uniq {
                    state.answers = vec![Answer::All];
                    state.answer_temp.clear();
                } else {
                    state.answers.push(Answer::All);
                }

                state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
                last_text(1, state);
            }

            // --- Séparateur (espace, virgule, etc.) ---
            KeyInput::Separator => {
                if !limit_check(&state.answer_list, state.max) {
                    continue;
                }

                if state.answer_temp.is_empty() {
                    continue;
                }

                handle_separator(state);
                last_text(1, state);
            }

            // --- Entrée (validation finale ou sortie du mode search) ---
            KeyInput::Enter => {
                if state.search_mode {
                    // En mode recherche, Enter quitte le filtre et revient au mode normal
                    state.search_mode = false;
                    refresh_search(state);
                } else if handle_enter(state) {
                    break; // Sort de la boucle
                }
                // Continue si validation échouée (min non atteint, etc.)
            }

            // --- Retour arrière ou suppression du buffer de recherche ---
            KeyInput::Backspace => {
                if state.search_mode && !state.search_buffer.is_empty() {
                    // En mode recherche, supprime le dernier caractère du buffer
                    state.search_buffer.pop();
                    refresh_search(state);
                } else {
                    // Comportement normal en mode saisie
                    handle_backspace(state);
                    last_text(1, state);
                }
            }

            // --- Échap (quitter ou vider le buffer de recherche) ---
            KeyInput::Escape => {
                if state.search_mode && !state.search_buffer.is_empty() {
                    // En mode recherche, vide le buffer
                    state.search_buffer.clear();
                    refresh_search(state);
                } else {
                    // Comportement normal : quitter
                    state.answers.clear();
                    state.answer_temp.clear();
                    last_text(1, state);
                    return Err("exit".to_string());
                }
            }

            // --- Touche d'action ou caractère de recherche ---
            KeyInput::ActionKey(c) => {
                if state.search_mode {
                    // En mode recherche, ajoute la lettre au buffer
                    state.search_buffer.push(c);
                    refresh_search(state);
                } else if handle_action_key(c, state, &mut tty) {
                    return Err("exit".to_string());
                }
            }

            // --- Historique : flèche ↑ ---
            KeyInput::HistoryUp => {
                handle_history_up(state);
                last_text(1, state);
            }

            // --- Historique : flèche ↓ ---
            KeyInput::HistoryDown => {
                handle_history_down(state);
                last_text(1, state);
            }

            // --- Touche spéciale (Fx…) ---
            KeyInput::Special => {}

            KeyInput::Unknown(c) => {
                error_message(false, &format!("error_key@{}", c), true, state);
            }
        }
    }

    Ok(())
}

/// Gère l'appui sur un chiffre
fn handle_digit(c: char, state: &mut AppState) {
    if state.answer_temp.is_empty() || is_pure_number(&state.answer_temp) {
        // Contexte: nombre simple ou début
        let number_str = if state.answer_temp.is_empty() {
            c.to_string()
        } else {
            format!("{}{}", state.answer_temp, c)
        };

        // Si un filtre est actif, vérifier que le numéro fait partie des indices filtrés
        if !state.filtered_indices.is_empty() {
            if let Ok(num) = number_str.parse::<usize>() {
                // Vérifier si le numéro est exactement dans les indices filtrés
                if num > 0 && !state.filtered_indices.contains(&num) {
                    // Vérifier s'il y a des numéros plus grands commençant par ce préfixe
                    let can_grow = state.filtered_indices.iter().any(|&i| {
                        let s = i.to_string();
                        s.len() > number_str.len() && s.starts_with(&number_str)
                    });
                    if !can_grow {
                        error_message(false, &format!("error_choice@{}", number_str), true, state);
                        return;
                    }
                }
            }
        }

        let code = answer_check(&state.proposals, &state.answer_list, state.uniq, &number_str);

        match code {
            AnswerCheckCode::CanGrowAndAvailable | AnswerCheckCode::CanGrowButUsed => {
                state.answer_temp = number_str;
            }
            AnswerCheckCode::CantGrowButAvailable => {
                state.answers.push(Answer::Number(number_str.parse().unwrap()));
                state.answer_temp.clear();
                state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
            }
            AnswerCheckCode::CantGrowAndUsed => {
                error_message(false, &format!("error_used@{}", number_str), true, state);
            }
            AnswerCheckCode::NotExists => {
                error_message(false, &format!("error_choice@{}", number_str), true, state);
            }
            AnswerCheckCode::StartsWithZero => {
                let ans = lang_text("answer", &state.language, 0);
                error_message(false, &format!("error_zero@{}", ans), true, state);
            }
        }
        return;
    } else if state.answer_temp.contains('-') {
        // Contexte: range (min-[max en cours])
        let dash_pos = state.answer_temp.rfind('-').unwrap();
        let min_str = &state.answer_temp[..dash_pos];
        let max_str = format!("{}{}", &state.answer_temp[dash_pos + 1..], c);

        let min_val: usize = min_str.parse().unwrap_or(0);

        let code = answer_check(&state.proposals, &state.answer_list, state.uniq, &max_str);

        match code {
            AnswerCheckCode::CanGrowAndAvailable => {
                let max_parsed = max_str.parse::<usize>().unwrap_or(0);
                if min_val < max_parsed {
                    // max > min : range potentiellement valide, vérifications complètes
                    if state.uniq {
                        let has_dup = (min_val..=max_parsed).any(|x| answer_list_contains_number(&state.answer_list, x));
                        if has_dup {
                            error_message(false, &format!("error_used@{}", max_parsed), true, state);
                            return;
                        }

                        // Vérifie si on peut encore étendre le range
                        let can_extend = state.proposals.iter().enumerate().skip(1)
                            .any(|(i, p)| !p.is_empty() && {
                                let s = i.to_string();
                                s.len() > max_str.len() && s.starts_with(&max_str)
                                && !answer_list_contains_number(&state.answer_list, i)
                            });

                        if can_extend {
                            state.answer_temp = format!("{}-{}", min_str, max_str);
                        } else {
                            state.answers.push(Answer::Range(min_val, max_parsed));
                            state.answer_temp.clear();
                            state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
                        }
                    } else {
                        state.answer_temp = format!("{}-{}", min_str, max_str);
                    }
                } else {
                    // max encore inférieur à min — l'utilisateur est en train de taper (ex: "10-1" → vise "10-15")
                    state.answer_temp = format!("{}-{}", min_str, max_str);
                }
            }
            AnswerCheckCode::CanGrowButUsed => {
                state.answer_temp = format!("{}-{}", min_str, max_str);
            }
            AnswerCheckCode::CantGrowButAvailable => {
                let max_val: usize = max_str.parse().unwrap_or(0);
                if min_val < max_val {
                    match range_check(&state.proposals, &format!("{}-{}", min_str, max_str)) {
                        Ok(()) => {
                            if !state.uniq || !check_range_duplicates(min_val, max_val, &state.answer_list) {
                                let range_limit = state.answer_list.len() + max_val - min_val + 1;
                                if state.max == 0 || range_limit <= state.max {
                                    state.answers.push(Answer::Range(min_val, max_val));
                                    state.answer_temp.clear();
                                    state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
                                } else {
                                    error_message(false, "error_range_limit", true, state);
                                }
                            }
                        }
                        Err(err_key) => {
                            error_message(false, err_key, true, state);
                        }
                    }
                }
            }
            _ => {
                error_message(false, &format!("error_choice@{}", max_str), true, state);
            }
        }
    }
}

/// Vérifie si un range contient des doublons avec la liste courante
fn check_range_duplicates(min: usize, max: usize, list: &[AnswerListEntry]) -> bool {
    (min..=max).any(|x| answer_list_contains_number(list, x))
}

fn is_pure_number(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Gère l'appui sur le tiret
fn handle_dash(state: &mut AppState) {
    if !state.range {
        let ans = lang_text("answer", &state.language, 0);
        error_message(false, &format!("error_default_mode@{}@-@range", ans), true, state);
        return;
    }

    if !limit_check(&state.answer_list, state.max) {
        error_message(false, "error_range_limit", true, state);
        return;
    }

    // Si answer_temp est vide mais qu'il y a une réponse précédente qui est un nombre
    if state.answer_temp.is_empty() {
        if let Some(Answer::Number(n)) = state.answers.last().cloned() {
            state.answers.pop();
            state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
            state.answer_temp = format!("{}-", n);
            return;
        }
    }

    if state.answer_temp.is_empty() {
        error_message(false, "error_sign", true, state);
        return;
    }

    if state.answer_temp.contains('-') {
        error_message(false, "error_sign_already", true, state);
        return;
    }

    // Vérifie que le prochain nombre ne ferait pas doublon
    if state.uniq {
        if let Ok(n) = state.answer_temp.parse::<usize>() {
            if answer_list_contains_number(&state.answer_list, n + 1) {
                error_message(false, "error_sign_duplicate", true, state);
                return;
            }
        }
    }

    state.answer_temp.push('-');
}

/// Gère un séparateur (espace, virgule, etc.)
fn handle_separator(state: &mut AppState) {
    if state.answer_temp.ends_with('-') {
        // Supprime le - final et valide le nombre
        let num_str = state.answer_temp.trim_end_matches('-').to_string();
        if let Ok(n) = num_str.parse::<usize>() {
            state.answers.push(Answer::Number(n));
            state.answer_temp.clear();
            state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
        }
    } else if state.answer_temp.contains('-') {
        // Valide le range
        let temp = state.answer_temp.clone();
        match range_check(&state.proposals, &temp) {
            Ok(()) => {
                let parts: Vec<&str> = temp.splitn(2, '-').collect();
                let min: usize = parts[0].parse().unwrap_or(0);
                let max: usize = parts[1].parse().unwrap_or(0);

                let range_limit = state.answer_list.len() + max - min + 1;
                if state.max == 0 || range_limit <= state.max {
                    state.answers.push(Answer::Range(min, max));
                    state.answer_temp.clear();
                    state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
                }
            }
            Err(_) => {}
        }
    } else {
        // Nombre simple
        let temp = state.answer_temp.clone();
        let code = answer_check(&state.proposals, &state.answer_list, state.uniq, &temp);
        match code {
            AnswerCheckCode::CanGrowAndAvailable | AnswerCheckCode::CantGrowButAvailable => {
                state.answers.push(Answer::Number(temp.parse().unwrap()));
                state.answer_temp.clear();
                state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
            }
            _ => {
                error_message(false, &format!("error_used@{}", temp), true, state);
            }
        }
    }
}

/// Gère la touche Entrée — retourne true si on doit sortir de la boucle
fn handle_enter(state: &mut AppState) -> bool {
    // Traitement de la réponse temporaire
    if !state.answer_temp.is_empty() {
        let temp = state.answer_temp.clone();

        // Supprime le - final si présent
        let temp = temp.trim_end_matches('-').to_string();

        if temp.contains('-') {
            // Range
            if let Ok(()) = range_check(&state.proposals, &temp) {
                let parts: Vec<&str> = temp.splitn(2, '-').collect();
                let min: usize = parts[0].parse().unwrap_or(0);
                let max: usize = parts[1].parse().unwrap_or(0);

                // Ajoute les numéros du range un par un
                for n in min..=max {
                    state.answers.push(Answer::Number(n));
                }
            }
        } else if !temp.is_empty() {
            let code = answer_check(&state.proposals, &state.answer_list, state.uniq, &temp);
            if matches!(code, AnswerCheckCode::CanGrowAndAvailable | AnswerCheckCode::CantGrowButAvailable) {
                state.answers.push(Answer::Number(temp.parse().unwrap()));
            }
        }

        state.answer_temp.clear();
    }

    // Recalcule la liste
    state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);

    // Vérifie le minimum
    if state.min > 0 && state.answer_list.len() < state.min {
        last_text(0, state);
        error_message(false, "error_min", true, state);
        return false;
    }

    // Texte final
    last_text(1, state);

    true
}

/// Gère la touche retour arrière
fn handle_backspace(state: &mut AppState) {
    if !state.answer_temp.is_empty() {
        // Ne supprime pas le - final (comportement bash)
        if state.answer_temp.ends_with('-') {
            // Ne rien faire — le - reste
        } else {
            state.answer_temp.pop();
        }
        // Si vide après suppression, essaie de reprendre la dernière réponse
        if state.answer_temp.is_empty() {
            // Comportement: suppression du dernier chiffre exposé
        }
    } else if !state.answers.is_empty() {
        // Reprend la dernière réponse comme temp
        let last = state.answers.pop().unwrap();
        state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);

        match last {
            Answer::Number(n) => state.answer_temp = n.to_string(),
            Answer::Range(min, max) => state.answer_temp = format!("{}-{}", min, max),
            Answer::Random => {} // ? supprimé
            Answer::All => {
                state.answers.clear();
                state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
            }
        }
    } else {
        state.answers.clear();
        state.answer_temp.clear();
        state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
    }
}

/// Gère les touches d'action (h/a, c/e, v/c, d, l, e/q selon la langue).
/// Retourne `true` si l'utilisateur a demandé à quitter.
fn handle_action_key(c: char, state: &mut AppState, tty: &mut RawTty) -> bool {
    // Vérifie si la touche est valide (parmi les lettres traduites)
    let valid_letters = [state.help_letter, state.effect_letter, state.view_letter,
                         state.debug_letter, state.lang_letter, state.search_letter, state.exit_letter];
    if !valid_letters.contains(&c) {
        error_message(false, &format!("error_key@{}", c), true, state);
        return false;
    }

    // --- Exit ---
    if c == state.exit_letter {
        state.answers.clear();
        state.answer_temp.clear();
        let err_color = state.effects.get("Error").map(|s| s.as_str()).unwrap_or("");
        let exit_text = crate::i18n::lang_text("info_exit_on", &state.language, 0);
        eprint!("\r{}{}{}{}", CLEAR_LINE, state.unset_str,
                err_color, exit_text);
        let _ = std::io::stderr().flush();
        return true;
    }

    // Nettoyage du terminal
    eprint!("\x1b[H\x1b[2J");
    let _ = std::io::stderr().flush();

    if c == state.help_letter {
        // Affiche l'aide dynamique
        display_help(state);
        // Attend une touche
        let _ = tty.read_byte();
        eprint!("\x1b[H\x1b[2J");
    } else if c == state.view_letter && state.column_exists {
        state.columns = !state.columns;
    } else if c == state.debug_letter {
        state.debug = !state.debug;
    } else if c == state.effect_letter {
        state.effect = !state.effect;
        let (effects, unset) = effects_setup(state.effect, &state.define_effects);
        state.effects = effects;
        state.unset_str = unset;
    } else if c == state.lang_letter {
        // Alterne la langue
        state.language = if state.language == "en" { "fr".to_string() } else { "en".to_string() };
        // Met à jour les lettres des actions
        update_action_letters(state);
    } else if c == state.search_letter {
        // Active le mode recherche
        state.search_mode = true;
        state.search_buffer.clear();
    }

    display_texts(state);
    eprintln!();
    last_text(1, state);
    false
}

/// Met à jour les lettres des actions selon la langue
pub fn update_action_letters(state: &mut AppState) {
    // Traduit les lettres selon la langue
    state.help_letter   = lang_text("info_help_letter", &state.language, 0).chars().next().unwrap_or('h');
    state.effect_letter = lang_text("info_effect_letter", &state.language, 0).chars().next().unwrap_or('c');
    state.view_letter   = lang_text("info_view_letter", &state.language, 0).chars().next().unwrap_or('v');
    state.debug_letter  = lang_text("info_debug_letter", &state.language, 0).chars().next().unwrap_or('d');
    state.lang_letter   = lang_text("info_lang_letter", &state.language, 0).chars().next().unwrap_or('l');
    state.search_letter = lang_text("info_search_letter", &state.language, 0).chars().next().unwrap_or('s');
    state.exit_letter   = lang_text("info_exit_letter", &state.language, 0).chars().next().unwrap_or('e');

    // La barre garde l'ordre original pour être cohérent quelle que soit la langue
    // Les lettres sont traduites à l'affichage, pas dans la structure state.bar
}


/// Navigue vers l'entrée précédente dans l'historique (flèche ↑).
fn handle_history_up(state: &mut AppState) {
    if state.history_entries.is_empty() { return; }

    let new_index = match state.history_index {
        None => {
            // Sauvegarde l'état courant avant d'entrer dans l'historique
            state.history_saved_answers = state.answers.clone();
            state.history_entries.len() - 1  // entrée la plus récente
        }
        Some(i) if i > 0 => i - 1,
        Some(_) => return,  // déjà à la plus ancienne entrée
    };

    state.history_index = Some(new_index);
    apply_history_entry(state, new_index);
}

/// Navigue vers l'entrée suivante dans l'historique (flèche ↓).
fn handle_history_down(state: &mut AppState) {
    let current = match state.history_index {
        None => return,
        Some(i) => i,
    };

    if current + 1 < state.history_entries.len() {
        let new_index = current + 1;
        state.history_index = Some(new_index);
        apply_history_entry(state, new_index);
    } else {
        // Retour à la saisie courante
        state.history_index = None;
        state.answers = state.history_saved_answers.clone();
        state.history_saved_answers.clear();
        state.answer_temp.clear();
        state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
    }
}

/// Applique une entrée d'historique comme sélection courante.
fn apply_history_entry(state: &mut AppState, index: usize) {
    let entry = state.history_entries[index].clone();
    let new_answers = answer_read(&entry, "history", &state.proposals, state.uniq, &[]);
    state.answers = new_answers;
    state.answer_temp.clear();
    state.answer_list = answer_numbers(&state.force_answers, &state.answers, &state.proposals);
}
