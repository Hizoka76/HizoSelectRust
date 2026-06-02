#!/bin/bash

################################################################################
# Script de nettoyage complet — hizoselect
#
# Supprime tous les fichiers compilés, temporaires et générés pendant le build.
# Utile pour :
# - Récupérer de l'espace disque
# - Forcer une recompilation complète
# - Préparer le projet pour le versionning (git clean)
# - Nettoyer avant de packager une release
#
# Usage:
#   ./clean.sh              # Nettoyage standard (conserve .cargo/)
#   ./clean.sh --deep       # Nettoyage profond (supprime aussi .cargo/)
#   ./clean.sh --help       # Affiche cette aide
#
################################################################################

# Active nullglob : les globs qui ne matchent rien deviennent vides (pas d'erreur)
shopt -s nullglob

# Couleurs pour l'output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Compteurs
DELETED_FILES=0
DELETED_DIRS=0
FREED_SPACE=0

# Options
DEEP_CLEAN=false

# ══════════════════════════════════════════════════════════════════════════════
# Fonctions utilitaires
# ══════════════════════════════════════════════════════════════════════════════

print_header() {
    echo -e "${BLUE}═══════════════════════════════════════════════════════════════${NC}"
    echo -e "${BLUE}$1${NC}"
    echo -e "${BLUE}═══════════════════════════════════════════════════════════════${NC}"
}

print_section() {
    echo -e "\n${YELLOW}▶ $1${NC}"
}

print_success() {
    echo -e "  ${GREEN}✓${NC} $1"
}

print_error() {
    echo -e "  ${RED}✗${NC} $1" >&2
}

print_info() {
    echo -e "  ${BLUE}•${NC} $1"
}

# Calcule la taille d'un répertoire/fichier en bytes
get_size() {
    local item="$1"
    if [[ -e "$item" ]]; then
        du -sb "$item" 2>/dev/null | awk '{print $1}' || echo 0
    else
        echo 0
    fi
}

# Convertit les bytes en unité lisible (KB, MB, GB)
human_size() {
    local bytes=$1
    if (( bytes < 1024 )); then
        echo "${bytes}B"
    elif (( bytes < 1024*1024 )); then
        echo "$((bytes / 1024))KB"
    elif (( bytes < 1024*1024*1024 )); then
        echo "$((bytes / 1024 / 1024))MB"
    else
        echo "$((bytes / 1024 / 1024 / 1024))GB"
    fi
}

# Supprime un fichier/dossier et met à jour les compteurs
remove_item() {
    local item="$1"

    if [[ ! -e "$item" ]]; then
        return 0
    fi

    local size
    size=$(get_size "$item") || size=0

    if [[ -d "$item" ]]; then
        rm -rf "$item"
        ((DELETED_DIRS++))
        print_success "Supprimé dossier: $(basename "$item") ($(human_size "$size"))"
    else
        rm -f "$item"
        ((DELETED_FILES++))
        print_success "Supprimé: $(basename "$item") ($(human_size "$size"))"
    fi

    ((FREED_SPACE += size))
}

# ══════════════════════════════════════════════════════════════════════════════
# Affichage de l'aide
# ══════════════════════════════════════════════════════════════════════════════

