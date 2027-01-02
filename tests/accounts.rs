//! The accounts and how the tablet syncs, changed on the tablet itself.

mod device;

use aperio_remarkable::screen::{Act, Block, Screen};
use chrono::NaiveDate;
use device::{body, does, taken, value, Device};

const TODAY: NaiveDate = NaiveDate::from_ymd_opt(2026, 6, 18).unwrap();

/// The id of the field called `label`.
fn field(screen: &Screen, label: &str) -> String {
    let id = screen.body.iter().find_map(|block| match block {
        Block::Field { id, label: one, .. } if one == label => Some(id.clone()),
        _ => None,
    });
    id.unwrap_or_else(|| panic!("{label}: {screen:?}"))
}

fn says(screen: &Screen, said: &str) -> bool {
    body(screen).iter().any(|line| line.contains(said))
}

#[test]
fn an_account_is_added_changed_and_removed() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenSettings);
    let accounts = device.press("Konten");
    assert_eq!(accounts.name, "settings/accounts");
    assert_eq!(value(&accounts, "Local"), "Lokal");

    let new = device.press("Konto hinzufügen");
    assert_eq!(new.name, "settings/accounts/new");
    // What signs in on a page is not among them, and is named.
    assert!(does(&new, "Cisco Webex").is_none() && says(&new, "Cisco Webex"));
    let new = device.press("Todoist");
    assert_eq!(taken(&new, "Typ"), ["Todoist"]);
    let new = device.press("CalDAV (iCloud, Nextcloud, …)");
    let server = field(&new, "Server-Adresse");

    // Refused, and what was typed is still there.
    let typed = [(&*server, "http://127.0.0.1:1/dav")];
    let refused = device.type_and_press(&typed, "Konto hinzufügen");
    let no_name = "Bitte gib einen Anzeigenamen ein.";
    assert_eq!(refused.notice.as_deref(), Some(no_name));
    assert_eq!(value(&refused, "Server-Adresse"), "http://127.0.0.1:1/dav");
    let typed = [
        ("name", "Mine"),
        (&*field(&new, "Benutzername"), "me"),
        (&*field(&new, "Passwort"), "secret"),
    ];
    let tried = device.type_and_press(&typed, "Verbindung prüfen");
    assert_eq!(tried.name, "settings/accounts/new");
    assert!(tried.notice.unwrap().starts_with("Das hat nicht geklappt"));

    // The first one with contacts comes with a notice, and that only once.
    let notice = device.press("Konto hinzufügen");
    assert_eq!(notice.notice.as_deref(), Some("Mine hinzugefügt."));
    assert_eq!(notice.title, "Hinweis zum Datenschutz");
    assert!(!says(&notice, "Cache leeren"));
    let accounts = device.press("Verstanden");
    assert_eq!(accounts.name, "settings/accounts");

    // The password is not shown, and another name leaves it alone.
    let mine = device.press("Mine");
    assert_eq!(mine.title, "Mine");
    assert_eq!(value(&mine, "Passwort"), "");
    let asks = device.type_and_tap(&[("name", "Other")], Act::Back);
    assert_eq!(asks.title, "Änderungen verwerfen?");
    let mine = device.press("Weiter bearbeiten");
    assert_eq!(value(&mine, "Anzeigename"), "Other");
    let accounts = device.press("Speichern");
    assert_eq!(accounts.name, "settings/accounts", "{accounts:?}");
    assert!(does(&accounts, "Mine").is_none());

    device.press("Other");
    let asks = device.press("Konto „Other“ löschen");
    assert_eq!(asks.title, "Konto entfernen");
    let other = device.press("Abbrechen");
    assert_eq!(other.title, "Other");
    device.press("Konto „Other“ löschen");
    let accounts = device.press("Entfernen");
    assert!(does(&accounts, "Other").is_none(), "{accounts:?}");
    assert_eq!(device.tap(Act::Back).name, "settings");
}

