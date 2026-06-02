/// # display.rs — Affichage et mise en page
///
/// Équivalent des fonctions `DisplayText`, `DisplayProposals`, `ErrorMessage`
/// et autres du bash. Gère :
/// - L'affichage du titre, du texte, et des propositions
/// - La mise en page multi-colonnes (native, sans appel à `column`)
/// - L'écriture sur stderr (pour ne pas polluer stdout avec les réponses)
/// - La gestion des codes ANSI et du comptage de largeur d'affichage
///
/// ## Mise en page multi-colonnes
/// Contrairement au bash qui appelle `column`, on implémente la disposition
/// nativement en Rust :
/// 1. Mesure la largeur de chaque ligne en ignorant les codes ANSI
/// 2. Détermine le nombre de colonnes qui tiennent dans le terminal
/// 3. Calcule la hauteur (nombre de lignes) nécessaire
/// 4. Affiche ligne par ligne, en positionnant les colonnes
///
/// ## Codes ANSI
/// Chaque effet (couleur, gras) envoie une séquence `\x1b[...m` au terminal.
/// Ces séquences ne consomment pas d'espace d'affichage — d'où `visible_width`.
///
/// ## Écriture sur stderr
/// On écrit sur stderr (fd 2) pour que stdout reste dédié à la réponse brute.
/// Permet : `hizoselect item1 item2 | grep <réponse>`

use std::io::Write;
use crate::i18n::{lang_text, format_msg};
use crate::proposal::format_reader;
use crate::types::AppState;

/// Séquence ANSI d'effacement de fin de ligne (jusqu'au bord droit du terminal)
/// Utile pour nettoyer les anciens textes quand on réaffiche sur la même ligne.
pub const CLEAR_LINE: &str = "\x1b[K";

/// Retourne les indices des propositions dont le texte contient `filter` (insensible à la casse).
/// Conserve les indices originaux pour que l'utilisateur puisse sélectionner par numéro.
pub fn filter_proposals(proposals: &[String], filter: &str) -> Vec<usize> {
    if filter.is_empty() {
        return (1..proposals.len()).collect();
    }

    let filter_lc = filter.to_lowercase();
    proposals.iter().enumerate().skip(1)
        .filter(|(_, prop)| prop.to_lowercase().contains(&filter_lc))
        .map(|(i, _)| i)
        .collect()
}

/// Affiche un message d'erreur sur stderr.
/// Équivalent de `ErrorMessage` en bash.
///
/// - `new_line`     : true = affiche avec saut de ligne, false = retour chariot (écrase la ligne)
/// - `key_and_args` : "error_key@arg1@arg2" (même format que le bash)
/// - `add_last_text`: true = ajoute le texte du prompt à la fin
/// - `state`        : état courant
pub fn error_message(new_line: bool, key_and_args: &str, add_last_text: bool, state: &AppState) {
    if !state.debug {
        return;
    }

    let err_color = state.effects.get("Error").map(|s| s.as_str()).unwrap_or("");
    let unset = &state.unset_str;

    let parts: Vec<&str> = key_and_args.split('@').collect();
    let key = parts[0];
    let args: Vec<&str> = parts[1..].to_vec();

    let msg_template = lang_text(key, &state.language, 0);
    let msg = format_msg(&msg_template, &args);

    let name_prefix = if let Some(name) = &state.name {
        format!("{}: ", name)
    } else {
        String::new()
    };

    let last = if add_last_text {
        format!(" {}", build_last_text(state))
    } else {
        String::new()
    };

    if new_line {
        eprintln!("{}{}{}{}{}", err_color, name_prefix, msg, unset, last);
    } else {
        eprint!("\r{}{}{}{}{}{}", CLEAR_LINE, err_color, name_prefix, msg, unset, last);
        let _ = std::io::stderr().flush();
    }
}

