#!/bin/sh
# Actualiza ORVIA y nada más. La lanza orvia-update.service desde Ajustes, sin pedir contraseña.
set -eu
export DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1

version() { dpkg-query -W -f '${Version}' orvia; }

before=$(version)
# Solo el repositorio de ORVIA: uno ajeno que falle no debe impedir la actualización
apt-get -o DPkg::Lock::Timeout=300 -o Dir::Etc::sourcelist=/etc/apt/sources.list.d/orvia.list \
    -o Dir::Etc::sourceparts=- -o APT::Get::List-Cleanup=0 update
apt-get -y -o DPkg::Lock::Timeout=300 -o Dpkg::Options::=--force-confold install --only-upgrade orvia
[ "$(version)" != "$before" ]
