#!/bin/sh
# Manual Linux update from artifacts whose manifest has an Ed25519 signature.
set -eu

fail() { printf '%s\n' "$*" >&2; exit 1; }
scratch=
temporary=
cleanup() {
    [ -z "$temporary" ] || rm -f -- "$temporary" "$temporary.old"
    [ -z "$scratch" ] || rm -rf -- "$scratch"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
semver() { printf '%s\n' "$1" | grep -Eq '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'; }

check_package() {
    openssl pkeyutl -verify -rawin -pubin -inkey "$key" -in "$manifest" -sigfile "$signature" >/dev/null ||
        fail 'Signature incorrecte'
    case "$name" in
        wirebay-*-x86_64-unknown-linux-gnu.tar.gz)
            release=${name%-x86_64-unknown-linux-gnu.tar.gz}
            [ "$(uname -m)" = x86_64 ] || fail 'Ce paquet demande un Linux x86_64' ;;
        wirebay-*-i686-unknown-linux-musl.tar.gz)
            release=${name%-i686-unknown-linux-musl.tar.gz}
            case "$(uname -m)" in x86_64|i686|i586) ;; *) fail 'Ce paquet demande un Linux x86' ;; esac ;;
        *) fail 'Nom de paquet Linux invalide' ;;
    esac
    release=${release#wirebay-}
    semver "$release" || fail 'Version stable requise'
    sum=$(sha256sum < "$archive")
    [ "$(cat "$manifest")" = "${sum%% *}  $name" ] || fail 'Somme SHA-256 incorrecte'
    [ "$(tar -tzf "$archive")" = wirebay ] || fail 'Le paquet doit contenir seulement wirebay'
}

select_installation() {
    [ "$(id -u)" -ne 0 ] || fail 'Exécuter sans élévation'
    [ -f "$1" ] && [ -x "$1" ] && [ ! -L "$1" ] || fail 'Exécutable local requis'
    binary=$(realpath -e -- "$1")
    case "$binary" in /usr/*|/bin/*|/sbin/*|/etc/*|/lib/*) fail 'Installation système : utiliser son gestionnaire de paquets' ;; esac
    parent=${binary%/*}
    [ -w "$binary" ] && [ -w "$parent" ] || fail 'Installation non inscriptible'
    [ "$(stat -c '%u' -- "$binary")" = "$(id -u)" ] || fail 'Le fichier doit appartenir à l’utilisateur courant'
    # Lock this installation only. The lock file does not live beside user documents.
    exec 9>"$binary.update.lock"
    flock -n 9 || fail 'Une mise à jour est déjà ouverte'
    previous="$binary.previous"
    temporary=$(mktemp "$parent/.wirebay-update.XXXXXX")
}

case "${1:-}" in
    verify|install)
        mode=$1
        expected=5
        [ "$mode" != install ] || expected=6
        [ "$#" -eq "$expected" ] ||
            fail 'Usage : verify CLÉ ARCHIVE SHA256 SIGNATURE | install CLÉ ARCHIVE SHA256 SIGNATURE EXÉCUTABLE'
        name=${3##*/}
        umask 077
        scratch=$(mktemp -d)
        cp -- "$2" "$scratch/key.pem"
        cp -- "$3" "$scratch/archive.tar.gz"
        cp -- "$4" "$scratch/archive.sha256"
        cp -- "$5" "$scratch/archive.sig"
        key="$scratch/key.pem" archive="$scratch/archive.tar.gz"
        manifest="$scratch/archive.sha256" signature="$scratch/archive.sig"
        check_package
        if [ "$mode" = verify ]; then
            printf '%s\n' "Paquet Wirebay $release authentifié"
            exit 0
        fi
        select_installation "$6"
        current=$("$binary" --version)
        stable=${current#wirebay }
        [ "$current" != "$stable" ] && semver "$stable" || fail 'La version installée doit prendre en charge --version'
        [ "$release" != "$stable" ] &&
            [ "$(printf '%s\n' "$stable" "$release" | sort -V | tail -n 1)" = "$release" ] ||
            fail 'Choisir une version stable plus récente'
        tar -xOzf "$archive" -- wirebay > "$temporary"
        chmod --reference="$binary" "$temporary"
        [ "$("$temporary" --version)" = "wirebay $release" ] || fail 'Version du binaire inattendue'
        # Record the current executable before atomically replacing its directory entry.
        cp --preserve=mode -- "$binary" "$temporary.old"
        sync -f "$temporary"
        mv -Tf -- "$temporary.old" "$previous"
        mv -Tf -- "$temporary" "$binary"
        sync -f "$parent"
        printf '%s\n' "Wirebay $release installé. L’ancienne version est disponible pour rollback."
        ;;
    rollback)
        [ "$#" -eq 2 ] || fail 'Usage : rollback EXÉCUTABLE'
        select_installation "$2"
        [ -x "$previous" ] && [ ! -L "$previous" ] || fail 'Aucune sauvegarde de l’exécutable'
        cp --preserve=mode -- "$previous" "$temporary"
        sync -f "$temporary"
        mv -Tf -- "$temporary" "$binary"
        sync -f "$parent"
        printf '%s\n' 'Exécutable précédent restauré'
        ;;
    *) fail 'Commandes : verify, install, rollback' ;;
esac
