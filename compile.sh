#!/bin/bash
# =============================================================================
# compile.sh — Compilation de hizoselect (version Rust)
#
# Usage :
#   ./compile.sh                  → compile en mode release
#   ./compile.sh --debug          → compile en mode debug (plus rapide, non optimisé)
#   ./compile.sh --install        → compile + installe dans /usr/local/bin
#   ./compile.sh --install /chemin→ compile + installe dans le chemin indiqué
#   ./compile.sh --clean          → supprime les fichiers de compilation
#   ./compile.sh --help           → affiche cette aide
# =============================================================================

set -e

# ─── Couleurs ────────────────────────────────────────────────────────────────
C_RESET='\033[0m'
C_BOLD='\033[1m'
C_GREEN='\033[0;32m'
C_RED='\033[0;31m'
C_YELLOW='\033[1;33m'
C_CYAN='\033[0;36m'
C_BLUE='\033[0;34m'

ok()   { printf "${C_GREEN}✓${C_RESET} %s\n" "$*"; }
err()  { printf "${C_RED}✗${C_RESET} %s\n" "$*" >&2; }
info() { printf "${C_CYAN}→${C_RESET} %s\n" "$*"; }
warn() { printf "${C_YELLOW}⚠${C_RESET}  %s\n" "$*"; }
sep()  { printf "${C_CYAN}%0.s─${C_RESET}" {1..60}; echo; }

# ─── Dossiers ────────────────────────────────────────────────────────────────
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUST_DIR="${SCRIPT_DIR}"
BINARY="${RUST_DIR}/target/release/hizoselect"
BINARY_DEBUG="${RUST_DIR}/target/debug/hizoselect"

# ─── Parsing des arguments ───────────────────────────────────────────────────
MODE="release"
INSTALL=0
INSTALL_DIR="/usr/local/bin"
CLEAN=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --debug)
            MODE="debug"
            shift ;;
        --install)
            INSTALL=1
            if [[ "${2-}" && "${2}" != --* ]]; then
                INSTALL_DIR="$2"; shift
            fi
            shift ;;
        --clean)
            CLEAN=1; shift ;;
        --help|-h)
            grep "^# " "$0" | head -12 | sed 's/^# //'
            exit 0 ;;
        *)
            err "Option inconnue : $1"
            exit 1 ;;
    esac
done

# ─── En-tête ─────────────────────────────────────────────────────────────────
echo
printf "${C_BOLD}${C_CYAN}╔══════════════════════════════════════════╗${C_RESET}\n"
printf "${C_BOLD}${C_CYAN}║   Compilation HizoSelect — Rust          ║${C_RESET}\n"
printf "${C_BOLD}${C_CYAN}╚══════════════════════════════════════════╝${C_RESET}\n"
echo

# ─── Nettoyage ───────────────────────────────────────────────────────────────
if (( CLEAN )); then
    info "Nettoyage des fichiers de compilation..."
    cd "$RUST_DIR"
    cargo clean
    ok "Nettoyage terminé"
    exit 0
fi

# ─── Vérification de Rust/Cargo ──────────────────────────────────────────────
info "Vérification de l'environnement Rust..."

if ! command -v cargo &>/dev/null; then
    err "cargo (Rust) n'est pas installé."
    echo
    warn "Installez Rust avec :"
    printf "    ${C_YELLOW}curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh${C_RESET}\n"
    printf "    ${C_YELLOW}source \$HOME/.cargo/env${C_RESET}\n"
    exit 1
fi

RUST_VERSION=$(rustc --version 2>/dev/null)
CARGO_VERSION=$(cargo --version 2>/dev/null)
ok "rustc  : $RUST_VERSION"
ok "cargo  : $CARGO_VERSION"
echo

# ─── Vérification du dossier source ──────────────────────────────────────────
if [[ ! -f "${RUST_DIR}/Cargo.toml" ]]; then
    err "Dossier Rust introuvable : ${RUST_DIR}"
    exit 1