/// Construit le texte du prompt (LastText) sans l'afficher.
/// Équivalent partiel de la fonction `LastText` en bash.
pub fn build_last_text(state: &AppState) -> String {
    // En mode search, affiche le buffer de recherche au lieu du prompt normal
    if state.search_mode {
        let prompt_color = state.effects.get("Prompt").map(|s| s.as_str()).unwrap_or("");
        let unset = &state.unset_str;
        let search_label = lang_text("search_prompt", &state.language, 0);
        return format!("{}{}{}{}{}", prompt_color, search_label, state.search_buffer, "▌", unset);
    }

    let ok = state.effects.get("OK").map(|s| s.as_str()).unwrap_or("");
    let maybe = state.effects.get("Maybe").map(|s| s.as_str()).unwrap_or("");
    let last_color = state.effects.get("Last").map(|s| s.as_str()).unwrap_or("");
    let prompt_color = state.effects.get("Prompt").map(|s| s.as_str()).unwrap_or("");
    let err_color = state.effects.get("Error").map(|s| s.as_str()).unwrap_or("");
    let t_color = state.effects.get("t").map(|s| s.as_str()).unwrap_or("");
    let unset = &state.unset_str;

    let prompt = state.prompt_text.as_deref()
        .unwrap_or_else(|| lang_text_ref("prompt_text", &state.language));

    let base = format!("{}{}{}{}{}{}{}", unset, prompt_color, prompt, unset,
                       err_color, state.prompt_text_force, unset);

    // Formate les réponses actuelles
    let answers_str: Vec<String> = state.answers.iter().map(|a| format_answer(a)).collect();

    let has_answers = !answers_str.is_empty();
    let has_temp = !state.answer_temp.is_empty();
    let at_max = state.max > 0 && state.answer_list.len() == state.max;

    // Countdown du timeout si actif
    let countdown = if state.timeout > 0 && state.timeout_remaining > 0 {
        format!(" {}[{}s]{}", prompt_color, state.timeout_remaining, unset)
    } else {
        String::new()
    };

    let result = if has_answers && has_temp {
        format!("{}{}{}{} {}{}{}{}", t_color, base, ok,
                answers_str.join(" "), maybe, state.answer_temp, unset, countdown)
    } else if answers_str.len() == 1 {
        if at_max {
            format!("{}{}{}{}{}{}", t_color, base, last_color, answers_str[0], unset, countdown)
        } else {
            format!("{}{}{}{} {}{}", t_color, base, ok, answers_str[0], unset, countdown)
        }
    } else if has_answers {
        if at_max {
            let all_but_last = answers_str[..answers_str.len()-1].join(" ");
            let last = answers_str.last().unwrap();
            format!("{}{}{}{} {}{}{}{}", t_color, base, ok, all_but_last, last_color, last, unset, countdown)
        } else {
            format!("{}{}{}{} {}{}", t_color, base, ok, answers_str.join(" "), unset, countdown)
        }
    } else if has_temp {
        format!("{}{}{}{}{}{}", t_color, base, maybe, state.answer_temp, unset, countdown)
    } else {
        format!("{}{}{}{}", t_color, base, unset, countdown)
    };

    result
}

/// Helper qui retourne une référence de traduction sans allocations
fn lang_text_ref<'a>(key: &str, lang: &str) -> &'a str {
    // On ne peut pas retourner une référence statique facilement depuis lang_text,
    // donc on utilise une implémentation dédiée pour les clés fréquentes
    match (key, lang) {
        ("prompt_text", "fr") => "Sélection : ",
        _ => "Selection: ",
    }
}

fn format_answer(a: &crate::types::Answer) -> String {
    match a {
        crate::types::Answer::Number(n) => n.to_string(),
        crate::types::Answer::Range(min, max) => format!("{}-{}", min, max),
        crate::types::Answer::Random => "?".to_string(),
        crate::types::Answer::All => "*".to_string(),
    }
}

/// Affiche le texte du prompt.
/// Équivalent de la fonction `LastText` en bash.
/// mode: 1 = \r (écrase), 2 = affiche depuis le début
pub fn last_text(mode: u8, state: &AppState) {
    let text = build_last_text(state);
    match mode {
        1 => {
            eprint!("\r{}{}", CLEAR_LINE, text);
            let _ = std::io::stderr().flush();
        }
        2 => {
            eprint!("{}", text);
            let _ = std::io::stderr().flush();
        }
        _ => {}
    }
}

