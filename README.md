# Núcleo

**Navegador web ligero para Windows, escrito en Rust, con dos motores de búsqueda: Tor (DuckDuckGo) y Chrononium (Google).**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?logo=windows&logoColor=white)
![Licencia](https://img.shields.io/badge/licencia-MIT-green)
![Versión](https://img.shields.io/badge/versión-0.1.0-blue)

[⬇️ Descargar instalador](../../releases/latest/download/Nucleo-Setup.exe) · [⬇️ Descargar ZIP portable](../../releases/latest/download/Nucleo-0.1.0-win64.zip) · [Ver releases](../../releases/latest)

![Página de inicio de Núcleo con el motor Tor](docs/screenshots/inicio-tor.png)

## Qué es

Núcleo es un navegador web para Windows 10 y 11 de 64 bits. La interfaz, las pestañas, la barra de direcciones, el selector de motor, la página de inicio y toda la lógica están escritos en Rust. El contenido de las páginas web se renderiza con WebView2, el motor Chromium que incluye Windows.

- **Rápido y ligero:** ejecutable de 5,4 MB, sin Electron ni Node. La interfaz se dibuja con OpenGL (egui + glow) y solo se repinta cuando hay cambios.
- **Dos motores:** Tor (DuckDuckGo) y Chrononium (Google), con un selector en línea que no tapa la página.
- **Pestañas:** crea, cambia y cierra pestañas; cada una mantiene su propia vista web.
- **Página de inicio local:** generada en Rust e incrustada en el ejecutable; se pinta al instante y no hace peticiones de red.
- **Atajos de teclado:** Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+R, F5, Alt+←/→, Esc y /.
- **El motor elegido se recuerda:** se guarda en `%APPDATA%\Nucleo\config.txt`.

## Motores de búsqueda

| Motor | Proveedor | Descripción |
| --- | --- | --- |
| **Tor** | DuckDuckGo | El buscador por defecto de Tor Browser. Búsqueda privada, sin perfilado. Es el motor por defecto. |
| **Chrononium** | Google | El buscador por defecto de Chromium. Resultados de Google. |

> **Nota:** «Tor» aquí es el motor de búsqueda de Tor Browser (DuckDuckGo). Núcleo no enruta el tráfico por la red Tor.

Cambia de motor desde la pastilla de la barra superior o desde los botones de la página de inicio.

## Capturas

| Inicio con Chrononium | Selector de motor |
| --- | --- |
| ![Inicio con Chrononium](docs/screenshots/inicio-chrononium.png) | ![Selector de motor en línea](docs/screenshots/selector-motores.png) |

| Búsqueda con Tor (DuckDuckGo) | Búsqueda con Chrononium (Google) |
| --- | --- |
| ![Resultados de DuckDuckGo](docs/screenshots/busqueda-duckduckgo.png) | ![Resultados de Google](docs/screenshots/busqueda-chrononium.png) |

## Descargar e instalar

### Instalador (recomendado)

1. Descarga **[Nucleo-Setup.exe](../../releases/latest/download/Nucleo-Setup.exe)**.
2. Haz doble clic y pulsa **Sí**.
3. Se instala solo para tu usuario en `%LOCALAPPDATA%\Programs\Nucleo`, crea accesos directos en el Escritorio y en el menú Inicio, y abre Núcleo. No pide permisos de administrador.

### ZIP portable

1. Descarga **[Nucleo-0.1.0-win64.zip](../../releases/latest/download/Nucleo-0.1.0-win64.zip)**.
2. Descomprímelo donde quieras y ejecuta `nucleo.exe`. No separes `WebView2Loader.dll` de `nucleo.exe`.

### Requisitos

- Windows 10 u 11 de 64 bits.
- Microsoft Edge WebView2 Runtime. Windows 11 ya lo incluye; en Windows 10 se descarga gratis en [la web de Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/). El instalador comprueba si falta y ofrece abrir la página de descarga.

### Aviso de Windows

Los ejecutables no están firmados con un certificado de código. Es posible que Windows muestre «Windows protegió tu PC»: pulsa **Más información** → **Ejecutar de todas formas**.

### Desinstalar

Abre **Configuración → Aplicaciones → Aplicaciones instaladas**, busca **Núcleo** y pulsa **Desinstalar**. También puedes ejecutar `Desinstalar.cmd` dentro de la carpeta de instalación. Se borran los accesos directos, la entrada del registro, la carpeta de instalación y los datos de Núcleo (`%LOCALAPPDATA%\Nucleo` y `%APPDATA%\Nucleo`).

## Uso

- Escribe en la barra superior o en la página de inicio. Si el texto es una dirección, se abre; si no, se busca con el motor activo.
- Pulsa la pastilla del motor (arriba a la derecha) para cambiar entre Tor y Chrononium.
- La página de inicio tiene su propio buscador y botones de motor.

### Atajos

| Atajo | Acción |
| --- | --- |
| `Ctrl+L` | Ir a la barra de direcciones |
| `Ctrl+T` | Nueva pestaña |
| `Ctrl+W` | Cerrar pestaña (cierra la ventana si era la última) |
| `Ctrl+R` / `F5` | Recargar |
| `Alt+←` / `Alt+→` | Atrás / adelante |
| `Esc` | Cancelar la edición o cerrar el selector de motor |
| `/` | Enfocar el buscador de la página de inicio |

## Datos y privacidad

- Motor elegido: `%APPDATA%\Nucleo\config.txt`.
- Perfil web (caché, cookies, almacenamiento): `%LOCALAPPDATA%\Nucleo\WebView2`.
- La página de inicio es local: no hace peticiones de red.
- Núcleo no incluye telemetría ni analítica.

## Compilar

Requisitos: Rust estable, un enlazador de C++ (MinGW-w64 o MSVC) y WebView2 Runtime. Para incrustar el icono y la versión hace falta `windres` (viene con MinGW-w64); si no está, la compilación sigue sin icono.

```sh
cargo build --release
mkdir -p dist/Nucleo
cp target/release/nucleo.exe dist/Nucleo/
cp target/release/build/webview2-com-sys/*/out/x64/WebView2Loader.dll dist/Nucleo/
```

Para generar todo de una vez (app, instalador y ZIP portable):

```sh
bash scripts/package.sh
```

Pruebas:

```sh
cargo test
```

El instalador vive en `installer/` y es un crate independiente. Incrusta `dist/Nucleo/nucleo.exe` y `WebView2Loader.dll` dentro de `Nucleo-Setup.exe`, así que hay que reconstruirlo cada vez que cambie la app (`scripts/package.sh` lo hace).

## Estructura del proyecto

| Archivo | Contenido |
| --- | --- |
| `src/main.rs` | Ventana (winit + glutin/OpenGL), bucle de eventos, atajos y coordinación entre UI y WebView2 |
| `src/ui.rs` | Barra de pestañas, botones de navegación, barra de direcciones, selector de motor y barra de carga (egui dibujado a mano) |
| `src/browser.rs` | Pestañas, WebViews hijas de WebView2, navegación, historial y comunicación con la página |
| `src/engines.rs` | Definición de Tor y Chrononium, resolución de direcciones/búsquedas y títulos |
| `src/start_page.rs` | Página de inicio local, generada e incrustada en Rust (sin red) |
| `src/config.rs` | Persistencia del motor elegido y ubicación del perfil de WebView2 |
| `installer/` | Instalador `Nucleo-Setup.exe` (copia archivos, crea accesos directos, registra desinstalación y comprueba WebView2) |
| `assets/` | Icono (`nucleo.ico`) y recursos de Windows (icono y versión) |
| `build.rs` | Incrusta el icono y la versión en `nucleo.exe` |
| `scripts/make-icon.ps1` | Genera `assets/nucleo.ico` |
| `scripts/package.sh` | Compila la app, el instalador y el ZIP portable |
| `scripts/publish-github.sh` | Publica el repositorio y la release en GitHub con GitHub CLI |
| `packaging/LEEME.txt` | Instrucciones que van dentro del ZIP portable |
| `docs/screenshots/` | Capturas usadas en este README |
| `docs/release-v0.1.0.md` | Notas de la versión 0.1.0 |

## Cómo funciona

- La ventana es nativa de Windows (winit). La interfaz se dibuja con egui sobre OpenGL (glow + glutin) en la parte superior.
- Cada pestaña es una vista hija de WebView2 colocada debajo de la interfaz. Al abrir el selector de motor, la interfaz crece y la vista web se desplaza hacia abajo.
- La página de inicio se genera en Rust y se carga con `with_html`; los botones de motor y los atajos de la página se comunican con Rust mediante IPC.
- El perfil de WebView2 se guarda en `%LOCALAPPDATA%\Nucleo\WebView2`, así que la carpeta del ejecutable puede ser de solo lectura.

## Licencia

[MIT](LICENSE) © Núcleo contributors
