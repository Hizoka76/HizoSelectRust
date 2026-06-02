/// # history.rs — Historique des sélections
///
/// Stocke les sélections précédentes dans un fichier texte (une entrée par ligne).
/// Format d'une entrée : "1 2 5", "3-7", "*", "?" — la représentation textuelle
/// des réponses, identique à ce que l'utilisateur aurait tapé.
///
/// Fichier par défaut : ~/.hizoselect_history
/// Fichier personnalisé : --history /chemin/vers/fichier

use crate::types::{Answer, AppState};

/// Retourne le chemin du fichier d'historique par défaut.
pub fn default_history_path() -> Option<String> {
    std::env::var("HOME").ok().map(|h| format!("{}/.hizoselect_history", h))
}

/// Charge le fichier d'historique et retourne les entrées (plus récent en dernier).
pub fn load_history(path: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Ajoute une entrée à la fin du fichier d'historique.
/// Dédoublonne : si l'entrée existe déjà, la déplace en fin.
pub fn save_entry(path: &str, entry: &str) {
    if entry.is_empty() { return; }

    let mut entries = load_history(path);

    // Supprime l'entrée si elle existe déjà (déduplication)
    entries.retain(|e| e != entry);
    entries.push(entry.to_string());

    let content = entries.join("\n") + "\n";
    let _ = std::fs::write(path, content);
}

/// Reconstruit la chaîne d'entrée depuis la liste des réponses utilisateur.
/// Exclut les force_answers pour ne garder que les réponses saisies.
pub fn answers_to_history_string(state: &AppState) -> String {
    state.answers.iter().map(|a| match a {
        Answer::Number(n) => n.to_string(),
        Answer::Range(min, max) => format!("{}-{}", min, max),
        Answer::Random => "?".to_string(),
        Answer::All => "*".to_string(),
    }).collect::<Vec<_>>().join(" ")
}
