//! Integration tests for Task 16 production shell capabilities:
//! - Encrypted `SettingsStore` (ChaCha20-Poly1305 + random nonce), strict schema & migrations
//! - Strict `I18n` catalog parity, strict lookup, interpolation, and RTL `U+200F` protection
//! - Fixed-frame binary IPC (`MAX_FRAME`, `UNASKED`, `check_reply`, `IpcStatus`, `StderrRelay`)
//! - `SavedLayout` strict serialization + missing-folder pruning, `RecoveryStore`, `DocumentHost`
//! - `SingleInstanceGate` file-handoff coordination and `StartupFlags` observability parsing

use std::collections::BTreeMap;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use apex::app::{
    DocumentEngine, DocumentHost, DocumentRisk, I18n, InstanceRole, IpcStatus, LocaleCatalog,
    MAX_FRAME, PersistError, PluralForms, RecoveryStore, SavedLayout, SettingsSchema,
    SettingsStore, SingleInstanceGate, StartupFlags, StderrRelay, UNASKED, check_reply,
    read_frame_capped, write_frame,
};
use apex::components::Direction;

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir =
        std::env::temp_dir().join(format!("apex_app_{prefix}_{}_{nanos}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn settings_encrypted_roundtrip_rejects_wrong_key_tampering_and_unknown_schema_keys()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = unique_temp_dir("settings");
    let enc_path = dir.join("secrets.apexs");
    let key: [u8; 32] = [0x42; 32];
    let wrong_key: [u8; 32] = [0x24; 32];

    let mut store = SettingsStore::open(&enc_path)?;
    store.set("api_endpoint", "https://internal.example/v1");
    store.set("token_hint", "line1\nline2");
    store.save_encrypted(&key)?;

    let first_bytes = std::fs::read(&enc_path)?;
    assert!(first_bytes.starts_with(b"APEXS1"));

    // Saving again generates a fresh random nonce, so ciphertext differs.
    store.save_encrypted(&key)?;
    let second_bytes = std::fs::read(&enc_path)?;
    assert_ne!(first_bytes, second_bytes);

    // Roundtrip with correct key succeeds.
    let loaded = SettingsStore::load_encrypted(&enc_path, &key)?;
    assert_eq!(
        loaded.get("api_endpoint"),
        Some("https://internal.example/v1")
    );
    assert_eq!(loaded.get("token_hint"), Some("line1\nline2"));

    // Wrong key fails with Crypto error (never leaks plaintext).
    assert!(matches!(
        SettingsStore::load_encrypted(&enc_path, &wrong_key),
        Err(PersistError::Crypto)
    ));

    // Tampered ciphertext byte fails authentication.
    let mut tampered = second_bytes.clone();
    if let Some(last) = tampered.last_mut() {
        *last ^= 0xFF;
    }
    std::fs::write(&enc_path, &tampered)?;
    assert!(matches!(
        SettingsStore::load_encrypted(&enc_path, &key),
        Err(PersistError::Crypto)
    ));

    // Strict schema validation rejects unknown keys and NEVER overwrites corrupt files.
    let strict_path = dir.join("prefs.ini");
    std::fs::write(
        &strict_path,
        "__schema_version=1\ntheme=dark\nunknown_flag=yes\n",
    )?;
    let schema = SettingsSchema::new(2, ["theme", "font_size"]).with_migration(1, |entries| {
        if let Some(t) = entries.get("theme").cloned()
            && t == "dark"
        {
            entries.insert("theme".to_owned(), "midnight".to_owned());
        }
        entries
            .entry("font_size".to_owned())
            .or_insert_with(|| "14".to_owned());
        Ok(())
    });

    assert!(matches!(
        SettingsStore::open_strict(&strict_path, &schema),
        Err(PersistError::UnknownKey { .. })
    ));
    // File on disk must remain untouched when corrupt / invalid!
    assert!(std::fs::read_to_string(&strict_path)?.contains("unknown_flag=yes"));

    // Valid v1 file opens strictly and migrates cleanly to v2.
    std::fs::write(&strict_path, "__schema_version=1\ntheme=dark\n")?;
    let mut migrated = SettingsStore::open_strict(&strict_path, &schema)?;
    let final_version = migrated.migrate(&schema)?;
    assert_eq!(final_version, 2);
    assert_eq!(migrated.get("theme"), Some("midnight"));
    assert_eq!(migrated.get("font_size"), Some("14"));
    assert_eq!(migrated.schema_version(), 2);

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn i18n_strict_parity_and_rtl_mark_protection() -> Result<(), Box<dyn std::error::Error>> {
    let en = LocaleCatalog::new("en-US", Direction::Ltr)
        .with_message("app.title", "Apex Studio")
        .with_message("greeting", "Hello, {name}!")
        .with_plural("files", PluralForms::new("{n} file", "{n} files"));
    let ar = LocaleCatalog::new("ar-SA", Direction::Rtl)
        .with_message("app.title", "Apex 2026")
        .with_message("greeting", "مرحبا {name}")
        .with_plural("files", PluralForms::new("{n} ملف", "{n} ملفات"));

    let mut i18n = I18n::new(en);
    i18n.register(ar);
    assert!(i18n.validate_catalogs().is_ok());

    assert!(i18n.set_locale("ar-SA"));
    assert_eq!(i18n.tr_strict("app.title")?, "Apex 2026");
    assert!(i18n.tr_strict("missing.key").is_err());

    // RTL display output prepends U+200F so leading Latin/digits stay RTL.
    let display = i18n.tr_display("app.title");
    assert!(display.starts_with('\u{200F}'));
    assert!(display.ends_with("Apex 2026"));

    let interpolated = i18n.tr_interpolated("greeting", &[("name", "Nian")]);
    assert!(interpolated.starts_with('\u{200F}'));
    assert!(interpolated.contains("Nian"));

    // Registering a mismatched catalog fails parity check with exact missing/extra keys.
    let broken = LocaleCatalog::new("zh-CN", Direction::Ltr)
        .with_message("app.title", "Apex 工作室")
        .with_message("extra.only", "多余键");
    i18n.register(broken);
    let errs = i18n
        .validate_catalogs()
        .err()
        .ok_or("expected parity failure")?;
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].locale(), "zh-CN");
    assert!(errs[0].missing().iter().any(|k| k == "greeting"));
    assert!(errs[0].extra().iter().any(|k| k == "extra.only"));
    Ok(())
}

