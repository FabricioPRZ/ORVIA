#!/bin/sh
# Activa el control de programas sin tener que reiniciar.
modprobe uinput 2>/dev/null || true
udevadm control --reload 2>/dev/null || true
udevadm trigger --subsystem-match=misc --sysname-match=uinput 2>/dev/null || true
exit 0
