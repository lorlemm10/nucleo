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
            Language::En => "Núcleo AI",
            Language::Es => "Núcleo IA",
        }
    }

    pub fn start_headline_first(self) -> &'static str {
        match self {
            Language::En => "Ask anything.",
            Language::Es => "Pregunta lo que quieras.",
        }
    }

    pub fn start_headline_second(self) -> &'static str {
        match self {
            Language::En => "Find it faster.",
            Language::Es => "Encuéntralo más rápido.",
        }
    }

    pub fn start_sub(self) -> &'static str {
        match self {
            Language::En => "Search the web or start with a question. Núcleo keeps ads and trackers out of your way.",
            Language::Es => "Busca en la web o empieza con una pregunta. Núcleo mantiene anuncios y rastreadores fuera de tu camino.",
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
            Language::En => "Quick access",
            Language::Es => "Accesos rápidos",
        }
    }

    // ── New Tab Bento widgets and icon rail ──────────────────────────────────
    pub fn start_note_title(self) -> &'static str {
        match self {
            Language::En => "Quick note",
            Language::Es => "Nota rápida",
        }
    }

    pub fn start_note_placeholder(self) -> &'static str {
        match self {
            Language::En => "New note...",
            Language::Es => "Nueva nota...",
        }
    }

    pub fn start_note_saved(self) -> &'static str {
        match self {
            Language::En => "Saved",
            Language::Es => "Guardado",
        }
    }

    pub fn start_privacy_title(self) -> &'static str {
        match self {
            Language::En => "Privacy",
            Language::Es => "Privacidad",
        }
    }

    pub fn start_blocked_label(self) -> &'static str {
        match self {
            Language::En => "Trackers blocked",
            Language::Es => "Rastreadores bloqueados",
        }
    }

    pub fn start_protection_on(self) -> &'static str {
        match self {
            Language::En => "Protection on",
            Language::Es => "Protección activa",
        }
    }

    pub fn start_protection_off(self) -> &'static str {
        match self {
            Language::En => "Protection off",
            Language::Es => "Protección desactivada",
        }
    }

    pub fn start_edit_widgets(self) -> &'static str {
        match self {
            Language::En => "Edit widgets",
            Language::Es => "Editar widgets",
        }
    }

    pub fn start_widgets_reset(self) -> &'static str {
        match self {
            Language::En => "Reset",
            Language::Es => "Restablecer",
        }
    }

    pub fn start_widget_apps(self) -> &'static str {
        match self {
            Language::En => "Quick access",
            Language::Es => "Accesos rápidos",
        }
    }

    pub fn start_widget_note(self) -> &'static str {
        match self {
            Language::En => "Quick note",
            Language::Es => "Nota rápida",
        }
    }

    pub fn start_widget_privacy(self) -> &'static str {
        match self {
            Language::En => "Privacy",
            Language::Es => "Privacidad",
        }
    }

    pub fn start_rail_label(self) -> &'static str {
        match self {
            Language::En => "Núcleo shortcuts",
            Language::Es => "Accesos de Núcleo",
        }
    }

    /// Label of the highlighted AI button in the browser chrome.
    pub fn assistant(self) -> &'static str {
        match self {
            Language::En => "Assistant",
            Language::Es => "Asistente",
        }
    }

    pub fn assistant_subtitle(self) -> &'static str {
        match self {
            Language::En => "Ask about this page or anything else",
            Language::Es => "Pregunta sobre esta página o lo que quieras",
        }
    }

    pub fn assistant_new_chat(self) -> &'static str {
        match self {
            Language::En => "New chat",
            Language::Es => "Nuevo chat",
        }
    }

    pub fn assistant_welcome_title(self) -> &'static str {
        match self {
            Language::En => "How can I help?",
            Language::Es => "¿En qué te ayudo?",
        }
    }

    pub fn assistant_welcome_body(self) -> &'static str {
        match self {
            Language::En => "I can summarize the page you are viewing, pull out its key points or answer questions about it.",
            Language::Es => "Puedo resumir la página que estás viendo, sacar sus puntos clave o responder preguntas sobre ella.",
        }
    }

    pub fn assistant_summarize(self) -> &'static str {
        match self {
            Language::En => "Summarize page",
            Language::Es => "Resumir página",
        }
    }

    pub fn assistant_key_points(self) -> &'static str {
        match self {
            Language::En => "Key points",
            Language::Es => "Puntos clave",
        }
    }

    pub fn assistant_translate(self) -> &'static str {
        match self {
            Language::En => "Translate",
            Language::Es => "Traducir",
        }
    }

    pub fn assistant_input_placeholder(self) -> &'static str {
        match self {
            Language::En => "Ask about this page…",
            Language::Es => "Pregunta sobre esta página…",
        }
    }

    pub fn assistant_send(self) -> &'static str {
        match self {
            Language::En => "Send",
            Language::Es => "Enviar",
        }
    }

    pub fn assistant_thinking(self) -> &'static str {
        match self {
            Language::En => "Thinking…",
            Language::Es => "Pensando…",
        }
    }

    pub fn assistant_local_note(self) -> &'static str {
        match self {
            Language::En => "Offline summary · Connect Gemini for full AI answers",
            Language::Es => "Resumen local · Conecta Gemini para respuestas completas con IA",
        }
    }

    pub fn assistant_setup_title(self) -> &'static str {
        match self {
            Language::En => "Connect Gemini",
            Language::Es => "Conecta Gemini",
        }
    }

    pub fn assistant_setup_body(self) -> &'static str {
        match self {
            Language::En => "Núcleo uses Google Gemini's free API. Get a free key in Google AI Studio, paste it here and the Assistant works right away. The key stays on this computer.",
            Language::Es => "Núcleo usa la API gratuita de Google Gemini. Consigue una clave gratis en Google AI Studio, pégala aquí y el Asistente funciona al instante. La clave se queda en este equipo.",
        }
    }

    pub fn assistant_get_key(self) -> &'static str {
        match self {
            Language::En => "Get a free key",
            Language::Es => "Conseguir clave gratis",
        }
    }

    pub fn assistant_connect_hint(self) -> &'static str {
        match self {
            Language::En => "Free key at aistudio.google.com/apikey",
            Language::Es => "Clave gratis en aistudio.google.com/apikey",
        }
    }

    pub fn assistant_key_placeholder(self) -> &'static str {
        match self {
            Language::En => "Paste your API key",
            Language::Es => "Pega tu clave API",
        }
    }

    pub fn assistant_save_key(self) -> &'static str {
        match self {
            Language::En => "Save key",
            Language::Es => "Guardar clave",
        }
    }

    pub fn assistant_key_saved(self) -> &'static str {
        match self {
            Language::En => "Gemini connected",
            Language::Es => "Gemini conectado",
        }
    }

    pub fn assistant_change_key(self) -> &'static str {
        match self {
            Language::En => "Change key",
            Language::Es => "Cambiar clave",
        }
    }

    pub fn assistant_key_required(self) -> &'static str {
        match self {
            Language::En => "Paste a valid API key first.",
            Language::Es => "Pega primero una clave API válida.",
        }
    }

    pub fn assistant_remove_key(self) -> &'static str {
        match self {
            Language::En => "Remove saved key",
            Language::Es => "Quitar clave guardada",
        }
    }

    pub fn assistant_timeout(self) -> &'static str {
        match self {
            Language::En => "The request took too long. Check your connection and try again.",
            Language::Es => "La solicitud tardó demasiado. Revisa tu conexión e inténtalo de nuevo.",
        }
    }

    pub fn assistant_no_page(self) -> &'static str {
        match self {
            Language::En => "Open a web page to summarize it.",
            Language::Es => "Abre una página web para resumirla.",
        }
    }

    pub fn assistant_too_short(self) -> &'static str {
        match self {
            Language::En => "This page does not have enough readable text to summarize.",
            Language::Es => "Esta página no tiene suficiente texto legible para resumir.",
        }
    }

    pub fn assistant_connect_for_ai(self) -> &'static str {
        match self {
            Language::En => "Connect Gemini to translate pages and chat with AI. You can get a free key in Google AI Studio.",
            Language::Es => "Conecta Gemini para traducir páginas y chatear con IA. Puedes conseguir una clave gratis en Google AI Studio.",
        }
    }

    pub fn assistant_cancel(self) -> &'static str {
        match self {
            Language::En => "Cancel",
            Language::Es => "Cancelar",
        }
    }

    pub fn assistant_error_title(self) -> &'static str {
        match self {
            Language::En => "Could not get an answer",
            Language::Es => "No se pudo obtener respuesta",
        }
    }

    pub fn assistant_context(self, title: &str) -> String {
        match self {
            Language::En => format!("Using this page: {title}"),
            Language::Es => format!("Usando esta página: {title}"),
        }
    }

    // ── Account panel ────────────────────────────────────────────────────────
    pub fn account_title(self) -> &'static str {
        match self {
            Language::En => "Google account",
            Language::Es => "Cuenta de Google",
        }
    }

    pub fn account_desc(self) -> &'static str {
        match self {
            Language::En => "Link your Google account to keep Gmail, YouTube and other Google sites signed in in Núcleo.",
            Language::Es => "Vincula tu cuenta de Google para mantener Gmail, YouTube y otras webs de Google con la sesión iniciada en Núcleo.",
        }
    }

    pub fn account_sign_in(self) -> &'static str {
        match self {
            Language::En => "Sign in with Google",
            Language::Es => "Iniciar sesión con Google",
        }
    }

    pub fn account_linked(self) -> &'static str {
        match self {
            Language::En => "Google account linked",
            Language::Es => "Cuenta de Google vinculada",
        }
    }

    pub fn account_linked_desc(self) -> &'static str {
        match self {
            Language::En => "Google sites stay signed in in this browser profile until you sign out.",
            Language::Es => "Las webs de Google mantienen la sesión iniciada en este perfil hasta que cierres sesión.",
        }
    }

    pub fn account_open(self) -> &'static str {
        match self {
            Language::En => "Open my account",
            Language::Es => "Abrir mi cuenta",
        }
    }

    pub fn account_sign_out(self) -> &'static str {
        match self {
            Language::En => "Sign out",
            Language::Es => "Cerrar sesión",
        }
    }

    pub fn account_note(self) -> &'static str {
        match self {
            Language::En => "Núcleo opens Google's own sign-in page. Your password is typed on Google's page and is never seen by Núcleo.",
            Language::Es => "Núcleo abre la página de inicio de sesión de Google. Tu contraseña se escribe en la página de Google y Núcleo nunca la ve.",
        }
    }

    pub fn favorites(self) -> &'static str {
        match self {
            Language::En => "Favorites",
            Language::Es => "Favoritos",
        }
    }

    pub fn favorites_empty(self) -> &'static str {
        match self {
            Language::En => "No favorites yet",
            Language::Es => "Aún no hay favoritos",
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
            Language::En => "Import history, open sessions (cookies), saved passwords and personal data (autofill values and addresses) from Chrome, Edge, Brave and Firefox.",
            Language::Es => "Importa historial, sesiones abiertas (cookies), contraseñas guardadas y datos personales (autocompletado y direcciones) de Chrome, Edge, Brave y Firefox.",
        }
    }

    pub fn sync_note(self) -> &'static str {
        match self {
            Language::En => "Núcleo reads a copy of each browser's data, so you can keep those browsers open. Cookies and passwords protected by app-bound encryption (newer Chrome, Edge and Brave) and Firefox profiles with a primary password are skipped and reported.",
            Language::Es => "Núcleo lee una copia de los datos de cada navegador, así que puedes mantenerlos abiertos. Las cookies y contraseñas con cifrado vinculado al navegador (Chrome, Edge y Brave recientes) y los perfiles de Firefox con contraseña principal se omiten y se informan.",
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

    #[allow(clippy::too_many_arguments)]
    pub fn sync_result(
        self,
        browser: &str,
        history: usize,
        bookmarks: usize,
        searches: usize,
        cookies: usize,
        logins: usize,
        personal: usize,
        cookies_skipped: usize,
        logins_skipped: usize,
    ) -> String {
        match self {
            Language::En => {
                let base = format!(
                    "Synced {browser}: +{history} history, +{bookmarks} bookmarks, +{searches} searches, {cookies} cookies, +{logins} passwords, +{personal} personal data."
                );
                if cookies_skipped == 0 && logins_skipped == 0 {
                    base
                } else {
                    format!(
                        "{base} Skipped: {cookies_skipped} cookies, {logins_skipped} passwords (protected or unreadable)."
                    )
                }
            }
            Language::Es => {
                let base = format!(
                    "Sincronizado {browser}: +{history} historial, +{bookmarks} marcadores, +{searches} búsquedas, {cookies} cookies, +{logins} contraseñas, +{personal} datos personales."
                );
                if cookies_skipped == 0 && logins_skipped == 0 {
                    base
                } else {
                    format!(
                        "{base} Omitidos: {cookies_skipped} cookies, {logins_skipped} contraseñas (protegidos o ilegibles)."
                    )
                }
            }
        }
    }

    pub fn sync_import_csv(self) -> &'static str {
        match self {
            Language::En => "Import passwords (.csv)",
            Language::Es => "Importar contraseñas (.csv)",
        }
    }

    pub fn sync_import_sessions(self) -> &'static str {
        match self {
            Language::En => "Import sessions (.json)",
            Language::Es => "Importar sesiones (.json)",
        }
    }

    pub fn sync_csv_dialog_title(self) -> &'static str {
        match self {
            Language::En => "Choose a passwords CSV file",
            Language::Es => "Elige un archivo CSV de contraseñas",
        }
    }

    pub fn sync_csv_filter(self) -> &'static str {
        match self {
            Language::En => "CSV file",
            Language::Es => "Archivo CSV",
        }
    }

    pub fn sync_json_dialog_title(self) -> &'static str {
        match self {
            Language::En => "Choose a cookies JSON file",
            Language::Es => "Elige un archivo JSON de cookies",
        }
    }

    pub fn sync_json_filter(self) -> &'static str {
        match self {
            Language::En => "JSON file",
            Language::Es => "Archivo JSON",
        }
    }

    pub fn csv_import_result(self, added: usize, skipped: usize) -> String {
        match self {
            Language::En => format!(
                "Passwords imported from CSV: {added} added or updated, {skipped} skipped (duplicates or invalid)."
            ),
            Language::Es => format!(
                "Contraseñas importadas desde CSV: {added} añadidas o actualizadas, {skipped} omitidas (duplicadas o no válidas)."
            ),
        }
    }

    pub fn csv_import_error(self, error: &str) -> String {
        match self {
            Language::En => format!("Could not import the CSV: {error}"),
            Language::Es => format!("No se pudo importar el CSV: {error}"),
        }
    }

    pub fn sessions_import_result(self, imported: usize, skipped: usize) -> String {
        match self {
            Language::En => format!(
                "Sessions imported: {imported} cookies added, {skipped} skipped."
            ),
            Language::Es => format!(
                "Sesiones importadas: {imported} cookies añadidas, {skipped} omitidas."
            ),
        }
    }

    pub fn sessions_import_error(self, error: &str) -> String {
        match self {
            Language::En => format!("Could not import the sessions: {error}"),
            Language::Es => format!("No se pudieron importar las sesiones: {error}"),
        }
    }

    pub fn import_file_error(self, error: &str) -> String {
        match self {
            Language::En => format!("Could not read the file: {error}"),
            Language::Es => format!("No se pudo leer el archivo: {error}"),
        }
    }

    pub fn import_file_too_large(self) -> &'static str {
        match self {
            Language::En => "file too large (maximum 20 MB)",
            Language::Es => "archivo demasiado grande (máximo 20 MB)",
        }
    }

    pub fn sessions_invalid_json(self) -> &'static str {
        match self {
            Language::En => "The file is not valid JSON.",
            Language::Es => "El archivo no es un JSON válido.",
        }
    }

    pub fn sessions_no_cookie_list(self) -> &'static str {
        match self {
            Language::En => "The file does not contain a cookie list.",
            Language::Es => "El archivo no contiene una lista de cookies.",
        }
    }

    pub fn sync_failed(self, browser: &str, error: &str) -> String {
        match self {
            Language::En => format!("Could not sync {browser}: {error}"),
            Language::Es => format!("No se pudo sincronizar {browser}: {error}"),
        }
    }

    pub fn sync_warning(self, error: &str) -> String {
        match self {
            Language::En => format!("Some data could not be read: {error}"),
            Language::Es => format!("No se pudieron leer algunos datos: {error}"),
        }
    }

    // ── Extensions page ──────────────────────────────────────────────────────
    pub fn extensions_desc(self) -> &'static str {
        match self {
            Language::En => "Install extensions directly from the Chrome Web Store or Edge Add-ons, or from an unpacked folder or .crx file, and enable, disable or remove them.",
            Language::Es => "Instala extensiones directamente desde Chrome Web Store o Edge Add-ons, o desde una carpeta descomprimida o un archivo .crx, y actívalas, desactívalas o quítalas.",
        }
    }

    pub fn extensions_note(self) -> &'static str {
        match self {
            Language::En => "Open an extension page in the Chrome Web Store or Edge Add-ons and press the puzzle button next to the address bar to install it directly. Extensions can be pinned, configured and removed from that panel. Content scripts and background features work; pinned buttons open the extension popup or settings page.",
            Language::Es => "Abre la página de una extensión en Chrome Web Store o Edge Add-ons y pulsa el botón de puzzle junto a la barra de dirección para instalarla directamente. Las extensiones se pueden fijar, configurar y quitar desde ese panel. Los scripts de contenido y las funciones de fondo funcionan; los botones fijados abren la ventana o la página de ajustes de la extensión.",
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
            Language::En => "Settings and background",
            Language::Es => "Configuración y fondo",
        }
    }

    pub fn start_open_settings(self) -> &'static str {
        match self {
            Language::En => "Open Núcleo settings",
            Language::Es => "Abrir ajustes de Núcleo",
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

    // ── Page theme ───────────────────────────────────────────────────────────
    pub fn settings_page_theme(self) -> &'static str {
        match self {
            Language::En => "Page theme",
            Language::Es => "Tema de las páginas",
        }
    }

    pub fn settings_page_theme_desc(self) -> &'static str {
        match self {
            Language::En => "Force every page, including Gmail and GitHub, to light or dark. Automatic follows each site.",
            Language::Es => "Fuerza todas las páginas, como Gmail o GitHub, a modo claro u oscuro. Automático sigue el tema de cada sitio.",
        }
    }

    pub fn theme_auto(self) -> &'static str {
        match self {
            Language::En => "Automatic",
            Language::Es => "Automático",
        }
    }

    pub fn theme_light(self) -> &'static str {
        match self {
            Language::En => "Light",
            Language::Es => "Claro",
        }
    }

    pub fn theme_dark(self) -> &'static str {
        match self {
            Language::En => "Dark",
            Language::Es => "Oscuro",
        }
    }

    // ── Vault tab ────────────────────────────────────────────────────────────
    pub fn settings_tab_vault(self) -> &'static str {
        match self {
            Language::En => "Passwords & data",
            Language::Es => "Contraseñas y datos",
        }
    }

    pub fn vault_title(self) -> &'static str {
        match self {
            Language::En => "Passwords and personal data",
            Language::Es => "Contraseñas y datos personales",
        }
    }

    pub fn vault_desc(self) -> &'static str {
        match self {
            Language::En => "Passwords, autofill values and addresses imported from other browsers. They are stored encrypted on this PC and offered on matching sites.",
            Language::Es => "Contraseñas, datos de autocompletado y direcciones importados de otros navegadores. Se guardan cifrados en este PC y se ofrecen en los sitios que coinciden.",
        }
    }

    pub fn vault_logins(self) -> &'static str {
        match self {
            Language::En => "Saved passwords",
            Language::Es => "Contraseñas guardadas",
        }
    }

    pub fn vault_personal(self) -> &'static str {
        match self {
            Language::En => "Personal data",
            Language::Es => "Datos personales",
        }
    }

    pub fn vault_empty(self) -> &'static str {
        match self {
            Language::En => "No imported passwords or personal data yet. Use Sync data to import them from browsers or CSV/JSON files.",
            Language::Es => "Aún no hay contraseñas ni datos personales importados. Usa Sincronizar datos para importarlos de navegadores o archivos CSV/JSON.",
        }
    }

    pub fn vault_type_password(self) -> &'static str {
        match self {
            Language::En => "Password",
            Language::Es => "Contraseña",
        }
    }

    pub fn vault_type_email(self) -> &'static str {
        match self {
            Language::En => "Email",
            Language::Es => "Correo",
        }
    }

    pub fn vault_type_phone(self) -> &'static str {
        match self {
            Language::En => "Phone",
            Language::Es => "Teléfono",
        }
    }

    pub fn vault_type_name(self) -> &'static str {
        match self {
            Language::En => "Name",
            Language::Es => "Nombre",
        }
    }

    pub fn vault_type_address(self) -> &'static str {
        match self {
            Language::En => "Address",
            Language::Es => "Dirección",
        }
    }

    pub fn vault_type_zip(self) -> &'static str {
        match self {
            Language::En => "ZIP code",
            Language::Es => "Código postal",
        }
    }

    pub fn vault_type_city(self) -> &'static str {
        match self {
            Language::En => "City",
            Language::Es => "Ciudad",
        }
    }

    pub fn vault_type_country(self) -> &'static str {
        match self {
            Language::En => "Country",
            Language::Es => "País",
        }
    }

    pub fn vault_type_state(self) -> &'static str {
        match self {
            Language::En => "State / Province",
            Language::Es => "Provincia / Estado",
        }
    }

    /// Human label for a personal-data entry: "Email", "Phone", "Address"…
    pub fn vault_kind(self, label: &str, value: &str) -> String {
        let lower = label.trim().to_lowercase();
        let value = value.trim();
        let is_email = value.contains('@') && value.contains('.') && !value.contains(' ');
        let is_phone = !is_email
            && value.len() >= 7
            && value
                .chars()
                .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-' | ' ' | '(' | ')' | '.'));
        if is_email || lower.contains("email") || lower.contains("correo") || lower == "identifier" {
            return self.vault_type_email().to_string();
        }
        if is_phone
            || lower.contains("phone")
            || lower.contains("tel")
            || lower.contains("mobile")
            || lower.contains("celular")
        {
            return self.vault_type_phone().to_string();
        }
        if lower.contains("zip") || lower.contains("postal") || lower == "cp" || lower.contains("código postal") {
            return self.vault_type_zip().to_string();
        }
        if lower.contains("city") || lower.contains("ciudad") || lower.contains("town") || lower.contains("localidad") {
            return self.vault_type_city().to_string();
        }
        if lower.contains("country") || lower.contains("país") || lower.contains("pais") {
            return self.vault_type_country().to_string();
        }
        if lower.contains("state") || lower.contains("province") || lower.contains("region") || lower.contains("provincia") || lower.contains("estado") {
            return self.vault_type_state().to_string();
        }
        if lower.contains("addr") || lower.contains("street") || lower.contains("direcci") || lower.contains("calle") {
            return self.vault_type_address().to_string();
        }
        if lower.contains("name") || lower.contains("nombre") || lower.contains("given") || lower.contains("family") || lower.contains("apellido") {
            return self.vault_type_name().to_string();
        }
        let trimmed = label.trim();
        if trimmed.is_empty() {
            self.vault_type_address().to_string()
        } else if matches!(trimmed, "data" | "datos") {
            self.vault_type_address().to_string()
        } else {
            trimmed.to_string()
        }
    }

    pub fn vault_url_label(self) -> &'static str {
        match self {
            Language::En => "URL",
            Language::Es => "URL",
        }
    }

    pub fn vault_user_label(self) -> &'static str {
        match self {
            Language::En => "User",
            Language::Es => "Usuario",
        }
    }

    pub fn vault_origin_label(self) -> &'static str {
        match self {
            Language::En => "Source",
            Language::Es => "Origen",
        }
    }

    pub fn vault_no_url(self) -> &'static str {
        match self {
            Language::En => "No URL (autofill value)",
            Language::Es => "Sin URL (dato de autocompletado)",
        }
    }

    pub fn vault_show(self) -> &'static str {
        match self {
            Language::En => "Show",
            Language::Es => "Mostrar",
        }
    }

    pub fn vault_hide(self) -> &'static str {
        match self {
            Language::En => "Hide",
            Language::Es => "Ocultar",
        }
    }

    pub fn vault_delete(self) -> &'static str {
        match self {
            Language::En => "Delete",
            Language::Es => "Eliminar",
        }
    }

    pub fn vault_clear(self) -> &'static str {
        match self {
            Language::En => "Delete all",
            Language::Es => "Eliminar todo",
        }
    }

    pub fn vault_no_username(self) -> &'static str {
        match self {
            Language::En => "(no username)",
            Language::Es => "(sin usuario)",
        }
    }

    pub fn vault_fill_note(self) -> &'static str {
        match self {
            Language::En => "On sites with a saved password, Núcleo shows a 'Fill with Núcleo' button. Nothing is filled until you click it.",
            Language::Es => "En sitios con una contraseña guardada, Núcleo muestra un botón 'Rellenar con Núcleo'. No se rellena nada hasta que lo pulsas.",
        }
    }

    // ── Extensions panel ─────────────────────────────────────────────────────
    pub fn extensions_panel_title(self) -> &'static str {
        match self {
            Language::En => "Extensions",
            Language::Es => "Extensiones",
        }
    }

    pub fn extensions_pin(self) -> &'static str {
        match self {
            Language::En => "Pin",
            Language::Es => "Fijar",
        }
    }

    pub fn extensions_unpin(self) -> &'static str {
        match self {
            Language::En => "Unpin",
            Language::Es => "Desfijar",
        }
    }

    pub fn extensions_configure(self) -> &'static str {
        match self {
            Language::En => "Configure",
            Language::Es => "Configurar",
        }
    }

    pub fn extensions_uninstall(self) -> &'static str {
        match self {
            Language::En => "Uninstall",
            Language::Es => "Desinstalar",
        }
    }

    pub fn extensions_install_store(self, store: &str) -> String {
        match self {
            Language::En => format!("Install from {store}"),
            Language::Es => format!("Instalar desde {store}"),
        }
    }

    pub fn extensions_install(self) -> &'static str {
        match self {
            Language::En => "Install",
            Language::Es => "Instalar",
        }
    }

    pub fn extensions_store_desc(self) -> &'static str {
        match self {
            Language::En => "This page is in a supported store. Press Install to download and add the extension directly, with no folder or .crx file.",
            Language::Es => "Esta página es de una tienda compatible. Pulsa Instalar para descargar y añadir la extensión directamente, sin carpeta ni archivo .crx.",
        }
    }

    pub fn extensions_panel_empty(self) -> &'static str {
        match self {
            Language::En => "No extensions installed. Open a Chrome Web Store or Edge Add-ons page to install one.",
            Language::Es => "No hay extensiones instaladas. Abre una página de Chrome Web Store o Edge Add-ons para instalar una.",
        }
    }

    pub fn extensions_manage(self) -> &'static str {
        match self {
            Language::En => "Manage extensions",
            Language::Es => "Administrar extensiones",
        }
    }

    pub fn extensions_more(self, count: usize) -> String {
        match self {
            Language::En => format!("+{count} more in Settings"),
            Language::Es => format!("+{count} más en Configuración"),
        }
    }

    pub fn extensions_close_menu(self) -> &'static str {
        match self {
            Language::En => "Close extensions menu",
            Language::Es => "Cerrar menú de extensiones",
        }
    }

    pub fn store_installing(self) -> &'static str {
        match self {
            Language::En => "Installing extension in Núcleo…",
            Language::Es => "Instalando extensión en Núcleo…",
        }
    }

    pub fn store_install_button(self) -> &'static str {
        match self {
            Language::En => "Install in Núcleo",
            Language::Es => "Instalar en Núcleo",
        }
    }

    pub fn extensions_installed(self) -> &'static str {
        match self {
            Language::En => "Installed",
            Language::Es => "Instalada",
        }
    }

    pub fn extensions_installing(self) -> &'static str {
        match self {
            Language::En => "Installing…",
            Language::Es => "Instalando…",
        }
    }

    pub fn extensions_close(self) -> &'static str {
        match self {
            Language::En => "Close",
            Language::Es => "Cerrar",
        }
    }

    /// Title of the custom uninstall confirmation; `{name}` is replaced by the
    /// extension name in the page script.
    pub fn extensions_confirm_title_template(self) -> &'static str {
        match self {
            Language::En => "Uninstall {name}?",
            Language::Es => "¿Desinstalar {name}?",
        }
    }

    pub fn extensions_confirm_text(self) -> &'static str {
        match self {
            Language::En => "This extension and its local data will be removed from Núcleo. This cannot be undone.",
            Language::Es => "Esta extensión y sus datos locales se eliminarán de Núcleo. Esta acción no se puede deshacer.",
        }
    }

    pub fn extensions_confirm_yes(self) -> &'static str {
        match self {
            Language::En => "Uninstall",
            Language::Es => "Desinstalar",
        }
    }

    pub fn extensions_confirm_no(self) -> &'static str {
        match self {
            Language::En => "Cancel",
            Language::Es => "Cancelar",
        }
    }

    pub fn extension_already_installed(self, name: &str) -> String {
        match self {
            Language::En => format!("{name} is already installed."),
            Language::Es => format!("{name} ya está instalada."),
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