/// Affiche le titre, les propositions et la barre d'actions.
/// Équivalent de `DisplayTexts` en bash.
pub fn display_texts(state: &AppState) {
    let title_color = state.effects.get("Title").map(|s| s.as_str()).unwrap_or("");
    let ok_color = state.effects.get("OK").map(|s| s.as_str()).unwrap_or("");
    let unset = &state.unset_str;

    // Titre
    if let Some(title) = &state.title {
        eprint!("{}{}{}", title_color, title, unset);
    }

    // Min/Max
    let has_min = state.min > 0;
    let has_max = state.max > 0;

    if has_min && has_max {
        if state.min == state.max {
            let msg = lang_text("title_min_max_equal", &state.language, state.max);
            eprintln!(" ({}{}{}{}", ok_color, msg, unset, ")");
        } else {
            let min_s = lang_text("title_min", &state.language, state.min);
            let max_s = lang_text("title_max", &state.language, state.max);
            eprintln!(" ({}{} / {}{}{}", ok_color, min_s, max_s, unset, ")");
        }
    } else if has_max {
        let msg = lang_text("title_max", &state.language, state.max);
        eprintln!(" ({}{}{}{}", ok_color, msg, unset, ")");
    } else if has_min {
        let msg = lang_text("title_min", &state.language, state.min);
        eprintln!(" ({}{}{}{}", ok_color, msg, unset, ")");
    } else {
        eprintln!();
    }

    // Texte explicatif
    if let Some(text) = &state.text {
        eprintln!("{}", text);
    }

    // Propositions
    let count = state.proposal_count();

    // Filtre actif si : en mode search OU buffer non vide (après avoir quitté mode search avec Enter)
    if !state.search_buffer.is_empty() {
        let filtered_indices = filter_proposals(&state.proposals, &state.search_buffer);

        if filtered_indices.is_empty() {
            let no_results = lang_text("search_no_results", &state.language, 0);
            eprintln!("{}{}{}", title_color, no_results, unset);
            eprintln!("{}", state.search_buffer);
        } else if state.columns && state.column_exists {
            display_proposals_columns_filtered(state, count, &filtered_indices);
        } else {
            display_proposals_lines_filtered(state, count, &filtered_indices);
        }
    } else {
        if state.columns && state.column_exists {
            display_proposals_columns(state, count);
        } else {
            display_proposals_lines(state, count);
        }
    }

    // Barre d'actions
    display_action_bar(state);
}

fn display_proposals_lines(state: &AppState, count: usize) {
    for i in 1..=count {
        if i < state.proposals.len() && !state.proposals[i].is_empty() {
            let line = format_reader(
                &state.proposals[i],
                &state.input_text,
                i,
                count,
                &state.effects,
                &state.unset_str,
                true,
            );
            eprintln!("{}{}{}", state.unset_str, line, state.unset_str);
        }
    }
}

fn display_proposals_lines_filtered(state: &AppState, count: usize, filtered_indices: &[usize]) {
    for &i in filtered_indices {
        if i < state.proposals.len() && !state.proposals[i].is_empty() {
            let line = format_reader(
                &state.proposals[i],
                &state.input_text,
                i,
                count,
                &state.effects,
                &state.unset_str,
                true,
            );
            eprintln!("{}{}{}", state.unset_str, line, state.unset_str);
        }
    }
}

fn display_proposals_columns_filtered(state: &AppState, count: usize, filtered_indices: &[usize]) {
    // Version filtrée de display_proposals_columns
    // Pour l'instant, utilise display_proposals_lines_filtered (simplement)
    // Une implémentation multi-colonnes complète pour le filtre pourrait être ajoutée plus tard
    display_proposals_lines_filtered(state, count, filtered_indices);
}

/// Retourne la largeur visible d'une chaîne en ignorant les séquences ANSI.
fn visible_width(s: &str) -> usize {
    let mut width = 0usize;
    let mut in_escape = false;
    for ch in s.chars() {
        if in_escape {
            if ch == 'm' { in_escape = false; }
        } else if ch == '\x1b' {
            in_escape = true;
        } else {
            width += 1;
        }
    }
    width
}

/// Détecte la largeur du terminal via ioctl sur stderr.
fn terminal_width() -> usize {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::ioctl(2, libc::TIOCGWINSZ, &mut ws) };
    if r == 0 && ws.ws_col > 0 { ws.ws_col as usize } else { 80 }
}

