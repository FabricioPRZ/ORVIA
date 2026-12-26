# Matriz de plataformas

| SO | WebView | Instalador | Memoria en reposo | CPU | Estado |
|---|---|---|---|---|---|
| Ubuntu 26.04.1, x86-64, Wayland | WebKitGTK 2.52.6 | .deb, 1,90 MiB | 262,6 MB (PSS) | ~0 % | En validación |
| Windows 11 Home, build 26300, x86-64 | WebView2 158.0.4370.45 | NSIS, 1,38 MiB | 87,8 MB (privada) | 0 s en 30 s (proceso principal) | En validación |
| macOS | WKWebView | Sin probar | Sin medir | Sin medir | No validado |

Equipo: ROG Strix G16 (Ryzen 9 8940HX, 16 GB, RTX 5060 + Radeon), dual boot.
Las cifras de memoria usan métricas distintas y no son comparables.

## Pendiente
Arranque en frío, uso de GPU y hardware modesto.

## Línea base (v0.1.0, release, 1 min en reposo)
- Memoria PSS total: 262,6 MB
- CPU: ~0 %

## Herramientas
Rust 1.101.0 · Node 26.15.1 · npm 11.21.3

## Pendiente de medir
Arranque en frío, GPU utilizada por WebKit y hardware modesto.