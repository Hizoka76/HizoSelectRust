/// # file_reader.rs — Lecture de propositions depuis un fichier
///
/// Détection automatique du format selon l'extension :
///   .json → tableau JSON (format produit par --json-output)
///   .csv  → CSV avec entête (format produit par --csv-output)
///   autre → une proposition par ligne (format natif hizoselect)
///
/// Le champ `n` (index) présent dans JSON/CSV est ignoré à la lecture
/// car il est recalculé automatiquement.

/// Lit un fichier et retourne une liste de propositions au format natif hizoselect.
pub fn read_proposals_from_file(path: &str) -> Result<Vec<String>, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("{}: {}", path, e))?;

    let lower = path.to_lowercase();
    let proposals = if lower.ends_with(".json") {
        parse_json_proposals(&content)
    } else if lower.ends_with(".csv") {
        parse_csv_proposals(&content)
    } else {
        parse_txt_proposals(&content)
    };

    Ok(proposals)
}

// ── Format texte (une proposition par ligne) ─────────────────────────────────

fn parse_txt_proposals(content: &str) -> Vec<String> {
    content.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.to_string())
        .collect()
}

// ── Format JSON ───────────────────────────────────────────────────────────────

fn parse_json_proposals(content: &str) -> Vec<String> {
    let mut proposals = Vec::new();
    let mut depth: usize = 0;
    let mut obj_start: Option<usize> = None;

    for (i, ch) in content.char_indices() {
        match ch {
            '{' => {
                if depth == 0 { obj_start = Some(i); }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start {
                        let obj = &content[start..=i];
                        if let Some(prop) = json_obj_to_proposal(obj) {
                            proposals.push(prop);
                        }
                    }
                    obj_start = None;
                }
            }
            _ => {}
        }
    }
    proposals
}

/// Convertit un objet JSON plat en proposition hizoselect.
/// `{"n":1,"t":"Sushis","c":"Japanese"}` → `"%t=Sushis %c=Japanese"`
/// Le champ `n` est ignoré. Seules les clés d'une lettre sont conservées.
fn json_obj_to_proposal(obj: &str) -> Option<String> {
    let inner = obj.trim().trim_start_matches('{').trim_end_matches('}');
    let mut parts: Vec<String> = Vec::new();
    let mut chars = inner.chars().peekable();

    loop {
        // Saute espaces et virgules entre les paires
        while matches!(chars.peek(), Some(&',') | Some(&' ') | Some(&'\n') | Some(&'\r') | Some(&'\t')) {
            chars.next();
        }
        if chars.peek().is_none() { break; }

        // Clé entre guillemets
        if chars.peek() != Some(&'"') { break; }
        chars.next();
        let key: String = chars.by_ref().take_while(|&c| c != '"').collect();

        // Saute le ":"
        while let Some(&c) = chars.peek() {
            chars.next();
            if c == ':' { break; }
        }

        // Valeur
        match chars.peek() {
            Some(&'"') => {
                chars.next();
                let mut value = String::new();
                let mut escaped = false;
                for c in chars.by_ref() {
                    if escaped {
                        let unescaped = match c {
                            '"'  => '"',
                            'n'  => '\n',
                            't'  => '\t',
                            'r'  => '\r',
                            '\\' => '\\',
                            other => { value.push('\\'); other }
                        };
                        value.push(unescaped);
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        break;
                    } else {
                        value.push(c);
                    }
                }
                if key.len() == 1 && key != "n" {
                    parts.push(format!("%{}={}", key, value));
                }
            }
            _ => {
                // Valeur numérique/booléenne : on consomme jusqu'à la prochaine , ou }
                while matches!(chars.peek(), Some(&c) if c != ',' && c != '}') {
                    chars.next();
                }
            }
        }
    }

    if parts.is_empty() { None } else { Some(parts.join(" ")) }
}

// ── Format CSV ────────────────────────────────────────────────────────────────

fn parse_csv_proposals(content: &str) -> Vec<String> {
    let mut lines = content.lines();

    let header = match lines.next() {
        Some(h) => h,
        None => return Vec::new(),
    };

    let keys: Vec<String> = csv_split_line(header)
        .into_iter()
        .map(|k| k.trim().to_string())
        .collect();

    lines
        .filter(|l| !l.trim().is_empty())
        .filter_map(|line| {
            let values = csv_split_line(line);
            let mut parts: Vec<String> = Vec::new();

            for (i, key) in keys.iter().enumerate() {
                if key == "n" || key.len() != 1 { continue; }
                let val = values.get(i).map(|s| s.trim()).unwrap_or("").to_string();
                if !val.is_empty() {
                    parts.push(format!("%{}={}", key, val));
                }
            }

            if parts.is_empty() { None } else { Some(parts.join(" ")) }
        })
        .collect()
}

/// Découpe une ligne CSV en tenant compte des guillemets doubles (RFC 4180).
fn csv_split_line(line: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next(); // guillemet échappé ""
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' => in_quotes = true,
            ',' if !in_quotes => {
                result.push(current.clone());
                current.clear();
            }
            other => current.push(other),
        }
    }
    result.push(current);
    result
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_txt_basic() {
        let input = "Apple\nBanana\n\n# commentaire\nCherry\n";
        assert_eq!(parse_txt_proposals(input), vec!["Apple", "Banana", "Cherry"]);
    }

    #[test]
    fn test_txt_with_fields() {
        let input = "%t=Sushis %c=Japanese\n%t=Pizza %c=Italian\n";
        assert_eq!(parse_txt_proposals(input), vec!["%t=Sushis %c=Japanese", "%t=Pizza %c=Italian"]);
    }

    #[test]
    fn test_json_simple() {
        let input = r#"[{"n":1,"c":"Japanese","t":"Sushis"},{"n":2,"c":"Italian","t":"Pizza"}]"#;
        let result = parse_json_proposals(input);
        assert_eq!(result.len(), 2);
        assert!(result[0].contains("%c=Japanese"));
        assert!(result[0].contains("%t=Sushis"));
        assert!(!result[0].contains("%n="));
    }

    #[test]
    fn test_json_string_only() {
        let input = r#"[{"n":1,"t":"Apple"},{"n":2,"t":"Banana"}]"#;
        let result = parse_json_proposals(input);
        assert_eq!(result, vec!["%t=Apple", "%t=Banana"]);
    }

    #[test]
    fn test_csv_basic() {
        let input = "n,t,c\n1,Sushis,Japanese\n2,Pizza,Italian\n";
        let result = parse_csv_proposals(input);
        assert_eq!(result.len(), 2);
        assert!(result[0].contains("%t=Sushis"));
        assert!(result[0].contains("%c=Japanese"));
        assert!(!result[0].contains("n="));
    }

    #[test]
    fn test_csv_quoted_values() {
        let input = "n,t\n1,\"Hello, world\"\n";
        let result = parse_csv_proposals(input);
        assert_eq!(result, vec!["%t=Hello, world"]);
    }
}
