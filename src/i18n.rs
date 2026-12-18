//! Interface and page translations. English is the original language; Spanish
//! can be selected in Settings.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    En,
    Es,
}

impl Default for Language {
    fn default() -> Self {
        Language::En
    }
}

impl Language {
    pub const ALL: [Language; 2] = [Language::En, Language::Es];

    pub fn id(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Es => "es",
        }
    }

    pub fn from_id(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "en" | "english" | "ingles" | "inglés" => Some(Language::En),
            "es" | "spanish" | "espanol" | "español" => Some(Language::Es),
            _ => None,
        }
    }

    /// Name of the language in its own language.
    pub fn native_name(self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Es => "Español",
        }
    }

    pub fn html_lang(self) -> &'static str {
        self.id()
    }

    // ── Browser chrome ───────────────────────────────────────────────────────
    pub fn new_tab(self) -> &'static str {
        match self {
            Language::En => "New tab",
            Language::Es => "Nueva pestaña",
        }
    }

    pub fn history(self) -> &'static str {
        match self {
            Language::En => "History",
            Language::Es => "Historial",
        }
    }

    pub fn downloads(self) -> &'static str {
        match self {
            Language::En => "Downloads",
            Language::Es => "Descargas",
        }
    }

    pub fn settings(self) -> &'static str {
        match self {
            Language::En => "Settings",
            Language::Es => "Configuración",
        }
    }

    pub fn menu(self) -> &'static str {
        match self {
            Language::En => "Menu",
            Language::Es => "Menú",
        }
    }

    pub fn close_menu(self) -> &'static str {
        match self {
            Language::En => "Close menu",
            Language::Es => "Cerrar menú",
        }
    }

    pub fn ad_blocker(self) -> &'static str {
        match self {
            Language::En => "Ad blocker",
            Language::Es => "Bloqueador de anuncios",
        }
    }

    /// Status shown in the menu footer, for example "On · 12 blocked".
    pub fn adblock_status(self, enabled: bool, count: u64) -> String {
        match self {
            Language::En => {
                if enabled {
                    format!("On · {count} blocked")
                } else {
                    format!("Off · {count} blocked")
                }
            }
            Language::Es => {
                let state = if enabled { "Activado" } else { "Desactivado" };
                if count == 1 {
                    format!("{state} · 1 bloqueado")
                } else {
                    format!("{state} · {count} bloqueados")
                }
            }
        }
    }

    pub fn adblock_toggle_hint(self, enabled: bool) -> &'static str {
        match (self, enabled) {
            (Language::En, true) => "Ad blocker on. Click to turn it off.",
            (Language::En, false) => "Ad blocker off. Click to turn it on.",
            (Language::Es, true) => "Bloqueador activado. Haz clic para desactivarlo.",
            (Language::Es, false) => "Bloqueador desactivado. Haz clic para activarlo.",
        }
    }

    pub fn engine_picker_title(self) -> &'static str {
        match self {
            Language::En => "SEARCH ENGINE",
            Language::Es => "MOTOR DE BÚSQUEDA",
        }
    }

    pub fn engine_picker_hint(self) -> &'static str {
        match self {
            Language::En => "Used in the bar and on the start page.",
            Language::Es => "Se usa en la barra y en la página de inicio.",
        }
    }

    pub fn web_page(self) -> &'static str {
        match self {
            Language::En => "Web page",
            Language::Es => "Página web",
        }
    }

    // ── Start page ───────────────────────────────────────────────────────────
    pub fn start_eyebrow(self) -> &'static str {
        match self {
            Language::En => "Lightweight browser",
            Language::Es => "Navegador ligero",
        }
    }

    pub fn start_headline_first(self) -> &'static str {
        match self {
            Language::En => "Arrive first.",
            Language::Es => "Llega antes.",
        }
    }

    pub fn start_headline_second(self) -> &'static str {
        match self {
            Language::En => "Search without noise.",
            Language::Es => "Busca sin ruido.",
        }
    }

    pub fn start_sub(self) -> &'static str {
        match self {
            Language::En => "Two engines, one bar and zero distractions. Start typing or choose who searches for you today.",
            Language::Es => "Dos motores, una barra y cero distracciones. Empieza a escribir o elige con quién quieres buscar hoy.",
        }
    }

    pub fn start_search(self) -> &'static str {
        match self {
            Language::En => "Search",
            Language::Es => "Buscar",
        }
    }

    pub fn start_engine_group(self) -> &'static str {
        match self {
            Language::En => "Search engine",
            Language::Es => "Motor de búsqueda",
        }
    }

    pub fn start_searching_with(self) -> &'static str {
        match self {
            Language::En => "Searching with",
            Language::Es => "Buscando con",
        }
    }

    pub fn start_change_hint(self) -> &'static str {
        match self {
            Language::En => "change it here or from the top bar",
            Language::Es => "cámbialo aquí o desde la barra superior",
        }
    }

    pub fn start_key_bar(self) -> &'static str {
        match self {
            Language::En => "bar",
            Language::Es => "barra",
        }
    }

    pub fn start_key_new_tab(self) -> &'static str {
        match self {
            Language::En => "new tab",
            Language::Es => "nueva pestaña",
        }
    }

    pub fn start_key_close(self) -> &'static str {
        match self {
            Language::En => "close",
            Language::Es => "cerrar",
        }
    }

    pub fn start_key_reload(self) -> &'static str {
        match self {
            Language::En => "reload",
            Language::Es => "recargar",
        }
    }

    pub fn start_ready(self) -> &'static str {
        match self {
            Language::En => "Ready",
            Language::Es => "Listo",
        }
    }

    pub fn start_apps_title(self) -> &'static str {
        match self {
            Language::En => "Most used apps",
            Language::Es => "Apps más usadas",
        }
    }

    // ── History page ─────────────────────────────────────────────────────────
    pub fn history_subtitle(self) -> &'static str {
        match self {
            Language::En => "Pages you visited with Núcleo.",
            Language::Es => "Páginas que visitaste con Núcleo.",
        }
    }

    pub fn history_search(self) -> &'static str {
        match self {
            Language::En => "Search history",
            Language::Es => "Buscar en el historial",
        }
    }

    pub fn history_clear(self) -> &'static str {
        match self {
            Language::En => "Clear history",
            Language::Es => "Borrar historial",
        }
    }

    pub fn history_clear_confirm(self) -> &'static str {
        match self {
            Language::En => "Delete all history? This cannot be undone.",
            Language::Es => "¿Borrar todo el historial? No se puede deshacer.",
        }
    }

    pub fn history_empty_title(self) -> &'static str {
        match self {
            Language::En => "No history yet",
            Language::Es => "Aún no hay historial",
        }
    }

    pub fn history_empty_body(self) -> &'static str {
        match self {
            Language::En => "Pages you visit will appear here.",
            Language::Es => "Las páginas que visites aparecerán aquí.",
        }
    }

    pub fn history_no_results(self) -> &'static str {
        match self {
            Language::En => "No results found.",
            Language::Es => "No se encontraron resultados.",
        }
    }

    pub fn history_delete(self) -> &'static str {
        match self {
            Language::En => "Remove from history",
            Language::Es => "Quitar del historial",
        }
    }

    pub fn today(self) -> &'static str {
        match self {
            Language::En => "Today",
            Language::Es => "Hoy",
        }
    }

    pub fn yesterday(self) -> &'static str {
        match self {
            Language::En => "Yesterday",
            Language::Es => "Ayer",
        }
    }

    // ── Downloads page ───────────────────────────────────────────────────────
    pub fn downloads_subtitle(self) -> &'static str {
        match self {
            Language::En => "Files you downloaded with Núcleo.",
            Language::Es => "Archivos que descargaste con Núcleo.",
        }
    }

    pub fn downloads_search(self) -> &'static str {
        match self {
            Language::En => "Search downloads",
            Language::Es => "Buscar en descargas",
        }
    }

    pub fn downloads_clear(self) -> &'static str {
        match self {
            Language::En => "Clear list",
            Language::Es => "Limpiar lista",
        }
    }

    pub fn downloads_clear_confirm(self) -> &'static str {
        match self {
            Language::En => "Clear the downloads list? Files on disk are not deleted.",
            Language::Es => "¿Limpiar la lista de descargas? Los archivos no se borran.",
        }
    }

    pub fn downloads_empty_title(self) -> &'static str {
        match self {
            Language::En => "No downloads yet",
            Language::Es => "Aún no hay descargas",
        }
    }

    pub fn downloads_empty_body(self) -> &'static str {
        match self {
            Language::En => "Files you download will appear here.",
            Language::Es => "Los archivos que descargues aparecerán aquí.",
        }
    }

    pub fn downloads_open(self) -> &'static str {
        match self {
            Language::En => "Open",
            Language::Es => "Abrir",
        }
    }

    pub fn downloads_show(self) -> &'static str {
        match self {
            Language::En => "Show in folder",
            Language::Es => "Mostrar en carpeta",
        }
    }

    pub fn downloads_remove(self) -> &'static str {
        match self {
            Language::En => "Remove from list",
            Language::Es => "Quitar de la lista",
        }
    }

    pub fn downloads_in_progress(self) -> &'static str {
        match self {
            Language::En => "Downloading…",
            Language::Es => "Descargando…",
        }
    }

    pub fn downloads_completed(self) -> &'static str {
        match self {
            Language::En => "Completed",
            Language::Es => "Completado",
        }
    }

    pub fn downloads_failed(self) -> &'static str {
        match self {
            Language::En => "Failed",
            Language::Es => "Falló",
        }
    }

    pub fn downloads_from(self) -> &'static str {
        match self {
            Language::En => "From",
            Language::Es => "De",
        }
    }

    pub fn downloads_unknown_size(self) -> &'static str {
        match self {
            Language::En => "Unknown size",
            Language::Es => "Tamaño desconocido",
        }
    }

    // ── Settings page ────────────────────────────────────────────────────────
    pub fn settings_subtitle(self) -> &'static str {
        match self {
            Language::En => "Customize Núcleo.",
            Language::Es => "Personaliza Núcleo.",
        }
    }

    pub fn settings_language(self) -> &'static str {
        match self {
            Language::En => "Language",
            Language::Es => "Idioma",
        }
    }

    pub fn settings_language_desc(self) -> &'static str {
        match self {
            Language::En => "Choose the language for Núcleo.",
            Language::Es => "Elige el idioma de Núcleo.",
        }
    }

    pub fn settings_language_applied(self) -> &'static str {
        match self {
            Language::En => "Changes apply instantly.",
            Language::Es => "Los cambios se aplican al instante.",
        }
    }

    pub fn settings_hardware(self) -> &'static str {
        match self {
            Language::En => "Hardware acceleration",
            Language::Es => "Aceleración de hardware",
        }
    }

    pub fn settings_hardware_desc(self) -> &'static str {
        match self {
            Language::En => "Use the graphics card to render pages and video. When off, pages use software rendering.",
            Language::Es => "Usa la tarjeta gráfica para dibujar páginas y vídeo. Si está desactivada, las páginas usan renderizado por software.",
        }
    }

    pub fn settings_hardware_restart(self) -> &'static str {
        match self {
            Language::En => "Restart Núcleo to apply this change.",
            Language::Es => "Reinicia Núcleo para aplicar este cambio.",
        }
    }

    pub fn settings_tab_general(self) -> &'static str {
        match self {
            Language::En => "General",
            Language::Es => "General",
        }
    }

    pub fn settings_tab_sync(self) -> &'static str {
        match self {
            Language::En => "Sync data",
            Language::Es => "Sincronizar datos",
        }
    }

    pub fn settings_tab_extensions(self) -> &'static str {
        match self {
            Language::En => "Extensions",
            Language::Es => "Extensiones",
        }
    }

    pub fn settings_adblock(self) -> &'static str {
        match self {
            Language::En => "Ad blocker",
            Language::Es => "Bloqueador de anuncios",
        }
    }

    pub fn settings_adblock_desc(self) -> &'static str {
        match self {
            Language::En => "Hide ads and trackers. You can also turn it on or off from the shield button next to the menu.",
            Language::Es => "Oculta anuncios y rastreadores. También puedes activarlo o desactivarlo con el botón de escudo junto al menú.",
        }
    }

    // ── Sync page ────────────────────────────────────────────────────────────
    pub fn sync_desc(self) -> &'static str {
        match self {
            Language::En => "Import history and open sessions (cookies) from Chrome, Edge, Brave and Firefox.",
            Language::Es => "Importa el historial y las sesiones abiertas (cookies) de Chrome, Edge, Brave y Firefox.",
        }
    }

    pub fn sync_note(self) -> &'static str {
        match self {
            Language::En => "Núcleo reads a copy of each browser's data, so you can keep those browsers open. Cookies with the newest Chrome protection cannot be read and are skipped.",
            Language::Es => "Núcleo lee una copia de los datos de cada navegador, así que puedes mantenerlos abiertos. Las cookies con la protección más nueva de Chrome no se pueden leer y se omiten.",
        }
    }

    pub fn sync_cookies_note(self) -> &'static str {
        match self {
            Language::En => "Cookies apply after you reload open pages.",
            Language::Es => "Las cookies se aplican después de recargar las páginas abiertas.",
        }
    }

    pub fn sync_profiles(self, count: usize) -> String {
        match self {
            Language::En => {
                if count == 1 {
                    "1 profile found".to_string()
                } else {
                    format!("{count} profiles found")
                }
            }
            Language::Es => {
                if count == 1 {
                    "1 perfil encontrado".to_string()
                } else {
                    format!("{count} perfiles encontrados")
                }
            }
        }
    }

    pub fn sync_not_found(self) -> &'static str {
        match self {
            Language::En => "Not found",
            Language::Es => "No encontrado",
        }
    }

    pub fn sync_button(self) -> &'static str {
        match self {
            Language::En => "Sync",
            Language::Es => "Sincronizar",
        }
    }

    pub fn sync_button_all(self) -> &'static str {
        match self {
            Language::En => "Sync all",
            Language::Es => "Sincronizar todo",
        }
    }

    pub fn sync_none(self) -> &'static str {
        match self {
            Language::En => "No browser data was found on this PC.",
            Language::Es => "No se encontraron datos de navegadores en este PC.",
        }
    }

    pub fn sync_result(self, browser: &str, history: usize, cookies: usize, skipped: usize) -> String {
        match self {
            Language::En => format!(
                "Synced {browser}: +{history} history, {cookies} cookies, {skipped} skipped (protected or unreadable)."
            ),
            Language::Es => format!(
                "Sincronizado {browser}: +{history} historial, {cookies} cookies, {skipped} omitidas (protegidas o ilegibles)."
            ),
        }
    }

    pub fn sync_failed(self, browser: &str, error: &str) -> String {
        match self {
            Language::En => format!("Could not sync {browser}: {error}"),
            Language::Es => format!("No se pudo sincronizar {browser}: {error}"),
        }
    }

    // ── Extensions page ──────────────────────────────────────────────────────
    pub fn extensions_desc(self) -> &'static str {
        match self {
            Language::En => "Install Chrome extensions from an unpacked folder or a .crx file, and enable, disable or remove them.",
            Language::Es => "Instala extensiones de Chrome desde una carpeta descomprimida o un archivo .crx, y actívalas, desactívalas o quítalas.",
        }
    }

    pub fn extensions_note(self) -> &'static str {
        match self {
            Language::En => "Toolbar buttons are not shown. Content scripts and background features work.",
            Language::Es => "Los botones de la barra no se muestran. Los scripts de contenido y las funciones de fondo sí funcionan.",
        }
    }

    pub fn extensions_empty(self) -> &'static str {
        match self {
            Language::En => "No extensions installed.",
            Language::Es => "No hay extensiones instaladas.",
        }
    }

    pub fn extensions_add_folder(self) -> &'static str {
        match self {
            Language::En => "Add folder…",
            Language::Es => "Añadir carpeta…",
        }
    }

    pub fn extensions_add_crx(self) -> &'static str {
        match self {
            Language::En => "Install .crx…",
            Language::Es => "Instalar .crx…",
        }
    }

    pub fn extensions_enabled(self) -> &'static str {
        match self {
            Language::En => "Enabled",
            Language::Es => "Activada",
        }
    }

    pub fn extensions_disabled(self) -> &'static str {
        match self {
            Language::En => "Disabled",
            Language::Es => "Desactivada",
        }
    }

    pub fn extensions_remove(self) -> &'static str {
        match self {
            Language::En => "Remove",
            Language::Es => "Quitar",
        }
    }

    pub fn extensions_toggle_aria(self, name: &str) -> String {
        match self {
            Language::En => format!("Enable {name}"),
            Language::Es => format!("Activar {name}"),
        }
    }

    pub fn extension_installed(self, name: &str) -> String {
        match self {
            Language::En => format!("Extension installed: {name}"),
            Language::Es => format!("Extensión instalada: {name}"),
        }
    }

    pub fn extension_removed(self) -> &'static str {
        match self {
            Language::En => "Extension removed.",
            Language::Es => "Extensión quitada.",
        }
    }

    pub fn extensions_error(self, error: &str) -> String {
        match self {
            Language::En => format!("Could not update extensions: {error}"),
            Language::Es => format!("No se pudieron actualizar las extensiones: {error}"),
        }
    }

    pub fn extension_install_error(self, error: &str) -> String {
        match self {
            Language::En => format!("Could not install the extension: {error}"),
            Language::Es => format!("No se pudo instalar la extensión: {error}"),
        }
    }

    pub fn extensions_dialog_folder(self) -> &'static str {
        match self {
            Language::En => "Choose an unpacked extension folder",
            Language::Es => "Elige una carpeta de extensión descomprimida",
        }
    }

    pub fn extensions_dialog_crx(self) -> &'static str {
        match self {
            Language::En => "Choose a .crx file",
            Language::Es => "Elige un archivo .crx",
        }
    }

    pub fn extensions_dialog_crx_filter(self) -> &'static str {
        match self {
            Language::En => "Chrome extension",
            Language::Es => "Extensión de Chrome",
        }
    }

    // ── Start page background ────────────────────────────────────────────────
    pub fn start_gear(self) -> &'static str {
        match self {
            Language::En => "Change background",
            Language::Es => "Cambiar fondo",
        }
    }

    pub fn start_bg_title(self) -> &'static str {
        match self {
            Language::En => "Background",
            Language::Es => "Fondo",
        }
    }

    pub fn start_bg_colors(self) -> &'static str {
        match self {
            Language::En => "Solid colors",
            Language::Es => "Colores sólidos",
        }
    }

    pub fn start_bg_custom(self) -> &'static str {
        match self {
            Language::En => "Custom color",
            Language::Es => "Color personalizado",
        }
    }

    pub fn start_bg_photo(self) -> &'static str {
        match self {
            Language::En => "Choose photo…",
            Language::Es => "Elegir foto…",
        }
    }

    pub fn start_bg_reset(self) -> &'static str {
        match self {
            Language::En => "Default background",
            Language::Es => "Fondo predeterminado",
        }
    }

    pub fn start_bg_close(self) -> &'static str {
        match self {
            Language::En => "Close",
            Language::Es => "Cerrar",
        }
    }

    pub fn background_dialog_title(self) -> &'static str {
        match self {
            Language::En => "Choose a background photo",
            Language::Es => "Elige una foto de fondo",
        }
    }

    pub fn background_dialog_filter(self) -> &'static str {
        match self {
            Language::En => "Images",
            Language::Es => "Imágenes",
        }
    }

    pub fn background_bad_type(self) -> &'static str {
        match self {
            Language::En => "Choose a PNG, JPG, WebP, GIF or BMP image.",
            Language::Es => "Elige una imagen PNG, JPG, WebP, GIF o BMP.",
        }
    }

    pub fn background_too_large(self) -> &'static str {
        match self {
            Language::En => "The image is too large (maximum 25 MB).",
            Language::Es => "La imagen es demasiado grande (máximo 25 MB).",
        }
    }

    pub fn background_read_error(self) -> &'static str {
        match self {
            Language::En => "Could not read the image.",
            Language::Es => "No se pudo leer la imagen.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_ids_roundtrip_and_default_is_english() {
        assert_eq!(Language::default(), Language::En);
        for language in Language::ALL {
            assert_eq!(Language::from_id(language.id()), Some(language));
        }
        assert_eq!(Language::from_id("EN"), Some(Language::En));
        assert_eq!(Language::from_id("español"), Some(Language::Es));
        assert_eq!(Language::from_id("fr"), None);
    }

    #[test]
    fn adblock_status_pluralizes_spanish() {
        assert_eq!(Language::En.adblock_status(true, 1), "On · 1 blocked");
        assert_eq!(Language::En.adblock_status(true, 12), "On · 12 blocked");
        assert_eq!(Language::En.adblock_status(false, 12), "Off · 12 blocked");
        assert_eq!(Language::Es.adblock_status(true, 1), "Activado · 1 bloqueado");
        assert_eq!(Language::Es.adblock_status(true, 12), "Activado · 12 bloqueados");
        assert_eq!(Language::Es.adblock_status(false, 12), "Desactivado · 12 bloqueados");
    }
}
