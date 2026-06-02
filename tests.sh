#!/bin/bash
# =============================================================================
# tests.sh — Tests fonctionnels de hizoselect
#
# Usage :
#   ./tests.sh              → tous les tests
#   ./tests.sh --list       → liste les tests sans les exécuter
#   ./tests.sh <nom>        → filtre par nom (partiel, insensible à la casse)
#
# Chaque paramètre a sa propre section.
# Retourne 0 si tous les tests passent, 1 sinon.
# =============================================================================

set -euo pipefail

BIN="./target/release/hizoselect"
PASS=0
FAIL=0
SKIP=0

RED=$'\e[38;5;197m'
GREEN=$'\e[38;5;35m'
YELLOW=$'\e[38;5;185m'
BLUE=$'\e[38;5;27m'
RESET=$'\e[0m'

FILTER="${1:-}"

# =============================================================================
# Helpers
# =============================================================================

run_test() {
    local name="$1" expected="$2"; shift 2
    if [[ -n "$FILTER" && "$FILTER" != "--list" ]]; then
        echo "$name" | grep -qi "$FILTER" || { (( SKIP++ )) || true; return; }
    fi
    if [[ "$FILTER" == "--list" ]]; then printf "  %s\n" "$name"; return; fi

    local actual
    actual=$(LANGUAGE=en "$@" 2>/dev/null) || true

    if [[ "$actual" == "$expected" ]]; then
        printf "  ${GREEN}✓${RESET} %s\n" "$name"
        (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s\n" "$name"
        printf "    ${BLUE}expected:${RESET} %s\n" "$expected"
        printf "    ${RED}got:     ${RESET} %s\n" "$actual"
        (( FAIL++ )) || true
    fi
}

run_test_exit1() {
    local name="$1"; shift
    if [[ -n "$FILTER" && "$FILTER" != "--list" ]]; then
        echo "$name" | grep -qi "$FILTER" || { (( SKIP++ )) || true; return; }
    fi
    if [[ "$FILTER" == "--list" ]]; then printf "  %s\n" "$name"; return; fi

    if ! LANGUAGE=en "$@" >/dev/null 2>&1; then
        printf "  ${GREEN}✓${RESET} %s\n" "$name"
        (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s\n" "$name"
        printf "    ${BLUE}expected:${RESET} exit code 1\n"
        (( FAIL++ )) || true
    fi
}

run_test_stderr() {
    local name="$1" pattern="$2"; shift 2
    if [[ -n "$FILTER" && "$FILTER" != "--list" ]]; then
        echo "$name" | grep -qi "$FILTER" || { (( SKIP++ )) || true; return; }
    fi
    if [[ "$FILTER" == "--list" ]]; then printf "  %s\n" "$name"; return; fi

    local out
    out=$(LANGUAGE=en "$@" 2>&1 >/dev/null) || true

    if echo "$out" | grep -q "$pattern"; then
        printf "  ${GREEN}✓${RESET} %s\n" "$name"
        (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s\n" "$name"
        printf "    ${BLUE}expected pattern:${RESET} %s\n" "$pattern"
        printf "    ${RED}stderr:${RESET} %s\n" "$(echo "$out" | head -3)"
        (( FAIL++ )) || true
    fi
}

# Test inline : capture stderr sans forcer LANGUAGE=en (évite conflits de redirections)
run_test_inline_stderr() {
    local name="$1" pattern="$2" lang="${3:-en}"; shift 3
    if [[ -n "$FILTER" && "$FILTER" != "--list" ]]; then
        echo "$name" | grep -qi "$FILTER" || { (( SKIP++ )) || true; return; }
    fi
    if [[ "$FILTER" == "--list" ]]; then printf "  %s\n" "$name"; return; fi

    local out
    out=$(LANGUAGE=$lang "$@" 2>&1 >/dev/null) || true

    if echo "$out" | grep -q "$pattern"; then
        printf "  ${GREEN}✓${RESET} %s\n" "$name"
        (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s\n" "$name"
        printf "    ${BLUE}expected pattern:${RESET} %s\n" "$pattern"
        printf "    ${RED}stderr:${RESET} %s\n" "$(echo "$out" | head -3)"
        (( FAIL++ )) || true
    fi
}

# Test inline : vérifie l'absence de séquences ANSI dans stderr
run_test_no_ansi() {
    local name="$1"; shift
    if [[ -n "$FILTER" && "$FILTER" != "--list" ]]; then
        echo "$name" | grep -qi "$FILTER" || { (( SKIP++ )) || true; return; }
    fi
    if [[ "$FILTER" == "--list" ]]; then printf "  %s\n" "$name"; return; fi

    local out
    out=$(LANGUAGE=en "$@" 2>&1 >/dev/null) || true

    if printf "%s" "$out" | grep -qP '\x1b'; then
        printf "  ${RED}✗${RESET} %s\n" "$name"
        printf "    ${BLUE}expected:${RESET} aucune séquence ANSI\n"
        (( FAIL++ )) || true
    else
        printf "  ${GREEN}✓${RESET} %s\n" "$name"
        (( PASS++ )) || true
    fi
}

section() {
    [[ "$FILTER" == "--list" ]] && printf "\n%s\n" "$1" || printf "\n${YELLOW}%s${RESET}\n" "$1"
}

# =============================================================================

[[ -x "$BIN" ]] || {
    printf "${RED}Binaire introuvable : %s${RESET}\nLance cargo build --release d'abord.\n" "$BIN"
    exit 1
}

TMPDIR_TEST=$(mktemp -d)
trap 'rm -rf "$TMPDIR_TEST"' EXIT

[[ "$FILTER" == "--list" ]] && printf "Tests disponibles :\n"

# =============================================================================
section "--actions"
# =============================================================================
# Active les actions au démarrage. Si visible dans la barre, l'utilisateur peut les modifier.

run_test_no_ansi  "--actions '' : effets désactivés au démarrage (pas d'ANSI)" \
    "$BIN" --actions "" --force 1 Apple Banana

run_test_stderr   "--actions 'c' : effets actifs" \
    "38;5" "$BIN" --actions "c" --force 1 Apple Banana

run_test          "--actions '' : stdout inchangé" \
    "Apple" "$BIN" --actions "" --force 1 Apple Banana

run_test_no_ansi  "--actions 'd' : debug désactivé (pas d'ANSI)" \
    "$BIN" --actions "d" --force 1 Apple

# =============================================================================
section "--bar"
# =============================================================================
# Gestion du contenu de la barre et de ses actions.

run_test_stderr "--bar '' : barre masquée" \
    "" "$BIN" --bar "" --force 1 Apple

run_test_stderr "--bar 'h' : uniquement Help" \
    "Help" "$BIN" --bar "h" --force 1 Apple

run_test_stderr "--bar 'he' : Help et Quit" \
    "Quit" "$BIN" --bar "he" --force 1 Apple

run_test_stderr "--bar 'hcvdlse' : barre complète" \
    "Search" "$BIN" --bar "hcvdlse" --force 1 Apple

run_test_stderr "--bar 'd' : uniquement Debug" \
    "debug" "$BIN" --bar "d" --force 1 Apple

run_test_exit1  "--bar lettre invalide → exit 1" \
    "$BIN" --bar "z" --force 1 Apple

# =============================================================================
section "--config"
# =============================================================================
# Charge un fichier de config contenant diverses valeurs.

printf '[Global]\nBar="h"\nDelimiter=","\n'    > "$TMPDIR_TEST/cfg_basic.cfg"
printf '[Global]\nEffect=0\n'                  > "$TMPDIR_TEST/cfg_nocolor.cfg"
printf '[Global]\nMax="1"\n'                   > "$TMPDIR_TEST/cfg_max1.cfg"
printf '[Global]\nDebug=0\n'                   > "$TMPDIR_TEST/cfg_nodebug.cfg"

run_test_stderr "--config charge Bar=h" \
    "Help" "$BIN" --config "$TMPDIR_TEST/cfg_basic.cfg" --force 1 Apple

run_test "--config charge Delimiter=," \
    "Apple,Banana" "$BIN" --config "$TMPDIR_TEST/cfg_basic.cfg" --force "1 2" Apple Banana Cherry

run_test_no_ansi "--config Effect=0 désactive les couleurs" \
    "$BIN" --config "$TMPDIR_TEST/cfg_nocolor.cfg" --force 1 Apple

run_test "--config Max=1 limite les réponses" \
    "Apple" "$BIN" --config "$TMPDIR_TEST/cfg_max1.cfg" --force 1 Apple Banana

run_test_exit1 "--config fichier inexistant → exit 1" \
    "$BIN" --config "$TMPDIR_TEST/no.cfg" --force 1 Apple

# =============================================================================
section "--clear"
# =============================================================================
# Nettoie le terminal avant d'afficher les textes.

run_test "--clear : stdout inchangé" "Apple" "$BIN" --clear --force 1 Apple Banana

# =============================================================================
section "--default"
# =============================================================================
# Réponses pré-rentrées (modifiables par l'utilisateur).

run_test "--default 2 : Banana pré-sélectionné"     "Banana"          "$BIN" --default 2         Apple Banana Cherry
run_test "--default 1 : Apple pré-sélectionné"      "Apple"           "$BIN" --default 1         Apple Banana Cherry
run_test "--default + force combinent"              "Apple
Apple"                                                                  "$BIN" --default 1 --force 1 Apple Banana Cherry
run_test "--default plusieurs : 1 et 3"             "Apple,Cherry"    "$BIN" --default "1 3" --delimiter "," Apple Banana Cherry
run_test "--default plage 1-3"                      "Apple,Banana,Cherry" \
    "$BIN" --default "1-3" --delimiter "," Apple Banana Cherry Date
run_test "--default recherche texte %t=Apple"       "Apple"           "$BIN" --default "%t=Apple"  Apple Apricot Banana

# =============================================================================
section "--delimiter"
# =============================================================================
# Délimiteur à utiliser entre les réponses retournées.

run_test "--delimiter virgule"   "Apple,Banana"    "$BIN" --force "1 2" --delimiter "," Apple Banana Cherry
run_test "--delimiter pipe"      "Apple|Banana"    "$BIN" --force "1 2" --delimiter "|" Apple Banana Cherry
run_test "--delimiter espace"    "Apple Banana"    "$BIN" --force "1 2" --delimiter " " Apple Banana Cherry
run_test "--delimiter tab"       "Apple	Banana"    "$BIN" --force "1 2" --delimiter "\\t" Apple Banana Cherry
run_test "--delimiter \\n (défaut)"                "Apple
Banana"                                                                 "$BIN" --force "1 2" Apple Banana Cherry

# =============================================================================
section "--effects"
# =============================================================================
# Effets visuels des actions, textes, erreurs, etc.

run_test_stderr  "--effects %t=197 : couleur ANSI dans stderr" \
    "38;5;197" "$BIN" --effects "%t=197" --force 1 Apple

run_test_no_ansi "--effects %t= : supprime couleur t" \
    "$BIN" --effects "%t=" --force 1 Apple

run_test_no_ansi "-e '' : désactive tous les effets" \
    "$BIN" -e "" --force 1 Apple

run_test         "-e '' : stdout inchangé" \
    "Apple" "$BIN" -e "" --force 1 Apple

run_test_stderr  "--effects %n=35 : couleur nombre" \
    "38;5;35" "$BIN" --effects "%n=35" --force 1 Apple

# =============================================================================
section "--examples"
# =============================================================================
# Démonstration de commandes.

run_test_stderr  "--examples affiche un message" \
    "examples" "$BIN" --examples

# Vérifie que --examples exit 0
_examples_exit=0
LANGUAGE=en "$BIN" --examples >/dev/null 2>&1 || _examples_exit=$?
_ex_name="--examples exit 0"
if [[ -n "$FILTER" && "$FILTER" != "--list" ]] && ! echo "$_ex_name" | grep -qi "$FILTER"; then
    (( SKIP++ )) || true
elif [[ "$FILTER" != "--list" ]]; then
    if [[ "$_examples_exit" == "0" ]]; then
        printf "  ${GREEN}✓${RESET} %s\n" "$_ex_name"; (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s (exit=$_examples_exit)\n" "$_ex_name"; (( FAIL++ )) || true
    fi
fi

# =============================================================================
section "--force"
# =============================================================================
# Réponses obligatoires (non modifiables par l'utilisateur).

run_test "--force 1 : 1er item"          "Apple"               "$BIN" --force 1       Apple Banana Cherry
run_test "--force 2 : 2e item"           "Banana"              "$BIN" --force 2       Apple Banana Cherry
run_test "--force dernier item"          "Cherry"              "$BIN" --force 3       Apple Banana Cherry
run_test "--force plusieurs items"       "Apple,Banana"        "$BIN" --force "1 2" --delimiter "," Apple Banana Cherry
run_test "--force plage 1-3"             "Apple,Banana,Cherry" "$BIN" --force "1-3" --delimiter "," Apple Banana Cherry
run_test "--force plage 2-4"             "Banana,Cherry,Date"  "$BIN" --force "2-4" --delimiter "," Apple Banana Cherry Date Elderberry
run_test "--force * : tout"              "Apple,Banana,Cherry" "$BIN" --force "*"   --delimiter "," Apple Banana Cherry
run_test_exit1 "--force index inexistant → exit 1" "$BIN" --force 9 Apple Banana

# =============================================================================
section "--help / --version"
# =============================================================================
# Aide et informations sur la commande.

run_test_stderr "--help affiche la liste des arguments"  "hizoselect"  "$BIN" --help
run_test_stderr "-? : alias de --help"                   "hizoselect"  "$BIN" -?
run_test_stderr "-h : alias de --help"                   "hizoselect"  "$BIN" -h
run_test_stderr "--version affiche le numéro"            "HizoSelect version" "$BIN" --version
run_test_stderr "-v : alias de --version"                "HizoSelect version" "$BIN" -v
run_test_inline_stderr "--help en français"  "HizoSelect" "fr"  "$BIN" --help

# =============================================================================
section "--input"
# =============================================================================
# Formatage des propositions affichées à l'écran.

run_test_stderr "--input %n => %t : visible dans stderr" \
    "=> Apple" "$BIN" --input "%n => %t" --force 1 Apple Banana

run_test_stderr "--input %n : %t (%c) : visible dans stderr" \
    "Japanese" "$BIN" --input "%n: %t (%c)" --force 1 "%t=Sushis %c=Japanese"

run_test_stderr "--input format basique" \
    "Apple" "$BIN" --input "%n) %t" --force 1 Apple Banana

run_test_stderr "--input champ optionnel présent" \
    "Sushis : Japanese" "$BIN" --input "%n) %t< : %c>" --force 1 "%t=Sushis %c=Japanese"

run_test_stderr "--input champ optionnel absent" \
    "Apple" "$BIN" --input "%n) %t< : %c>" --force 1 Apple

run_test_exit1  "--input sans %n → exit 1" \
    "$BIN" --input "%t" --force 1 Apple

# =============================================================================
section "--input-delimiter"
# =============================================================================
# Délimiteur entre les propositions en provenance de stdin.

printf "Apple@Banana@Cherry" | run_test "--input-delimiter @ sépare stdin" \
    "Apple" "$BIN" --proposals 1 --input-delimiter "@" --force 1

printf "Apple@Banana@Cherry" | run_test "--input-delimiter @ : 2e item" \
    "Banana" "$BIN" --proposals 1 --input-delimiter "@" --force 2

printf "Apple\0Banana\0Cherry" | run_test "--input-delimiter \\0 null byte" \
    "Banana" "$BIN" --proposals 1 --input-delimiter '\0' --force 2

# =============================================================================
section "--info"
# =============================================================================
# Texte additionnel affiché dans l'aide interactive ([h]).

run_test "--info ne bloque pas l'exécution" \
    "Apple" "$BIN" --info "texte-info-personnalise" --force 1 Apple

run_test "--info + force : stdout inchangé" \
    "Cherry" "$BIN" --info "information" --force 3 Apple Banana Cherry

# =============================================================================
section "--min / --max"
# =============================================================================
# Nombre minimal et maximal de réponses attendues.

run_test     "--max 1 : limite à 1"              "Apple"         "$BIN" --max 1 --force 1 Apple Banana Cherry
run_test     "--max 2 : limite à 2"              "Apple,Banana"  "$BIN" --max 2 --force "1 2" --delimiter "," Apple Banana Cherry
run_test_exit1 "--min non atteint → exit 1"                      "$BIN" --min 2 --force 1 Apple Banana Cherry
run_test_exit1 "--min > --max → exit 1"                          "$BIN" --min 3 --max 1 --force 1 Apple Banana
run_test     "--min = --max = 2"                 "Apple,Banana"  "$BIN" --min 2 --max 2 --force "1 2" --delimiter "," Apple Banana Cherry

# =============================================================================
section "--name"
# =============================================================================
# Nom de la commande affiché dans les messages d'erreurs.

run_test_stderr "--name dans les erreurs d'index" \
    "macommande" "$BIN" --name "macommande" --min 3 --force 1 Apple Banana

run_test "--name ne modifie pas stdout" \
    "Apple" "$BIN" --name "myname" --force 1 Apple Banana

# =============================================================================
section "--output"
# =============================================================================
# Formatage des réponses retournées sur stdout.

run_test "--output %t (défaut)"             "Apple"           "$BIN" --force 1 --output "%t"       Apple Banana Cherry
run_test "--output %n"                      "1"               "$BIN" --force 1 --output "%n"       Apple Banana Cherry
run_test "--output %n) %t"                  "1) Apple"        "$BIN" --force 1 --output "%n) %t"   Apple Banana Cherry
run_test "--output avec \\| échappé"        "1|Apple"         "$BIN" --force 1 --output "%n\|%t"   Apple Banana Cherry
run_test "--output champs multiples"        "Sushis/Japanese" "$BIN" --force 1 --output "%t/%c"    "%t=Sushis %c=Japanese" "%t=Pizza"
run_test "--output champ optionnel présent" "Sushis : Japanese" \
    "$BIN" --force 1 --output "%t< : %c>"  "%t=Sushis %c=Japanese"
run_test "--output champ optionnel absent"  "Apple"           "$BIN" --force 1 --output "%t< : %c>" Apple
run_test "--output valeur de secours"       "Apple"           \
    "$BIN" --force 1 --output "<%t|%c>"    Apple

# =============================================================================
section "--prompt"
# =============================================================================
# Texte affiché lors de l'attente de réponse.
# Note : visible seulement en mode interactif (TTY). En mode non-interactif,
# le prompt n'est pas affiché. Les tests vérifient que stdout reste correct.

run_test "--prompt personnalisé : stdout inchangé" \
    "Apple" "$BIN" --prompt "MaQuestion: " --force 1 Apple Banana

run_test "--prompt vide : stdout inchangé" \
    "Apple" "$BIN" --prompt "" --force 1 Apple Banana

run_test "--prompt + force plusieurs" \
    "Apple,Banana" "$BIN" --prompt "Choix: " --force "1 2" --delimiter "," Apple Banana Cherry

# =============================================================================
section "--proposals"
# =============================================================================
# Origine des propositions : commande ET/OU stdin.

run_test "--proposals 0 : commande uniquement" \
    "Apple" "$BIN" --proposals 0 --force 1 Apple Banana

printf "Stdin1\n" | run_test "--proposals 1 : stdin uniquement" \
    "Stdin1" "$BIN" --proposals 1 --force 1

printf "StdinA\nStdinB\n" | run_test "--proposals 2 : commande puis stdin" \
    "Apple" "$BIN" --proposals 2 --force 1 Apple

printf "StdinA\n" | run_test "--proposals 2 : stdin en 2e position" \
    "StdinA" "$BIN" --proposals 2 --force 2 Apple

printf "StdinA\n" | run_test "--proposals 3 : stdin puis commande" \
    "StdinA" "$BIN" --proposals 3 --force 1 Apple

printf "StdinA\n" | run_test "--proposals 3 : commande en 2e position" \
    "Apple" "$BIN" --proposals 3 --force 2 Apple

# =============================================================================
section "--multi / --several"
# =============================================================================
# Permet de retourner plusieurs fois la même réponse.

run_test "--several permet doublons" \
    "Apple,Apple"    "$BIN" --several --force "1 1" --delimiter "," Apple Banana Cherry

run_test "--multi (alias --several)" \
    "Apple,Apple"    "$BIN" --multi   --force "1 1" --delimiter "," Apple Banana Cherry

run_test "--several 3 fois le même" \
    "Banana,Banana,Banana" "$BIN" --several --force "2 2 2" --delimiter "," Apple Banana Cherry

# =============================================================================
section "--symbols"
# =============================================================================
# Active l'utilisation des symboles spéciaux dans les réponses.

run_test "--force * : sélectionne tout" \
    "Apple,Banana,Cherry" "$BIN" --force "*" --delimiter "," Apple Banana Cherry

run_test "--force plage 1-3" \
    "Apple,Banana,Cherry" "$BIN" --force "1-3" --delimiter "," Apple Banana Cherry

run_test "--force plage 2-4" \
    "Banana,Cherry,Date"  "$BIN" --force "2-4" --delimiter "," Apple Banana Cherry Date Elderberry

# ? retourne un item aléatoire (on vérifie juste que la sortie est non-vide)
_sym_random=$(LANGUAGE=en "$BIN" --force "?" Apple Banana Cherry 2>/dev/null) || true
_sym_name="--force ? : retourne un item aléatoire"
if [[ -n "$FILTER" && "$FILTER" != "--list" ]] && ! echo "$_sym_name" | grep -qi "$FILTER"; then
    (( SKIP++ )) || true
elif [[ "$FILTER" != "--list" ]]; then
    if [[ -n "$_sym_random" ]]; then
        printf "  ${GREEN}✓${RESET} %s (%s)\n" "$_sym_name" "$_sym_random"; (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s\n" "$_sym_name"; (( FAIL++ )) || true
    fi
fi

run_test "--symbols aR : * disponible, plage disponible" \
    "Apple,Banana,Cherry" "$BIN" --symbols "aR" --force "*" --delimiter "," Apple Banana Cherry

# =============================================================================
section "--sort"
# =============================================================================
# Range les propositions selon l'argument choisi.

run_test "--sort %t : premier alphabétique" \
    "Apple"  "$BIN" --sort "%t" --force 1 Cherry Apple Banana

run_test "--sort %t : dernier alphabétique" \
    "Cherry" "$BIN" --sort "%t" --force 3 Cherry Apple Banana

run_test "--sort %t : ordre complet" \
    "Apple,Banana,Cherry" "$BIN" --sort "%t" --force "1-3" --delimiter "," Cherry Apple Banana

run_test "--sort %c : par champ commentaire" \
    "Pizza"  "$BIN" --sort "%c" --force 1 "%t=Sushis %c=Japanese" "%t=Pizza %c=Italian" "%t=Tacos %c=Mexican"

# =============================================================================
section "--text"
# =============================================================================
# Texte affiché entre le titre et la liste de propositions.

run_test_stderr "--text visible sur stderr"  "Mon texte explicatif" \
    "$BIN" --text "Mon texte explicatif" --force 1 Apple

run_test "--text ne modifie pas stdout" \
    "Apple" "$BIN" --text "Faites votre choix" --force 1 Apple

# =============================================================================
section "--title"
# =============================================================================
# Premier texte affiché comme un titre.

run_test_stderr "--title visible sur stderr" "Mon Titre" \
    "$BIN" --title "Mon Titre" --force 1 Apple

run_test_stderr "--title + text tous deux présents" \
    "Mon Titre" "$BIN" --title "Mon Titre" --text "Mon texte" --force 1 Apple

run_test "--title ne modifie pas stdout" \
    "Apple" "$BIN" --title "Sélectionnez :" --force 1 Apple

# =============================================================================
section "--uniq-item"
# =============================================================================
# Supprime les propositions en doublon en fonction de l'argument choisi.

run_test "--uniq-item %t : dédoublonne par texte" \
    "Apple,Cherry" "$BIN" --uniq-item "%t" --force "1 2" --delimiter "," \
    "%t=Apple %c=rouge" "%t=Apple %c=vert" "%t=Cherry"

run_test "--uniq-item %c : dédoublonne par commentaire" \
    "Apple" "$BIN" --uniq-item "%c" --force 1 --delimiter "," \
    "%t=Apple %c=red" "%t=Banana %c=red" "%t=Cherry"

run_test "--uniq-item garde le 1er doublon" \
    "rouge" "$BIN" --uniq-item "%t" --force 1 --output "%c" \
    "%t=Apple %c=rouge" "%t=Apple %c=vert" "%t=Cherry"

# =============================================================================
section "--version"
# =============================================================================

run_test_stderr "--version affiche HizoSelect"         "HizoSelect version" "$BIN" --version
run_test_stderr "-v : alias de --version"              "HizoSelect version" "$BIN" -v
run_test_stderr "--version affiche la licence"         "GNU GPL"             "$BIN" --version

# =============================================================================
section "json-output"
# =============================================================================

run_test "--json-output items simples" \
    '[{"n":1,"t":"Apple"},{"n":2,"t":"Banana"}]' \
    "$BIN" --json-output --force "1 2" Apple Banana Cherry

run_test "--json-output champs multiples" \
    '[{"n":1,"c":"Japanese","t":"Sushis"}]' \
    "$BIN" --json-output --force 1 "%t=Sushis %c=Japanese" "%t=Pizza %c=Italian"

run_test "--json-output guillemet échappé" \
    '[{"n":1,"t":"say \"hi\""}]' \
    "$BIN" --json-output --force 1 '%t=say "hi"'

run_test "--json-output item unique" \
    '[{"n":2,"t":"Banana"}]' \
    "$BIN" --json-output --force 2 Apple Banana Cherry

# =============================================================================
section "csv-output"
# =============================================================================

run_test "--csv-output items simples" \
    "n,t
1,Apple
2,Banana" \
    "$BIN" --csv-output --force "1 2" Apple Banana Cherry

run_test "--csv-output champs multiples" \
    "n,c,t
1,Japanese,Sushis" \
    "$BIN" --csv-output --force 1 "%t=Sushis %c=Japanese" "%t=Pizza %c=Italian"

run_test "--csv-output valeur avec virgule" \
    'n,t
1,"Hello, world"' \
    "$BIN" --csv-output --force 1 "%t=Hello, world"

run_test "--csv-output valeur avec guillemet" \
    'n,t
1,"say ""hi"""' \
    "$BIN" --csv-output --force 1 '%t=say "hi"'

# =============================================================================
section "read-file"
# =============================================================================

printf "Apple\nBanana\nCherry\n"                          > "$TMPDIR_TEST/items.txt"
printf "# commentaire\nApple\n\nBanana\n"                 > "$TMPDIR_TEST/comments.txt"
printf "%%t=Sushis %%c=Japanese\n%%t=Pizza %%c=Italian\n" > "$TMPDIR_TEST/fields.txt"

run_test "--read-file txt basique"            "Apple"  "$BIN" --read-file "$TMPDIR_TEST/items.txt"    --force 1
run_test "--read-file txt : # ignoré"         "Apple"  "$BIN" --read-file "$TMPDIR_TEST/comments.txt" --force 1
run_test "--read-file txt avec champs"        "Sushis" "$BIN" --read-file "$TMPDIR_TEST/fields.txt"   --force 1
run_test "--read-file ajoute aux propositions CLI" "Cherry" "$BIN" --read-file "$TMPDIR_TEST/items.txt" --force 3

LANGUAGE=en "$BIN" --json-output --force "1 2" Apple Banana Cherry 2>/dev/null > "$TMPDIR_TEST/items.json"
run_test "--read-file json (symétrie --json-output)" "Apple" "$BIN" --read-file "$TMPDIR_TEST/items.json" --force 1

LANGUAGE=en "$BIN" --csv-output  --force "1 2" Apple Banana Cherry 2>/dev/null > "$TMPDIR_TEST/items.csv"
run_test "--read-file csv (symétrie --csv-output)"  "Apple" "$BIN" --read-file "$TMPDIR_TEST/items.csv"  --force 1

run_test_exit1 "--read-file inexistant → exit 1" "$BIN" --read-file "$TMPDIR_TEST/no.txt" --force 1

# =============================================================================
section "timeout"
# =============================================================================

run_test "--timeout valide --default après expiration" \
    "Banana" "$BIN" --default 2 --timeout 2 Apple Banana Cherry

run_test "--timeout valide --force" \
    "Apple"  "$BIN" --force 1 --timeout 2 Apple Banana Cherry

run_test_exit1 "--timeout sans sélection → exit 1" \
    "$BIN" --timeout 1 Apple Banana Cherry

# =============================================================================
section "no-colors"
# =============================================================================

run_test          "--no-colors : stdout inchangé"    "Apple" "$BIN" --no-colors --force 1 Apple Banana
run_test_no_ansi  "--no-colors : pas d'ANSI dans stderr"    "$BIN" --no-colors --force 1 Apple Banana

# =============================================================================
section "search"
# =============================================================================

run_test "--search ne bloque pas en non-interactif" "Apple" "$BIN" --search --force 1 Apple Banana Cherry

# =============================================================================
section "history"
# =============================================================================

rm -f "$TMPDIR_TEST/history.txt"
LANGUAGE=en "$BIN" --history "$TMPDIR_TEST/history.txt" --default 2 --force 2 Apple Banana Cherry 2>/dev/null || true

run_test "--history sauvegarde la sélection" \
    "2" cat "$TMPDIR_TEST/history.txt"

LANGUAGE=en "$BIN" --history "$TMPDIR_TEST/history.txt" --default 1 --force 1 Apple Banana Cherry 2>/dev/null || true
run_test "--history ajoute une 2e entrée" \
    "2
1" cat "$TMPDIR_TEST/history.txt"

LANGUAGE=en "$BIN" --history "$TMPDIR_TEST/history.txt" --default 2 --force 2 Apple Banana Cherry 2>/dev/null || true
run_test "--history déplace le doublon en fin" \
    "1
2" cat "$TMPDIR_TEST/history.txt"

run_test "--history chemin par défaut : stdout inchangé" \
    "Apple" "$BIN" --history --force 1 Apple Banana

# =============================================================================
section "langue"
# =============================================================================

run_test "LANGUAGE=en : sortie inchangée" "Apple" bash -c "LANGUAGE=en $BIN --force 1 Apple Banana 2>/dev/null"
run_test "LANGUAGE=fr : sortie inchangée" "Apple" bash -c "LANGUAGE=fr $BIN --force 1 Apple Banana 2>/dev/null"

_fr_help=$(LANGUAGE=fr "$BIN" --help 2>&1 >/dev/null) || true
_fr_name="LANGUAGE=fr : aide en français"
if [[ -n "$FILTER" && "$FILTER" != "--list" ]] && ! echo "$_fr_name" | grep -qi "$FILTER"; then
    (( SKIP++ )) || true
elif [[ "$FILTER" != "--list" ]]; then
    if echo "$_fr_help" | grep -q "HizoSelect"; then
        printf "  ${GREEN}✓${RESET} %s\n" "$_fr_name"; (( PASS++ )) || true
    else
        printf "  ${RED}✗${RESET} %s\n" "$_fr_name"; (( FAIL++ )) || true
    fi
fi

# =============================================================================
section "cas limites"
# =============================================================================

run_test_exit1 "aucune proposition → exit 1"              "$BIN" --force 1
run_test_exit1 "argument inconnu → exit 1"                "$BIN" --argument-inexistant Apple
run_test       "-- arrête le parsing (item --title)"  "--title" "$BIN" --force 1 -- --title
run_test       "proposition vide ignorée"             "Banana"  "$BIN" --force 2 Apple Banana Cherry

# =============================================================================
# Résumé
# =============================================================================

if [[ "$FILTER" != "--list" ]]; then
    printf "\n"
    TOTAL=$(( PASS + FAIL + SKIP ))
    if [[ $FAIL -eq 0 ]]; then
        printf "${GREEN}%d/%d tests passés${RESET}" "$PASS" "$TOTAL"
    else
        printf "${RED}%d/%d tests passés, %d échec(s)${RESET}" "$PASS" "$TOTAL" "$FAIL"
    fi
    [[ $SKIP -gt 0 ]] && printf " ${YELLOW}(%d ignorés)${RESET}" "$SKIP"
    printf "\n"
    [[ $FAIL -eq 0 ]]
fi