show_help() {
    cat << 'EOF'

Script de nettoyage hizoselect

USAGE:
    ./clean.sh [OPTIONS]

OPTIONS:
    --deep      Nettoyage profond (supprime aussi .cargo, .git/*, etc.)
    --help      Affiche cette aide et quitte
    -h          Alias pour --help

CATEGORIES NETTOYÉES:

  Standard (toujours):
    • target/                  Artifacts Rust compilés
    • *.deb, *.ddeb           Paquets Debian générés
    • *.changes, *.buildinfo  Métadonnées Debian
    • *.tar.xz, *.dsc         Sources Debian
    • .pc/                    Patchs appliqués (quilt)
    • debian/hizoselect/*     Fichiers installés (temp)
    • debian/.debhelper/*     Fichiers debhelper (temp)
    • ./.cargo/target/        Cache cargo (si présent)

  Profond (--deep):
    • .cargo/                 Cache cargo global
    • .git/index.lock         Lock git (si stuck)
    • *.orig, *.rej           Fichiers de conflits de patch
    • .pc/ (entièrement)      Patchs quilt

EXEMPLES:
    # Nettoyage rapide (récupère ~800MB)
    $ ./clean.sh

    # Nettoyage complet (récupère ~1.2GB avec cache cargo)
    $ ./clean.sh --deep

    # Voir ce qui serait supprimé (simulation)
    $ ls -la target/  # regarder les fichiers

EOF
}

# ══════════════════════════════════════════════════════════════════════════════
# Parse les arguments
# ══════════════════════════════════════════════════════════════════════════════

parse_args() {
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --deep)
                DEEP_CLEAN=true
                shift
                ;;
            --help|-h)
                show_help
                exit 0
                ;;
            *)
                print_error "Argument inconnu: $1"
                show_help
                exit 1
                ;;
        esac
    done
}

# ══════════════════════════════════════════════════════════════════════════════
# Nettoyage
# ══════════════════════════════════════════════════════════════════════════════

main() {
    # Vérifie qu'on est dans le bon répertoire
    if [[ ! -f "Cargo.toml" ]]; then
        print_error "Cargo.toml non trouvé — exécute ce script depuis la racine du projet"
        exit 1
    fi

    print_header "Nettoyage HizoSelect"

    # ──────────────────────────────────────────────────────────────────────────
    # Nettoyage Rust
    # ──────────────────────────────────────────────────────────────────────────

    print_section "Artifacts Rust"
    remove_item "target"

    # ──────────────────────────────────────────────────────────────────────────
    # Nettoyage Debian
    # ──────────────────────────────────────────────────────────────────────────

    print_section "Paquets Debian"

    # Fichiers au parent (où dpkg-buildpackage les génère)
    local file size
    for file in ../*.deb ../*.ddeb ../*.changes ../*.buildinfo ../*.tar.xz ../*.dsc; do
        [[ -e "$file" ]] || continue  # Skip si pattern ne match rien
        if [[ -f "$file" ]]; then
            size=$(get_size "$file" || echo 0)
            rm -f "$file"
            ((DELETED_FILES++))
            ((FREED_SPACE += size))
            print_success "Supprimé: $(basename "$file") ($(human_size "$size"))"
        fi
    done

    # Fichiers Debian temporaires dans le dossier de build
    print_section "Fichiers Debian temporaires"
    remove_item "debian/hizoselect"
    remove_item "debian/.debhelper"
    remove_item ".pc"

    # ──────────────────────────────────────────────────────────────────────────
    # Cache cargo local
    # ──────────────────────────────────────────────────────────────────────────

    print_section "Cache cargo (if present)"
    if [[ -d ".cargo/target" ]]; then
        remove_item ".cargo/target"
    else
        print_info "Pas de cache cargo local détecté"
    fi

    # ──────────────────────────────────────────────────────────────────────────
    # Nettoyage profond (optionnel)
    # ──────────────────────────────────────────────────────────────────────────

    if [[ "$DEEP_CLEAN" == true ]]; then
        print_section "Nettoyage profond"

        # Cache cargo global
        if [[ -d ~/.cargo/registry ]]; then
            print_info "⚠️  Suppression du cache global cargo (~/.cargo/) — cela peut prendre du temps..."
            remove_item ~/.cargo/registry
            remove_item ~/.cargo/git
        fi

        # Fichiers de conflits de patches
        if compgen -G "*.orig" > /dev/null 2>&1; then
            print_info "Suppression des fichiers .orig de patches..."
            rm -f *.orig
            ((DELETED_FILES++))
        fi

        if compgen -G "*.rej" > /dev/null 2>&1; then
            print_info "Suppression des fichiers .rej de patches..."
            rm -f *.rej
            ((DELETED_FILES++))
        fi

        # Lock git (en cas de stuck rebase)
        if [[ -f .git/index.lock ]]; then
            print_info "Suppression du lock git (rebase stuck?)"
            remove_item .git/index.lock
        fi
    fi

    # ──────────────────────────────────────────────────────────────────────────
    # Résumé
    # ──────────────────────────────────────────────────────────────────────────

    print_section "Résumé du nettoyage"
    echo -e "  ${GREEN}Fichiers supprimés:${NC}  $DELETED_FILES"
    echo -e "  ${GREEN}Dossiers supprimés:${NC}  $DELETED_DIRS"
    echo -e "  ${GREEN}Espace libéré:${NC}       $(human_size "$FREED_SPACE")"

    if [[ "$DEEP_CLEAN" == true ]]; then
        echo -e "  ${YELLOW}Mode profond activé${NC}"
    fi

    echo
    print_success "Nettoyage terminé ✨"
    echo
}

# ══════════════════════════════════════════════════════════════════════════════
# Point d'entrée
# ══════════════════════════════════════════════════════════════════════════════

parse_args "$@"
main
