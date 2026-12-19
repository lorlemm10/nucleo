# Núcleo 0.8.0

This update adds the **built-in Assistant with streaming answers**, brings back the **Google account** panel, gives Núcleo a **dark Chrome-style interface** and turns the New Tab into a **Bento dashboard** with widgets and a quick note. Store installs and extension popups are polished too.

## Highlights

- ✨ **Built-in Assistant with streaming** — the sparkle button at the top right opens a side panel with **Summarize page**, **Key points**, **Translate** and free chat about the page. Answers appear word by word over Server-Sent Events while the rest of the browser stays responsive.
- 🔑 **Free Gemini key or any OpenAI-compatible endpoint** — the first time, the panel asks for a Google Gemini API key (free from Google AI Studio). You can also set `ai_base_url` in `config.txt` for Groq, OpenRouter, a local server, and so on. The key stays on this PC. Without a key, **Summarize page** and **Key points** still work with the local extractive summarizer.
- 🪶 **Lightweight model and short context** — defaults to `gemini-3.5-flash-lite` with reasoning kept to a minimum so answers start fast. Page context is cut strictly to **3,000 characters** of plain text, and chat history to another 3,000. If Google answers 404, 429 or 503 for a model, Núcleo retries with the next model in the fallback chain.
- 🔗 **Google account panel** — the **G** button links your Google profile, shows **Google account linked** when a Google session exists in the Núcleo profile, opens your account page and signs out. Google sites stay signed in until you sign out. Your password is typed only on Google's sign-in page.
- 🌑 **Dark Chrome-style interface** — a new Chrome dark palette across the whole browser: `#202124` shell, `#292A2D` panels, `#35363A` cards, `#3C4043` borders, `#E8EAED` text and `#8AB4F8` accent. Tabs, toolbar, address bar, engine picker, menus, Assistant side panel, account panel, overlays, extension popups, start page, History, Downloads and Settings all match.
- 🧩 **Bento New Tab** — a card grid with **Quick access** (12 most used apps), **Quick note** (auto-saved, up to 1,500 characters, kept in `quick_note.txt`) and **Privacy** (requests blocked this session and protection status). **Edit widgets** shows or hides each card; **Reset** brings all cards back.
- 🛍️ **Store install polish** — the store's “Choose Chrome” promo frame no longer sits on top of **Add to Chrome**, failed installs restore the button label, and `tar.exe` unpacks extension packages without flashing a console window. The store toast uses the new dark palette.

## What changed

### Assistant (`src/ai.rs`, `src/main.rs`, `src/http.rs`, `src/ui.rs`, `src/browser.rs`, `src/config.rs`)

- New `src/ai.rs`: `AiSettings` resolution (saved `config.txt` values first, then `NUCLEO_AI_KEY` / `GEMINI_API_KEY` / `GOOGLE_API_KEY` or `OPENAI_API_KEY`, `NUCLEO_AI_MODEL`, `NUCLEO_AI_BASE_URL` / `OPENAI_BASE_URL`), prompt builders for Summarize, Key points, Translate and Chat in English and Spanish, plain-text page context builder, Gemini native and OpenAI-compatible request bodies, and `SseParser`.
- Default model is `gemini-3.5-flash-lite` on Gemini's native streaming endpoint (`:streamGenerateContent?alt=sse`). Gemini 3.5 Flash-Lite rejects `thinkingBudget: 0` (HTTP 400), so it gets `thinkingLevel: "minimal"`; older models get `thinkingBudget: 0`. Fallback chain: `gemini-2.5-flash-lite`, `gemini-2.5-flash`, `gemini-3.5-flash` when the active model answers 404, 429 or 503.
- Page extraction script `PAGE_TEXT_SCRIPT` runs in the active tab and returns Base64 title, URL, selected text and readable text. It prefers `article`, `main` or `[role="main"]`, strips scripts, styles, forms, navigation, headers, footers, sidebars, hidden nodes, SVG, iframes and buttons, and falls back to full body text on short pages.
- `page_block` cleans and cuts title + URL + selected text + page text strictly to **3,000 characters**, with `[content shortened]` when it cuts. Chat history keeps at most 12 turns, newest first, within a separate 3,000-character budget. Only plain text is sent; HTML tags and control characters are removed.
- Persistent AI worker thread: requests and SSE reading run off the UI thread and report `AssistantDelta` (text fragments), `AssistantFinished` and `AssistantTimeout` events. A watchdog stops a stream after **75 seconds** without new data.
- `src/http.rs`: one shared WinHTTP session per role — a dedicated `AI_SESSION` for the Assistant and a `GENERAL_SESSION` for downloads and suggestions — with a streaming POST callback. The AI session reuses TCP/TLS connections between requests (two requests 28 seconds apart used the same local port in testing).
- The Assistant panel shows quick actions, "Using this page: <title>", streamed answers, a **New chat** button, the offline-summary banner and the key card (**Save key**, **Change key**, **Remove saved key**, link to Google AI Studio). Without a key, Summarize and Key points use a local extractive summarizer (central sentences, prefers the selection); Translate and Chat ask for a key.
- New `config.txt` fields: `ai_api_key`, `ai_model`, `ai_base_url`.