/// Before the first password is kept where others could read it, and not after that.
#[test]
fn a_tablet_that_does_not_encrypt_asks_before_it_keeps_a_password() {
    let add = |device: &mut Device, name: &str| {
        device.tap(Act::OpenAccounts);
        device.press("Konto hinzufügen");
        let new = device.press("CalDAV (iCloud, Nextcloud, …)");
        let typed = [
            ("name", name),
            (&*field(&new, "Server-Adresse"), "http://127.0.0.1:1/dav"),
            (&*field(&new, "Benutzername"), "me"),
            (&*field(&new, "Passwort"), "secret"),
        ];
        device.type_and_press(&typed, "Konto hinzufügen")
    };
    let mut device = Device::empty("reMarkable 2.0");
    let asks = add(&mut device, "Mine");
    assert_eq!(asks.title, "Passwörter auf diesem Tablet speichern?");
    let form = device.press("Abbrechen");
    assert_eq!(value(&form, "Anzeigename"), "Mine");
    // Whoever said yes is not asked again where nothing was kept yet.
    device.type_and_press(&[("name", "")], "Konto hinzufügen");
    let refused = device.press("Hier speichern");
    assert!(refused.notice.is_some());
    let added = device.type_and_press(&[("name", "Mine")], "Konto hinzufügen");
    assert_eq!(added.notice.as_deref(), Some("Mine hinzugefügt."));
    device.press("Verstanden");
    let second = add(&mut device, "Other");
    assert_eq!(second.notice.as_deref(), Some("Other hinzugefügt."));

    let added = add(&mut Device::empty("reMarkable Ferrari"), "Mine");
    assert_eq!(added.notice.as_deref(), Some("Mine hinzugefügt."));
}

/// The built-in one has a name and nothing else.
#[test]
fn an_account_without_a_form_is_renamed() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenAccounts);
    let local = device.press("Local");
    assert!(does(&local, "Konto „Local“ löschen").is_none());
    assert!(does(&local, "Verbindung prüfen").is_none());
    let accounts = device.type_and_press(&[("name", "Here")], "Speichern");
    assert_eq!(value(&accounts, "Here"), "Lokal");
}

/// Let it sync through the folder `place`.
fn join(device: &mut Device, place: &str, passphrase: &str) -> Screen {
    device.tap(Act::OpenSyncing);
    device.press("Dem Abgleich beitreten");
    let join = device.tap(Act::TakeKind {
        kind: "local".into(),
    });
    let path = join.body.iter().find_map(|block| match block {
        Block::Field { id, .. } if id.starts_with("form.") => Some(id.clone()),
        _ => None,
    });
    let typed = [(&*path.unwrap(), place), ("passphrase", passphrase)];
    device.type_and_press(&typed, "Dieses Ziel verbinden")
}

#[test]
fn how_it_syncs_is_changed_here() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path().to_str().unwrap();
    let (mut device, _) = Device::new(TODAY);
    let begun = join(&mut device, place, "");
    let said = "Neuen Datensatz auf diesem Ziel angelegt.";
    assert_eq!(begun.notice.as_deref(), Some(said));
    device.tap(Act::OpenSettings);
    let sync = device.press("Synchronisierung");
    assert_eq!(sync.name, "settings/sync");
    assert!(says(&sync, "Noch kein Abgleich durchgeführt."));
    assert_eq!(value(&sync, "Synchronisationsziel"), "Local");
    assert_eq!(value(&sync, ENCRYPTION), "aus");
    let sync = device.press("Jetzt synchronisieren");
    assert!(says(&sync, "Letzter erfolgreicher Abgleich: "));

    // What it is called, on the list of those that take part.
    let devices = device.press("Geräte");
    assert_eq!(devices.name, "settings/sync/devices");
    assert_eq!(value(&devices, "Gerätename"), "reMarkable");
    let typed = [("device_name", "Mein Tablet")];
    let devices = device.type_and_press(&typed, "Gerätenamen speichern");
    let said = "Gerätename gespeichert: Mein Tablet.";
    assert_eq!(devices.notice.as_deref(), Some(said));
    assert!(says(&devices, "# Mein Tablet"));
    assert!(does(&devices, "Mein Tablet entfernen").is_none());
    assert_eq!(device.tap(Act::Back).name, "settings/sync");

    // Encrypted, with another passphrase, and no longer.
    device.press(ENCRYPTION);
    let none = device.press("Verschlüsselung aktivieren");
    let said = "Bitte zuerst eine Passphrase wählen.";
    assert_eq!(none.notice.as_deref(), Some(said));
    let asks = device.type_and_press(&[("first", "sesame")], "Verschlüsselung aktivieren");
    assert_eq!(asks.name, "settings/sync/encryption/question");
    device.press("Verschlüsselung aktivieren");
    let typed = [("old", "sesam"), ("new", "open")];
    let wrong = device.type_and_press(&typed, "Passphrase ändern");
    let said = "Die aktuelle Passphrase ist nicht korrekt.";
    assert_eq!(wrong.notice.as_deref(), Some(said));
    let changed = device.type_and_press(&[("old", "sesame")], "Passphrase ändern");
    let said = "Passphrase wurde geändert.";
    assert_eq!(changed.notice.as_deref(), Some(said));
    // What was typed for it is gone with it.
    assert_eq!(value(&changed, "Neue Passphrase"), "");
    assert_eq!(value(&device.tap(Act::Back), ENCRYPTION), "aktiv");
    device.press(ENCRYPTION);
    device.type_and_press(&[("old", "open")], "Verschlüsselung deaktivieren");
    device.press("Verschlüsselung deaktivieren");
    assert_eq!(value(&device.tap(Act::Back), ENCRYPTION), "aus");

    // Let go of, and back again through the same account.
    device.press("Trennen");
    let sync = device.press("Trennen");
    assert_eq!(sync.notice.as_deref(), Some("Sync-Ziel getrennt."));
    assert!(does(&sync, "Jetzt synchronisieren").is_none());
    let places = device.press("Synchronisationsziel");
    assert_eq!(places.name, "settings/sync/places");
    // A passphrase nobody was asked for, and nobody sees, does not go along.
    let typed = [("opens", "sesame")];
    let places = device.type_and_press(&typed, "Über Local synchronisieren");
    let said = "Dieses Gerät synchronisiert jetzt über das Konto Local.";
    assert_eq!(places.notice.as_deref(), Some(said));
    assert_eq!(value(&device.tap(Act::Back), ENCRYPTION), "aus");
    assert_eq!(device.tap(Act::Back).name, "settings");
}

