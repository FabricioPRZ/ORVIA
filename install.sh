#!/bin/sh
# Instala ORVIA en Ubuntu, Debian y derivados, y la añade a apt para que se actualice con el sistema.
#   curl -fsSL https://raw.githubusercontent.com/FabricioPRZ/ORVIA/main/install.sh | sudo sh
set -eu

# También cuenta el de Snap o Flatpak, del sistema o de quien usa sudo
has_brave() {
    home="$(getent passwd "${SUDO_USER:-root}" | cut -d: -f6)"
    command -v brave-browser >/dev/null || command -v brave >/dev/null || [ -e /snap/bin/brave ] ||
        [ -e /var/lib/flatpak/exports/bin/com.brave.Browser ] ||
        [ -e "$home/.local/share/flatpak/exports/bin/com.brave.Browser" ]
}

main() {
    # GitHub sirve siempre la última versión en esta dirección
    repo="${ORVIA_REPO:-https://github.com/FabricioPRZ/ORVIA/releases/latest/download}"

    if [ "$(id -u)" -ne 0 ]; then
        echo "Ejecuta el comando con sudo." >&2
        exit 1
    fi
    if ! command -v apt-get >/dev/null; then
        echo "Este instalador es para Ubuntu, Debian y derivados." >&2
        echo "Otros paquetes: https://github.com/FabricioPRZ/ORVIA/releases/latest" >&2
        exit 1
    fi
    if [ "$(dpkg --print-architecture)" != amd64 ]; then
        echo "ORVIA solo está disponible para equipos de 64 bits (amd64)." >&2
        exit 1
    fi

    # Los paquetes llegan por HTTPS desde GitHub y no llevan firma GPG propia
    echo "deb [arch=amd64 trusted=yes] $repo /" > /etc/apt/sources.list.d/orvia.list
    apt-get update
    DEBIAN_FRONTEND=noninteractive apt-get install -y orvia

    if [ -n "${ORVIA_SKIP_BRAVE:-}" ]; then
        :
    elif has_brave; then
        echo "Brave ya está instalado."
    else
        echo "Instalando Brave, el navegador que abre las apps web sin anuncios…"
        curl -fsS https://dl.brave.com/install.sh | sh || true
        has_brave || echo "No se pudo instalar Brave. Instálalo desde https://brave.com/linux/" >&2
    fi

    echo
    echo "ORVIA está instalada: búscala en tus aplicaciones."
    echo "Para actualizarla: sudo apt update && sudo apt upgrade"
}

# Dentro de una función: si la descarga se corta, no se ejecuta a medias
main