/// Mise en colonnes ANSI-aware — remplace l'appel externe à `column -x`.
/// Remplit les lignes d'abord (row-major), comme `column -x`.
fn display_proposals_columns(state: &AppState, count: usize) {
    // Construit les lignes colorées
    let mut items: Vec<String> = Vec::new();
    for i in 1..=count {
        if i < state.proposals.len() && !state.proposals[i].is_empty() {
            let line = format_reader(
                &state.proposals[i],
                &state.input_text,
                i,
                count,
                &state.effects,
                &state.unset_str,
                true,
            );
            items.push(format!("{}{}{}", state.unset_str, line, state.unset_str));
        }
    }

    let n = items.len();
    if n == 0 { return; }

    // Largeur visible de chaque item
    let widths: Vec<usize> = items.iter().map(|s| visible_width(s)).collect();

    let term_w = terminal_width();
    let sep = 2usize; // espace minimum entre colonnes

    // Détermine le nombre de colonnes optimal (row-major, comme column -x)
    let num_cols = (1..=n).rev().find(|&nc| {
        let nrows = (n + nc - 1) / nc;
        // Largeur max de chaque colonne
        let col_ws: Vec<usize> = (0..nc).map(|c| {
            (0..nrows)
                .map(|r| {
                    let idx = r * nc + c;
                    if idx < n { widths[idx] } else { 0 }
                })
                .max()
                .unwrap_or(0)
        }).collect();
        let total = col_ws.iter().sum::<usize>() + (nc - 1) * sep;
        total <= term_w
    }).unwrap_or(1);

    let nrows = (n + num_cols - 1) / num_cols;

    // Largeur max définitive par colonne
    let col_widths: Vec<usize> = (0..num_cols).map(|c| {
        (0..nrows)
            .map(|r| { let idx = r * num_cols + c; if idx < n { widths[idx] } else { 0 } })
            .max()
            .unwrap_or(0)
    }).collect();

    // Affichage ligne par ligne
    for row in 0..nrows {
        for col in 0..num_cols {
            let idx = row * num_cols + col;
            if idx >= n { break; }

            eprint!("{}", items[idx]);

            // Padding jusqu'à la prochaine colonne (sauf dernière colonne)
            if col < num_cols - 1 {
                let pad = col_widths[col].saturating_sub(widths[idx]) + sep;
                eprint!("{}", " ".repeat(pad));
            }
        }
        eprintln!();
    }
}

/// Affiche la barre d'actions en bas
fn display_action_bar(state: &AppState) {
    if state.bar.is_empty() {
        return;
    }

    let act_key = state.effects.get("ActKey").map(|s| s.as_str()).unwrap_or("");
    let act_name = state.effects.get("ActName").map(|s| s.as_str()).unwrap_or("");
    let unset = &state.unset_str;
    let lang = &state.language;

    let mut actions = Vec::new();

    // Itère sur original_bar pour garder l'ordre constant quelle que soit la langue
    for orig_ch in state.original_bar.chars() {
        let (display_letter, text) = match orig_ch {
            'h' => (state.help_letter, lang_text("info_help_on", lang, 0)),
            'c' => (state.effect_letter, {
                if state.effects.contains_key("Exists") {
                    lang_text("info_effect_off", lang, 0)
                } else {
                    lang_text("info_effect_on", lang, 0)
                }
            }),
            'v' => {
                if !state.column_exists { continue; }
                (state.view_letter, {
                    if state.columns {
                        lang_text("info_view_off", lang, 0)
                    } else {
                        lang_text("info_view_on", lang, 0)
                    }
                })
            }
            'd' => (state.debug_letter, {
                if state.debug {
                    lang_text("info_debug_off", lang, 0)
                } else {
                    lang_text("info_debug_on", lang, 0)
                }
            }),
            'l' => (state.lang_letter, {
                if lang == "en" {
                    lang_text("info_lang_on", lang, 0)
                } else {
                    lang_text("info_lang_off", lang, 0)
                }
            }),
            's' => (state.search_letter, lang_text("info_search_on", lang, 0)),
            'e' => (state.exit_letter, lang_text("info_exit_on", lang, 0)),
            _ => continue,
        };

        actions.push(format!("{}[{}{}{}] {}{}{}", unset, act_key, display_letter, unset, act_name, text, unset));
    }

    // Supprime le dernier " - " ajouté automatiquement
    let bar_line = actions.join(" - ");
    eprintln!("\n{}", bar_line);
}

