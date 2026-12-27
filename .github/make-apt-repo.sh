#!/bin/sh
# Convierte una carpeta con .deb en un repositorio de apt plano.
set -eu
cd "$1"
dpkg-scanpackages --multiversion . | sed 's|^Filename: \./|Filename: |' > Packages
gzip -9 -k -f Packages
apt-ftparchive -o APT::FTPArchive::Release::Origin=ORVIA -o APT::FTPArchive::Release::Label=ORVIA release . > Release.tmp
mv Release.tmp Release
