# Núcleo 0.1.0

Primera versión pública de **Núcleo**, un navegador web ligero para Windows escrito en Rust, con dos motores de búsqueda: **Tor** (DuckDuckGo) y **Chrononium** (Google).

## Descargas

| Archivo | Tamaño | Descripción |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 5,9 MB | Instalador para tu usuario. Crea accesos directos y se desinstala desde Aplicaciones instaladas. No pide administrador. |
| `Nucleo-0.1.0-win64.zip` | 2,7 MB | Versión portable. Descomprime y ejecuta `nucleo.exe`. |

## Novedades

- Interfaz en Rust (egui + OpenGL) y renderizado de páginas con WebView2.
- Dos motores seleccionables: Tor (DuckDuckGo, por defecto) y Chrononium (Google).
- Selector de motor en línea en la barra superior y en la página de inicio.
- Pestañas, navegación atrás/adelante, recarga, barra de direcciones y barra de carga.
- Página de inicio local, generada en Rust, sin peticiones de red.
- Atajos: `Ctrl+L`, `Ctrl+T`, `Ctrl+W`, `Ctrl+R`, `F5`, `Alt+←/→`, `Esc` y `/`.
- El motor elegido se guarda entre sesiones.
- Instalador propio con icono, accesos directos, desinstalador registrado y comprobación de WebView2.

## Requisitos

- Windows 10 u 11 de 64 bits.
- Microsoft Edge WebView2 Runtime (incluido en Windows 11; gratis para Windows 10).

## Instalación

1. Descarga `Nucleo-Setup.exe` y ejecútalo.
2. Pulsa **Sí** en el aviso de permisos.
3. Núcleo se abre y queda instalado en `%LOCALAPPDATA%\Programs\Nucleo`.

Si Windows muestra «Windows protegió tu PC», pulsa **Más información** → **Ejecutar de todas formas**. Los ejecutables no están firmados con un certificado de código.

## Comprobaciones SHA-256

```
554bf2e2e044b0513694222e5963b03b3d31a7f7fc98dd80a1fec9b7e6ee1da3  Nucleo-Setup.exe
bd0db294565a55398414d596ecebc2cd9a1325555e67c7f8dda0a098d55d02ca  Nucleo-0.1.0-win64.zip
```

Para comprobarlos en PowerShell:

```powershell
Get-FileHash .\Nucleo-Setup.exe -Algorithm SHA256
Get-FileHash .\Nucleo-0.1.0-win64.zip -Algorithm SHA256
```

## Notas

- «Tor» es el motor de búsqueda de Tor Browser (DuckDuckGo). Núcleo no enruta el tráfico por la red Tor.
- Núcleo no incluye telemetría ni analítica.
- Licencia MIT. Consulta el README del repositorio para más detalles.