/// Affiche l'aide dynamique (touche h/H)
pub fn display_help(state: &AppState) {
    let err_color = state.effects.get("Error").map(|s| s.as_str()).unwrap_or("");
    let n_color = state.effects.get("n").map(|s| s.as_str()).unwrap_or("");
    let t_color = state.effects.get("t").map(|s| s.as_str()).unwrap_or("");
    let ok_color = state.effects.get("OK").map(|s| s.as_str()).unwrap_or("");
    let unset = &state.unset_str;
    let lang = &state.language;

    eprintln!("{}{}{}", err_color, lang_text("help1", lang, 0), unset);

    if state.min > 0 || state.max > 0 {
        eprintln!("\n{}", lang_text("help2", lang, 0));
        if state.min > 0 {
            let msg = lang_text("title_min", lang, state.min);
            eprintln!(" - {}{}{}", t_color, format_msg(&msg, &[&state.min.to_string()]), unset);
        }
        if state.max > 0 {
            let msg = lang_text("title_max", lang, state.max);
            eprintln!(" - {}{}{}", t_color, format_msg(&msg, &[&state.max.to_string()]), unset);
        }
    }

    eprintln!("\n{}", lang_text("help3", lang, 0));

    if state.uniq {
        eprintln!(" - {}{}{}", t_color, lang_text("help10", lang, 0), unset);
    } else {
        eprintln!(" - {}{}{}", t_color, lang_text("help9", lang, 0), unset);
    }

    eprintln!(" - [{}0-9{}] : {}{}{}", n_color, unset, t_color, lang_text("help4", lang, 0), unset);

    if state.random {
        eprintln!(" - [{}?{}] : {}{}{}", n_color, unset, t_color, lang_text("help5", lang, 0), unset);
    }
    if state.range {
        eprintln!(" - [{}x-y{}] : {}{}{}", n_color, unset, t_color, lang_text("help6", lang, 0), unset);
    }
    if state.all {
        eprintln!(" - [{}*{}] : {}{}{}", n_color, unset, t_color, lang_text("help7", lang, 0), unset);
    }

    if let Some(info) = &state.info {
        eprintln!("\n{}", lang_text("help11", lang, 0));
        eprintln!("{}", info);
    }

    eprintln!("\n{}", lang_text("help8", lang, 0));
}

