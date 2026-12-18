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
    pub fn adblock_status(self, count: u64) -> String {
        match self {
            Language::En => format!("On · {count} blocked"),
            Language::Es => {
                if count == 1 {
                    "Activado · 1 bloqueado".to_string()
                } else {
                    format!("Activado · {count} bloqueados")
                }
            }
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
        assert_eq!(Language::En.adblock_status(1), "On · 1 blocked");
        assert_eq!(Language::En.adblock_status(12), "On · 12 blocked");
        assert_eq!(Language::Es.adblock_status(1), "Activado · 1 bloqueado");
        assert_eq!(Language::Es.adblock_status(12), "Activado · 12 bloqueados");
    }
}