### Google account (`src/account.rs`, `src/ui.rs`, `src/main.rs`)

- Restored the **G** account button and panel: **Sign in with Google** opens Google's sign-in page in a new tab; the linked state is detected from Google session cookies in the WebView2 profile; **Open my account** opens the Google account page; **Sign out** removes the Google session cookies and reloads open web tabs.
- The panel shows the linked state only (no email or avatar).

### Interface, tabs and New Tab (`src/ui.rs`, `src/start_page.rs`, `src/pages.rs`, `src/overlay.rs`, `src/i18n.rs`)

- New dark Chrome palette for the egui chrome and every local page: shell `#202124`, panels `#292A2D`, cards `#35363A`, borders `#3C4043`, text `#E8EAED`, secondary `#9AA0A6`, accent `#8AB4F8`. Address bar placeholder is now "Ask Núcleo AI or type a URL" / "Pregunta a Núcleo IA o escribe una URL".
- Assistant side panel with header, close and new chat buttons, action chips, scrollable conversation, page context line, input and send button.
- Start page redesigned: Bento grid with Quick access, Quick note and Privacy cards, a floating background/settings rail at the bottom-left, and the existing search box, engine chips and background picker. Hero text: "Núcleo AI", "Ask anything." / "Find it faster."
- Quick note saves through IPC into `%APPDATA%\Nucleo\quick_note.txt`; widget visibility (apps, note, privacy) saves into `widgets.txt`, with **Edit widgets** and **Reset**.
- Privacy card shows the session blocked-request counter and whether protection is on or off (the blocker is switched from the toolbar shield or Settings).
- Extension popup layer, suggestions overlay, store toast and internal pages restyled to the dark palette.

### Extensions and store (`src/extensions.rs`)

- The store helper now hides large promo iframes that overlap an install button (the “Choose Chrome” frame on the store), so **Add to Chrome / Get** always receives the click.
- When an install fails, the store toast restores the install button label and re-enables it. The store script uses the new dark palette for its toast.
- `tar.exe` runs with `CREATE_NO_WINDOW`, so unpacking a store package in the background no longer opens a console window.

### Tests and fixes found during testing

- `cargo test` passes **77 tests**, including new tests for Assistant settings and default Gemini model, prompt content and language, Gemini thinking configuration, strict plain-text page context limit, SSE parsing across split chunks for Gemini and OpenAI formats, OpenAI and multimodal content extraction, English/Spanish error mapping, local summaries (central sentences, selection preference, skipping scripts the UI font cannot draw), and the New Tab Bento widgets, rail and note escaping.
- Live checks: a real Gemini request answered "Hello from Nucleo."; a mock SSE stream showed the answer painting word by word; two Assistant requests 28 seconds apart reused the same TCP connection; the account panel opens from the toolbar; the packaged executables report `FileVersion 0.8.0` and `ProductVersion 0.8.0`.
- Fixed during review: the Assistant now uses its own WinHTTP session so suggestions and downloads cannot block streaming, chat history has its own 3,000-character cap, Gemini and OpenAI-compatible streams share one streaming helper, side-panel state no longer leaks, and the build warning was removed.

## Known limits

- Google sign-in and sign-out were checked for the panel, cookie detection and actions, but a full OAuth sign-in on Google's real page was not run end to end in the test environment.
- The API key is stored as plain text in `config.txt` under your Windows user profile. Do not share that file.
- Only the first part of a page (up to 3,000 characters of context) is sent, so long pages are shortened. Local summaries are extractive (they pick sentences from the page); Translate and Chat need Gemini or a custom endpoint.
- Assistant answers depend on the provider, model availability and your quota. Núcleo does not host or run an AI model itself, except the local summarizer.
- WebView2's extension support and Google login limits from 0.7.0 still apply.

## Downloads

| File | Size | Description |
| --- | --- | --- |
| `Nucleo-Setup.exe` | 7.2 MB | Per-user installer. Upgrades 0.7.0 and older in place and keeps your data. |
| `Nucleo-0.8.0-win64.zip` | 3.2 MB | Portable version. Extract and run `nucleo.exe`. |

## Upgrading from 0.7.0

1. Download and run the new `Nucleo-Setup.exe`.
2. Press **Yes**. Close Núcleo first if it is open.
3. Your engine, language, history, bookmarks, searches, downloads, extensions, vault, page theme and start page background are kept. The Assistant starts without a key (local summaries work), and the quick note and widget choices use their defaults until you change them.

## Requirements

- 64-bit Windows 10 or 11.
- Microsoft Edge WebView2 Runtime (included in Windows 11; free for Windows 10).

## SHA-256 checksums

```
f846cafc81644462ab84a77da8edc8de8d041216b4b95df882a60cdfb5448f9f  Nucleo-Setup.exe
b5fb41e16fc60a393c4712bf4cb1a33d989a32c5c13f30a103fec1dbd120415c  Nucleo-0.8.0-win64.zip
```
