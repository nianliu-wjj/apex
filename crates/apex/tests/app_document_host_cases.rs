//! Document host propagates engine failures and retains checkpoints after failed save or close.
use apex::app::{DocumentEngine, DocumentHost, DocumentRisk, RecoveryStore};
use std::{
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct Engine {
    fail: &'static str,
    restored: Vec<u8>,
}
impl Engine {
    fn check(&self, operation: &str) -> io::Result<()> {
        if self.fail == operation {
            Err(io::Error::other(operation.to_owned()))
        } else {
            Ok(())
        }
    }
}
impl DocumentEngine for Engine {
    type Doc = String;
    fn load(&mut self, _: &Path) -> io::Result<String> {
        self.check("load")?;
        Ok("doc".into())
    }
    fn save(&mut self, _: &String, _: &Path) -> io::Result<()> {
        self.check("save")
    }
    fn snapshot_bytes(&self, _: &String) -> io::Result<Vec<u8>> {
        self.check("snapshot")?;
        Ok(vec![1, 2, 3])
    }
    fn restore_bytes(&mut self, _: &String, bytes: &[u8]) -> io::Result<()> {
        self.check("restore")?;
        self.restored = bytes.to_vec();
        Ok(())
    }
    fn close(&mut self, _: &String) -> io::Result<()> {
        self.check("close")
    }
    fn restart(&mut self) -> io::Result<()> {
        self.check("restart")
    }
    fn settled(&self, _: &String) -> bool {
        true
    }
    fn edited_generation(&self, _: &String) -> u64 {
        1
    }
    fn risks(&self, _: &String) -> Vec<DocumentRisk> {
        vec![DocumentRisk::ExternalModified]
    }
}

#[test]
fn document_lifecycle_errors_do_not_discard_recovery() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "logging")]
    let capture = {
        let sink = std::sync::Arc::new(apex::log::TestSink::new());
        apex::log::init_with_sink(
            apex::log::Config::new().with_level(apex::log::Level::Trace),
            sink.clone(),
        )?;
        sink
    };
    let root = std::env::temp_dir().join(format!(
        "apex-document-host-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    let recovery = RecoveryStore::new(&root);
    let mut host = DocumentHost::new(Engine::default(), recovery.clone());
    let doc = host.open(Path::new("doc"))?;
    assert!(host.engine().settled(&doc));
    assert!(!host.restart_and_recover(&doc)?);
    host.checkpoint(&doc, None)?;
    assert_eq!(host.risks(&doc), vec![DocumentRisk::ExternalModified]);
    for fail in ["load", "snapshot", "restart", "restore", "save", "close"] {
        host.engine_mut().fail = fail;
        match fail {
            "load" => assert!(host.open(Path::new("doc")).is_err()),
            "snapshot" => assert!(host.checkpoint(&doc, None).is_err()),
            "restart" | "restore" => assert!(host.restart_and_recover(&doc).is_err()),
            "save" => assert!(host.save(&doc, Path::new("doc")).is_err()),
            _ => assert!(host.close(&doc).is_err()),
        }
        assert!(recovery.load_latest(&doc)?.is_some());
    }
    host.engine_mut().fail = "";
    assert!(host.restart_and_recover(&doc)?);
    assert_eq!(host.engine().restored, vec![1, 2, 3]);
    #[cfg(feature = "logging")]
    assert!(capture.snapshot().iter().any(|event| {
        event.target() == "apex::app::recovery"
            && event.message() == "restarted document engine and restored recovery checkpoint"
            && event.field("doc_id") == Some("\"doc\"")
            && event.field("generation") == Some("1")
    }));
    host.save(&doc, Path::new("doc"))?;
    assert!(recovery.load_latest(&doc)?.is_none());
    host.close(&doc)?;
    fs::remove_dir_all(root)?;
    Ok(())
}