/// Affiche l'aide --help
pub fn display_arg_help(state: &AppState) {
    let ok_color = state.effects.get("OK").map(|s| s.as_str()).unwrap_or("");
    let n_color = state.effects.get("n").map(|s| s.as_str()).unwrap_or("");
    let err_color = state.effects.get("Error").map(|s| s.as_str()).unwrap_or("");
    let t_color = state.effects.get("t").map(|s| s.as_str()).unwrap_or("");
    let maybe = state.effects.get("Maybe").map(|s| s.as_str()).unwrap_or("");
    let unset = &state.unset_str;
    let lang = &state.language;
    let start = format!("\t{}", err_color);

    let items = lang_text("arg_help23", lang, 0);
    let int_t  = lang_text("arg_help24", lang, 0);
    let text_t = lang_text("arg_help25", lang, 0);
    let file_t = lang_text("arg_help33", lang, 0);

    eprintln!("{}{}{}", ok_color, lang_text("arg_help30", lang, 0), unset);
    eprintln!("---------------------------------------\n");
    eprintln!("{}{}{}", n_color, lang_text("arg_help1", lang, 0), unset);
    eprintln!("{}-A, --actions{}  c d v{}\t\t\t\t{}", start, t_color, unset, lang_text("arg_help3", lang, 0));
    eprintln!("{}-b, --bar{}  h c v d l e\t\t\t\t{}", start, unset, lang_text("arg_help26", lang, 0));
    eprintln!("{}-c, --config{}  {}{}\t\t\t\t{}", start, t_color, file_t, unset, lang_text("arg_help34", lang, 0));
    eprintln!("{}-C, --clear{}\t\t\t\t\t{}", start, unset, lang_text("arg_help32", lang, 0));
    eprintln!("{}-d, --default{}  {}{}\t\t\t{}", start, t_color, items, unset, lang_text("arg_help5", lang, 0));
    eprintln!("{}-D, --delimiter{}  {}{}\t\t\t\t{}", start, t_color, text_t, unset, lang_text("arg_help28", lang, 0));
    eprintln!("{}-e, --effects{}\t\t\t\t\t{}", start, unset, lang_text("arg_help2", lang, 0));
    eprintln!("\t\t{}  %[a-Z] %(ActKey|ActName|Error|Prompt|Title){}", t_color, unset);
    eprintln!("{}-E, --examples{}\t\t\t\t\t{}", start, unset, lang_text("arg_help6", lang, 0));
    eprintln!("{}-f, --force{}  {}{}\t\t\t{}", start, t_color, items, unset, lang_text("arg_help8", lang, 0));
    eprintln!("{}-h, -?, --help{}\t\t\t\t\t{}", start, unset, lang_text("arg_help7", lang, 0));
    eprintln!("{}-i, --input{}  format{}\t\t\t\t{}", start, t_color, unset, lang_text("arg_help9", lang, 0));
    eprintln!("{}--id, --input-delimiter{}  format{}\t\t\t{}", start, t_color, unset, lang_text("arg_help35", lang, 0));
    eprintln!("{}-I, --info{}  {}{}\t\t\t\t{}", start, t_color, text_t, unset, lang_text("arg_help29", lang, 0));
    eprintln!("{}-m, --min{}  {}{}\t\t\t\t{}", start, t_color, int_t, unset, lang_text("arg_help11", lang, 0));
    eprintln!("{}-M, --max{}  {}{}\t\t\t\t{}", start, t_color, int_t, unset, lang_text("arg_help10", lang, 0));
    eprintln!("{}-n, --name{}\t\t\t\t\t{}", start, unset, lang_text("arg_help31", lang, 0));
    eprintln!("{}-o, --output{}  format{}\t\t\t\t{}", start, t_color, unset, lang_text("arg_help16", lang, 0));
    eprintln!("{}-p, --prompt{}  {}{}\t\t\t\t{}", start, t_color, text_t, unset, lang_text("arg_help17", lang, 0));
    eprintln!("{}-P, --proposals{}  [0-3]{}\t\t\t\t{}", start, t_color, unset, lang_text("arg_help27", lang, 0));
    eprintln!("{}-s, --several, --multi{}\t\t\t\t{}", start, unset, lang_text("arg_help12", lang, 0));
    eprintln!("{}-S, --symbols{}  a r R{}\t\t\t\t{}", start, t_color, unset, lang_text("arg_help13", lang, 0));
    eprintln!("{}--search{}            \t\t\t\t{}", start, unset, lang_text("arg_help36", lang, 0));
    eprintln!("{}--read-file{}  {}{}\t\t\t\t{}", start, t_color, lang_text("arg_help39", lang, 0), unset, lang_text("arg_help37", lang, 0));
    eprintln!("{}--timeout{}  {}{}\t\t\t\t{}", start, t_color, int_t, unset, lang_text("arg_help41", lang, 0));
    eprintln!("{}--no-colors{}\t\t\t\t\t{}", start, unset, lang_text("arg_help42", lang, 0));
    eprintln!("{}--history{}  [{}{}]\t\t\t\t{}", start, t_color, lang_text("arg_help39", lang, 0), unset, lang_text("arg_help43", lang, 0));
    eprintln!("{}--json-output{}       \t\t\t\t{}", start, unset, lang_text("arg_help40", lang, 0));
    eprintln!("{}--csv-output{}        \t\t\t\t{}", start, unset, lang_text("arg_help38", lang, 0));
    eprintln!("{}--sort{}  %[a-Z]{}\t\t\t\t\t{}", start, t_color, unset, lang_text("arg_help15", lang, 0));
    eprintln!("{}-t, --text{}  {}{}\t\t\t\t{}", start, t_color, text_t, unset, lang_text("arg_help14", lang, 0));
    eprintln!("{}-T, --title{}  {}\t\t\t\t{}", start, t_color, text_t, lang_text("arg_help18", lang, 0));
    eprintln!("{}-u, --uniq-item{}  %[a-Z]\t\t\t\t{}", start, t_color, lang_text("arg_help19", lang, 0));
    eprintln!("{}-v, --version{}\t\t\t\t\t{}", start, unset, lang_text("arg_help20", lang, 0));
    eprintln!();
    eprintln!("{}{}{}", n_color, lang_text("arg_help21", lang, 0), unset);
    eprintln!("\t{}hizoselect{}  --examples", maybe, err_color);
    eprintln!();
    eprintln!("{}{}{}", n_color, lang_text("arg_help22", lang, 0), unset);
    eprintln!("\tman {}hizoselect{}\n", maybe, unset);
}