/// Two tablets at one dataset: what one encrypted opens with its passphrase, and what both
/// changed at once is decided.
#[test]
fn what_another_device_did_is_met_here() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path().to_str().unwrap();
    let (mut one, _) = Device::new(TODAY);
    let (mut two, _) = Device::new(TODAY);
    join(&mut one, place, "");
    join(&mut two, place, "");
    two.press("Beitreten");
    let sync = |device: &mut Device| {
        device.tap(Act::OpenSyncing);
        device.press("Jetzt synchronisieren")
    };
    one.tap(Act::NewTask { day: None });
    one.type_and_press(&[("title", "Reifen wechseln")], "Speichern");
    sync(&mut one);
    sync(&mut two);
    for (device, title) in [(&mut one, "Räder wechseln"), (&mut two, "Reifen tauschen")] {
        device.tap(Act::OpenTasks);
        device.press("Reifen wechseln");
        device.type_and_press(&[("title", title)], "Speichern");
    }
    sync(&mut one);
    let met = sync(&mut two);
    assert_eq!(value(&met, "Sync-Konflikte"), "1 Konflikt");
    let conflicts = two.press("Sync-Konflikte");
    assert_eq!(conflicts.name, "settings/sync/conflicts");
    assert!(says(&conflicts, "# Reifen tauschen (Aufgabe)"));
    assert!(says(&conflicts, "Anderes Gerät: „Räder wechseln“"));
    let conflicts = two.press("Andere Version nehmen");
    assert!(says(&conflicts, "Keine offenen Konflikte."));
    assert_eq!(conflicts.notice.as_deref(), Some("Konflikt gelöst."));
    let tasks = two.tap(Act::OpenTasks);
    assert!(does(&tasks, "Räder wechseln").is_some());

    // The other one encrypts.
    one.tap(Act::OpenSyncing);
    one.press(ENCRYPTION);
    one.type_and_press(&[("first", "sesame")], "Verschlüsselung aktivieren");
    one.press("Verschlüsselung aktivieren");
    let met = sync(&mut two);
    let why = "Verschlüsselter Datensatz, aber kein Passwort konfiguriert.";
    assert_eq!(met.notice.as_deref(), Some(why));
    let wrong = two.type_and_press(&[("its", "sesam")], "Entsperren und fortfahren");
    let said = "Falsche Sync-Passphrase.";
    assert_eq!(wrong.notice.as_deref(), Some(said));
    let sync = two.type_and_press(&[("its", "sesame")], "Entsperren und fortfahren");
    assert!(!sync.has_field("its"));
    assert_eq!(value(&sync, ENCRYPTION), "aktiv");

    // Off the list with it, which is read again then.
    two.press("Geräte");
    two.press("reMarkable entfernen");
    let devices = two.press("Entfernen");
    let said = "reMarkable aus der Geräteliste entfernt.";
    assert_eq!(devices.notice.as_deref(), Some(said));
    let none = "Außer diesem Gerät ist kein weiteres registriert.";
    assert!(says(&devices, none));
}