#[test]
fn ipc_frame_protocol_enforces_cap_reply_pairing_unasked_and_stderr_relay()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(MAX_FRAME, 64 * 1024 * 1024);
    assert_eq!(UNASKED, 0);

    let mut wire = Vec::new();
    write_frame(&mut wire, IpcStatus::Ok.tag(), 42, b"tile-pixels")?;
    write_frame(&mut wire, IpcStatus::Stale.tag(), UNASKED, b"gen-1")?;
    write_frame(&mut wire, IpcStatus::Nothing.tag(), 43, b"")?;

    let mut cursor = Cursor::new(wire);
    let f1 = read_frame_capped(&mut cursor, MAX_FRAME)?;
    assert_eq!(f1.tag(), IpcStatus::Ok.tag());
    assert_eq!(f1.req_id(), 42);
    assert_eq!(f1.payload(), b"tile-pixels");
    assert!(check_reply(42, f1.req_id()).is_ok());
    assert!(check_reply(99, f1.req_id()).is_err());

    let f2 = read_frame_capped(&mut cursor, MAX_FRAME)?;
    assert!(f2.is_unasked());
    assert_eq!(IpcStatus::from_tag(f2.tag()), Some(IpcStatus::Stale));

    let f3 = read_frame_capped(&mut cursor, MAX_FRAME)?;
    assert_eq!(IpcStatus::from_tag(f3.tag()), Some(IpcStatus::Nothing));

    // Oversized header length must be rejected BEFORE allocation!
    let mut forged = Vec::new();
    forged.extend_from_slice(&(1024u32 * 1024 * 128).to_le_bytes()); // 128 MiB > 64 MiB
    forged.push(1);
    forged.extend_from_slice(&1u64.to_le_bytes());
    let err = read_frame_capped(&mut Cursor::new(forged), MAX_FRAME)
        .err()
        .ok_or("expected oversized frame rejection")?;
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);

    // Bounded stderr relay keeps only the most recent N diagnostic lines.
    let mut relay = StderrRelay::new(3);
    relay.ingest("line-1\nline-2\nline-3\nline-4\n");
    assert_eq!(relay.lines(), &["line-2", "line-3", "line-4"]);
    Ok(())
}

struct MemoryDocEngine {
    restarts: u32,
    docs: BTreeMap<String, (String, u64)>,
}

impl MemoryDocEngine {
    fn new() -> Self {
        Self {
            restarts: 0,
            docs: BTreeMap::new(),
        }
    }
}

impl DocumentEngine for MemoryDocEngine {
    type Doc = String;

    fn load(&mut self, path: &Path) -> io::Result<Self::Doc> {
        let id = path.display().to_string();
        let text = if path.exists() {
            std::fs::read_to_string(path)?
        } else {
            String::new()
        };
        self.docs.insert(id.clone(), (text, 1));
        Ok(id)
    }

    fn save(&mut self, doc: &Self::Doc, path: &Path) -> io::Result<()> {
        let content = self
            .docs
            .get(doc)
            .map(|(text, _)| text.as_str())
            .unwrap_or("");
        std::fs::write(path, content)
    }

    fn snapshot_bytes(&self, doc: &Self::Doc) -> io::Result<Vec<u8>> {
        Ok(self
            .docs
            .get(doc)
            .map(|(text, _)| text.as_bytes().to_vec())
            .unwrap_or_default())
    }

    fn restore_bytes(&mut self, doc: &Self::Doc, bytes: &[u8]) -> io::Result<()> {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let generation = self.docs.get(doc).map_or(1, |(_, g)| g + 1);
        self.docs.insert(doc.clone(), (text, generation));
        Ok(())
    }