fi

info "Source : ${RUST_DIR}"
info "Mode   : ${C_BOLD}${MODE}${C_RESET}"
echo

# ─── Compilation ─────────────────────────────────────────────────────────────
sep
printf "${C_BOLD}Compilation en cours...${C_RESET}\n"
sep

cd "$RUST_DIR"
START_TIME=$(date +%s%N)

if [[ "$MODE" == "release" ]]; then
    cargo build --release 2>&1 | grep -v "^$" | grep -v "^   Compiling" \
        | sed "s/^warning:/${C_YELLOW}warning:${C_RESET}/g" \
        | sed "s/^error:/${C_RED}error:${C_RESET}/g" \
        || true
    # Relance sans filtre pour avoir le vrai code de retour
    cargo build --release
    BUILT_BINARY="$BINARY"
else
    cargo build 2>&1 | grep -v "^$" | grep -v "^   Compiling" || true
    cargo build
    BUILT_BINARY="$BINARY_DEBUG"
fi

END_TIME=$(date +%s%N)
BUILD_MS=$(( (END_TIME - START_TIME) / 1000000 ))

echo
sep
ok "Compilation ${C_BOLD}${MODE}${C_RESET} réussie en ${C_BOLD}${BUILD_MS} ms${C_RESET}"

# ─── Informations sur le binaire ─────────────────────────────────────────────
if [[ -f "$BUILT_BINARY" ]]; then
    SIZE=$(du -h "$BUILT_BINARY" | cut -f1)
    ok "Binaire : ${C_BLUE}${BUILT_BINARY}${C_RESET}"
    ok "Taille  : ${C_BOLD}${SIZE}${C_RESET}"

    # Affiche la version
    VERSION=$("$BUILT_BINARY" --version 2>&1 | head -1) && true
    [[ -n "$VERSION" ]] && ok "Version : ${VERSION}"
fi

# ─── Installation optionnelle ────────────────────────────────────────────────
if (( INSTALL )); then
    echo
    sep
    info "Installation dans ${C_BOLD}${INSTALL_DIR}${C_RESET}..."

    if [[ ! -d "$INSTALL_DIR" ]]; then
        err "Le dossier d'installation n'existe pas : ${INSTALL_DIR}"
        exit 1
    fi

    DEST="${INSTALL_DIR}/hizoselect"

    # Vérifie si sudo est nécessaire
    if [[ -w "$INSTALL_DIR" ]]; then
        cp "$BUILT_BINARY" "$DEST"
    else
        warn "Droits insuffisants, utilisation de sudo..."
        sudo cp "$BUILT_BINARY" "$DEST"
    fi

    chmod 755 "$DEST"
    ok "Installé : ${C_BLUE}${DEST}${C_RESET}"

    # Vérifie que la commande est accessible
    if command -v hizoselect &>/dev/null; then
        ok "La commande ${C_BOLD}hizoselect${C_RESET} est accessible dans le PATH"
    else
        warn "'${INSTALL_DIR}' n'est peut-être pas dans votre PATH"
        printf "  Ajoutez dans ~/.bashrc ou ~/.zshrc :\n"
        printf "  ${C_YELLOW}export PATH=\"\$PATH:${INSTALL_DIR}\"${C_RESET}\n"
    fi
fi

echo
printf "${C_BOLD}Pour lancer un test rapide :${C_RESET}\n"
printf "  ${C_GREEN}${BUILT_BINARY}${C_RESET} --help\n"
printf "  ${C_GREEN}${BUILT_BINARY}${C_RESET} --force '1 2' 'item1' 'item2' 'item3'\n"
printf "\n${C_BOLD}Pour tester les performances :${C_RESET}\n"
printf "  ${C_GREEN}${SCRIPT_DIR}/test_perf.sh${C_RESET}\n"
echo