/// What another device did to the whole dataset waits for a yes: that it encrypts no more, and
/// that it was begun anew.
#[test]
fn what_became_of_the_dataset_is_asked_about() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path().to_str().unwrap();
    let (mut one, _) = Device::new(TODAY);
    let (mut two, _) = Device::new(TODAY);
    let sync = |device: &mut Device| {
        device.tap(Act::OpenSyncing);
        device.press("Jetzt synchronisieren")
    };
    join(&mut one, place, "sesame");
    join(&mut two, place, "sesame");
    two.press("Beitreten");
    one.tap(Act::OpenSyncing);
    one.press(ENCRYPTION);
    one.type_and_press(&[("old", "sesame")], "Verschlüsselung deaktivieren");
    one.press("Verschlüsselung deaktivieren");
    let met = sync(&mut two);
    let title = "# Die Verschlüsselung wurde auf einem anderen Gerät ausgeschaltet";
    assert!(says(&met, title), "{met:?}");
    assert!(!met.has_field("its"));
    let along = two.press("Auch hier ausschalten");
    assert!(!says(&along, title));
    assert_eq!(value(&along, ENCRYPTION), "aus");

    std::fs::remove_dir_all(folder.path()).unwrap();
    let (mut three, _) = Device::new(TODAY);
    join(&mut three, place, "");
    let met = sync(&mut two);
    let title = "# Im Sync-Speicher liegt ein anderer Datensatz";
    assert!(says(&met, title), "{met:?}");
    two.press("Zusammenführen …");
    let joined = two.press("Verbinden");
    assert!(!says(&joined, title), "{joined:?}");
    assert!(!says(&sync(&mut two), title));
}

/// Where an account is chosen whose dataset was encrypted meanwhile, it asks for the passphrase
/// right there.
#[test]
fn a_place_that_is_locked_asks_for_its_passphrase() {
    let folder = tempfile::tempdir().unwrap();
    let place = folder.path().to_str().unwrap();
    let (mut one, _) = Device::new(TODAY);
    let (mut two, _) = Device::new(TODAY);
    join(&mut one, place, "");
    one.tap(Act::OpenSyncing);
    one.press("Trennen");
    one.press("Trennen");
    std::fs::remove_dir_all(folder.path()).unwrap();
    std::fs::create_dir(folder.path()).unwrap();
    join(&mut two, place, "sesame");

    one.press("Synchronisationsziel");
    let locked = one.press("Über Local synchronisieren");
    assert!(locked.has_field("opens"), "{locked:?}");
    let wrong = one.type_and_press(&[("opens", "sesam")], "Über Local synchronisieren");
    assert!(wrong.has_field("opens"), "{wrong:?}");
    assert_eq!(
        value(&wrong, "Passphrase des Datensatzes auf diesem Ziel"),
        ""
    );
    // While the place cannot be reached, what was typed stays.
    let away = folder.path().with_extension("away");
    std::fs::rename(folder.path(), &away).unwrap();
    std::fs::write(folder.path(), "").unwrap();
    let missing = one.type_and_press(&[("opens", "sesame")], "Über Local synchronisieren");
    assert_eq!(
        value(&missing, "Passphrase des Datensatzes auf diesem Ziel"),
        "sesame",
        "{missing:?}"
    );
    std::fs::remove_file(folder.path()).unwrap();
    std::fs::rename(&away, folder.path()).unwrap();
    one.press("Über Local synchronisieren");
    let places = one.press("Verbinden");
    assert!(!places.has_field("opens"), "{places:?}");
    let said = "Dieses Gerät synchronisiert jetzt über das Konto Local.";
    assert_eq!(places.notice.as_deref(), Some(said));
}

const FTP: &str = "FTPS (auch Klartext-FTP)";
const SFTP: &str = "SFTP (Dateiübertragung über SSH)";
const ENCRYPTION: &str = "Ende-zu-Ende-Verschlüsselung";

/// The id of the field called `label`, and what it holds.
fn holds(screen: &Screen, label: &str) -> (String, String) {
    let id = field(screen, label);
    (id, value(screen, label).to_owned())
}