    fn close(&mut self, doc: &Self::Doc) -> io::Result<()> {
        self.docs.remove(doc);
        Ok(())
    }

    fn restart(&mut self) -> io::Result<()> {
        self.restarts += 1;
        Ok(())
    }

    fn settled(&self, _doc: &Self::Doc) -> bool {
        true
    }

    fn edited_generation(&self, doc: &Self::Doc) -> u64 {
        self.docs.get(doc).map_or(0, |(_, g)| *g)
    }

    fn risks(&self, doc: &Self::Doc) -> Vec<DocumentRisk> {
        if self.edited_generation(doc) > 1 {
            vec![DocumentRisk::UnsavedChanges]
        } else {
            Vec::new()
        }
    }
}

#[test]
fn saved_layout_strict_parsing_pruning_recovery_points_and_document_host()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = unique_temp_dir("recovery");
    let alive = dir.join("workspace_alive");
    let gone = dir.join("workspace_deleted");
    std::fs::create_dir_all(&alive)?;

    let layout = SavedLayout::split(
        true,
        0.5,
        SavedLayout::pane("pwsh", ["-NoLogo"], alive.clone()),
        SavedLayout::pane("bash", ["-l"], gone),
    );
    let encoded = layout.to_strict_text();
    let decoded = SavedLayout::from_strict_text(&encoded)?;
    assert_eq!(decoded, layout);

    // Unknown field must be rejected strictly.
    assert!(SavedLayout::from_strict_text("pane|shell=bash|bogus=1|folder=.\n").is_err());

    // Pruning drops missing folder pane and collapses parent Split to the surviving Pane!
    let pruned = decoded.prune_missing().ok_or("expected surviving pane")?;
    assert_eq!(
        pruned,
        SavedLayout::pane("pwsh", ["-NoLogo"], alive.clone())
    );

    // RecoveryStore + DocumentHost lifecycle.
    let recovery = RecoveryStore::new(dir.join("checkpoints"));
    let mut host = DocumentHost::new(MemoryDocEngine::new(), recovery);
    let doc_path = alive.join("notes.md");
    std::fs::write(&doc_path, "# Initial")?;
    let doc = host.open(&doc_path)?;

    // Edit in-memory & checkpoint before simulated crash.
    host.engine_mut()
        .restore_bytes(&doc, b"# Unsaved draft after crash")?;
    assert!(host.risks(&doc).contains(&DocumentRisk::UnsavedChanges));
    let point = host.checkpoint(&doc, Some(doc_path.clone()))?;
    assert_eq!(point.generation(), 2);

    // Restart engine & restore latest recovery point!
    let recovered = host.restart_and_recover(&doc)?;
    assert!(recovered);
    assert_eq!(host.engine().restarts, 1);
    assert_eq!(
        host.engine().snapshot_bytes(&doc)?,
        b"# Unsaved draft after crash"
    );

    host.save(&doc, &doc_path)?;
    assert_eq!(
        std::fs::read_to_string(&doc_path)?,
        "# Unsaved draft after crash"
    );
    host.close(&doc)?;

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn single_instance_gate_hands_off_launch_files_and_startup_flags_parse_env()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = unique_temp_dir("single_instance");

    let primary_role =
        SingleInstanceGate::acquire(&dir, "apex-studio-test", vec![PathBuf::from("initial.md")])?;
    let mut primary = match primary_role {
        InstanceRole::Primary(handle) => handle,
        InstanceRole::HandedOff => return Err("first instance must be primary".into()),
    };

    // Second launch hands off its files to primary and receives HandedOff.
    let secondary_role = SingleInstanceGate::acquire(
        &dir,
        "apex-studio-test",
        vec![PathBuf::from("doc_a.md"), PathBuf::from("doc_b.md")],
    )?;
    assert!(matches!(secondary_role, InstanceRole::HandedOff));

    let handed = primary.poll_handed_files()?;
    assert_eq!(
        handed,
        vec![PathBuf::from("doc_a.md"), PathBuf::from("doc_b.md")]
    );
    assert!(primary.poll_handed_files()?.is_empty());

    // Dropping primary releases lock so next launch becomes primary again.
    drop(primary);
    let next_role = SingleInstanceGate::acquire(&dir, "apex-studio-test", Vec::new())?;
    assert!(matches!(next_role, InstanceRole::Primary(_)));

    // Startup observability flags.
    let flags = StartupFlags::from_lookup(|key| match key {
        "APEX_SMOKE" => Some("1".to_owned()),
        "APEX_STALLS" => Some("stalls.log".to_owned()),
        "APEX_FRAMES" => Some("frames.log".to_owned()),
        "APEX_REVEAL_BUDGET_MS" => Some("900".to_owned()),
        _ => None,
    });
    assert!(flags.smoke());
    assert_eq!(flags.stalls_log(), Some(Path::new("stalls.log")));
    assert_eq!(flags.frames_log(), Some(Path::new("frames.log")));
    assert_eq!(flags.reveal_budget(), Duration::from_millis(900));

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
