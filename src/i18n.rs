use crate::settings::Lang;
/// Tiny string table. English is the source; IT mirrors the original app's
/// second language, DE/FR are additions. Unknown keys fall back to English.
pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let (en, it, de, fr) = match key {
        "home" => ("Home", "Home", "Start", "Accueil"),
        "audio" => ("Audio", "Audio", "Audio", "Audio"),
        "widgets" => ("Widgets", "Widget", "Widgets", "Widgets"),
        "system" => ("System", "Sistema", "System", "Système"),
        "messages" => ("Messages", "Messaggi", "Nachrichten", "Messages"),
        "phone" => ("Phone", "Telefono", "Telefon", "Téléphone"),
        "notifications" => (
            "Notifications",
            "Notifiche",
            "Mitteilungen",
            "Notifications",
        ),
        "shelf" => ("Shelf", "Ripiano", "Ablage", "Étagère"),
        "now_playing" => (
            "Now Playing",
            "In riproduzione",
            "Läuft gerade",
            "Lecture en cours",
        ),
        "nothing_playing" => (
            "Nothing playing",
            "Nessuna riproduzione",
            "Nichts läuft",
            "Rien en cours",
        ),
        "settings" => ("Settings", "Impostazioni", "Einstellungen", "Réglages"),
        "quit" => ("Quit", "Esci", "Beenden", "Quitter"),
        "clear_all" => (
            "Clear all",
            "Cancella tutto",
            "Alle löschen",
            "Tout effacer",
        ),
        "dismiss" => ("Dismiss", "Ignora", "Verwerfen", "Ignorer"),
        "copy" => ("Copy", "Copia", "Kopieren", "Copier"),
        "mute_app" => (
            "Mute pop-ups",
            "Silenzia popup",
            "Pop-ups stumm",
            "Masquer les pop-ups",
        ),
        "join" => ("Join", "Partecipa", "Beitreten", "Rejoindre"),
        "timer" => ("Timer", "Timer", "Timer", "Minuteur"),
        "pomodoro" => ("Pomodoro", "Pomodoro", "Pomodoro", "Pomodoro"),
        "break" => ("Break", "Pausa", "Pause", "Pause"),
        "start" => ("Start", "Avvia", "Start", "Démarrer"),
        "pause" => ("Pause", "Pausa", "Pause", "Pause"),
        "reset" => ("Reset", "Azzera", "Zurücksetzen", "Réinitialiser"),
        "weather" => ("Weather", "Meteo", "Wetter", "Météo"),
        "calendar" => ("Calendar", "Calendario", "Kalender", "Calendrier"),
        "no_events" => (
            "No upcoming events",
            "Nessun evento",
            "Keine Termine",
            "Aucun événement",
        ),
        "drop_files" => (
            "Drop files here",
            "Trascina i file qui",
            "Dateien hier ablegen",
            "Déposez des fichiers",
        ),
        "volume" => ("Volume", "Volume", "Lautstärke", "Volume"),
        "brightness" => ("Brightness", "Luminosità", "Helligkeit", "Luminosité"),
        "battery" => ("Battery", "Batteria", "Akku", "Batterie"),
        "charging" => ("Charging", "In carica", "Lädt", "En charge"),
        "lock" => ("Lock screen", "Blocca schermo", "Sperren", "Verrouiller"),
        "display_off" => (
            "Display off",
            "Schermo spento",
            "Bildschirm aus",
            "Éteindre l'écran",
        ),
        "dark_mode" => ("Dark mode", "Modalità scura", "Dunkelmodus", "Mode sombre"),
        "screenshot" => ("Screenshot", "Screenshot", "Screenshot", "Capture"),
        "permissions" => ("Permissions", "Permessi", "Berechtigungen", "Autorisations"),
        "empty" => (
            "Nothing here yet",
            "Ancora vuoto",
            "Noch leer",
            "Rien pour l'instant",
        ),
        _ => (key, key, key, key),
    };
    // Leak-free: all arms are 'static except the fallback key, which callers
    // only pass as string literals.
    match lang {
        Lang::En => en,
        Lang::It => it,
        Lang::De => de,
        Lang::Fr => fr,
    }
}