#[test]
fn what_was_typed_for_one_kind_does_not_reach_another() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenAccounts);
    device.press("Konto hinzufügen");
    let sftp = device.press(SFTP);
    let (password, _) = holds(&sftp, "Passwort");
    let typed = [("name", "Mine"), (&*password, "secret")];
    let ftp = device.type_and_press(&typed, FTP);
    let (other, held) = holds(&ftp, "Passwort");
    assert_ne!(password, other);
    assert_eq!(held, "");
    assert_eq!(value(&ftp, "Anzeigename"), "Mine");
    // The one that is chosen already is not opened anew.
    let ftp = device.type_and_press(&[(&*other, "other")], FTP);
    assert_eq!(value(&ftp, "Passwort"), "other");
    // An interface that still knows the field from before does not get it in.
    let sftp = device.type_and_press(&[(&*password, "secret")], FTP);
    assert_eq!(value(&sftp, "Passwort"), "other");
}

/// An account that only holds the dataset has a name and a password, each with a button of its
/// own: whichever is pressed, what was typed into the other goes in too.
#[test]
fn a_name_and_a_password_are_kept_together() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenAccounts);
    device.press("Konto hinzufügen");
    let new = device.press("WebDAV (Nextcloud, ownCloud, …)");
    let typed = [
        ("name", "Mine"),
        (&*field(&new, "Ordner-URL"), "http://127.0.0.1:1/dav"),
        (&*field(&new, "Benutzername"), "me"),
        (&*field(&new, "Passwort"), "secret"),
    ];
    device.type_and_press(&typed, "Konto hinzufügen");
    let mine = device.press("Mine");
    assert!(does(&mine, "Verbindung prüfen").is_none());
    for (name, button) in [("Other", "Speichern"), ("Third", "Neu verbinden")] {
        let accounts = device.type_and_press(&[("name", name), ("secret", "open")], button);
        assert_eq!(accounts.name, "settings/accounts");
        let said = format!("Zugangsdaten für {name} aktualisiert.");
        assert_eq!(accounts.notice, Some(said));
        device.press(name);
    }
    // Without a password there is nothing to go in with the name.
    let accounts = device.type_and_press(&[("name", "Mine")], "Speichern");
    assert!(does(&accounts, "Mine").is_some());
    assert_ne!(
        accounts.notice,
        Some("Zugangsdaten für Mine aktualisiert.".into()),
        "{accounts:?}"
    );
}

/// Whoever goes for an account to sync through comes back to where they are chosen, and what was
/// typed to join is not gone without a question.
#[test]
fn the_way_back_leads_where_one_was() {
    let (mut device, _) = Device::new(TODAY);
    device.tap(Act::OpenSyncing);
    device.press("Synchronisationsziel");
    assert_eq!(device.press("Konten").name, "settings/accounts");
    // The display is slow, and it was tapped twice.
    device.tap(Act::OpenAccounts);
    assert_eq!(device.tap(Act::Back).name, "settings/sync/places");
    assert_eq!(device.tap(Act::Back).name, "settings/sync");

    device.press("Dem Abgleich beitreten");
    let asks = device.type_and_tap(&[("passphrase", "sesame")], Act::Back);
    assert_eq!(asks.title, "Änderungen verwerfen?");
    device.press("Verwerfen");
    device.press("Dem Abgleich beitreten");
    assert_ne!(device.tap(Act::Back).title, "Änderungen verwerfen?");
}

/// Who takes part is read over the network, and nobody has to wait for it.
#[test]
fn the_devices_are_read_beside() {
    let folder = tempfile::tempdir().unwrap();
    let (mut device, _) = Device::new(TODAY);
    join(&mut device, folder.path().to_str().unwrap(), "");
    let sync = device.tap(Act::OpenSyncing);
    let open = does(&sync, "Geräte").unwrap();
    device.tap(open.clone());
    let asks = device.type_and_tap(&[("device_name", "Mein")], Act::Back);
    assert_eq!(asks.title, "Änderungen verwerfen?");
    device.press("Verwerfen");
    let devices = device.touch(open.clone());
    assert!(says(&devices, "Geräte werden gelesen …"));
    assert_eq!(device.touch(Act::Back).name, "settings/sync");
    device.touch(open);
    let devices = device.type_and_press(&[("device_name", "Mein Tablet")], "Gerätenamen speichern");
    assert!(says(&devices, "# Mein Tablet"), "{devices:?}");
    assert!(!says(&devices, "Geräte werden gelesen …"));
    assert_eq!(device.tap(Act::Back).name, "settings/sync");
}
