use super::{sha256, TestDirectory};
use neuro_gateway::console::{
    document::canonicalize_route_document,
    journal::{RecoveryDisposition, TransactionJournal},
    persistence::{RouteConfigPersistence, TransactionPhase as Phase, TransactionRecord},
    revision::{RevisionActor, RevisionMetadata},
};
use std::{fs, io::Write};
use time::OffsetDateTime;

fn saves(p: &RouteConfigPersistence, n: u64, legacy: bool) -> Vec<String> {
    let journal = TransactionJournal::new(p.clone());
    let mut ids = Vec::<String>::new();
    for i in 1..=n {
        let now = OffsetDateTime::now_utc();
        let doc = serde_yaml::from_str(&format!(
            "providers: []\nmodel_routes: []\naliases:\n  x: model-{i}\n"
        ))
        .unwrap();
        let canonical = canonicalize_route_document(&doc).unwrap();
        let meta = RevisionMetadata::from_canonical(
            i,
            ids.last().cloned(),
            RevisionActor::ManagementToken,
            now,
            None,
            &canonical,
        );
        p.archive_revision(&meta, &canonical).unwrap();
        let old = fs::read(p.routes_path()).ok();
        let mut r = TransactionRecord::new_prepared(
            format!("tx-{i}"),
            ids.last().map(String::as_str),
            meta.id(),
            format!("revisions/{}", meta.id()),
            old.is_some(),
            old.as_deref().map(sha256).as_deref(),
            canonical.yaml_digest(),
            now,
        )
        .unwrap();
        let mut history = Vec::new();
        let mut save = |r: &TransactionRecord| {
            if legacy {
                let mut v = serde_json::to_value(r).unwrap();
                let timestamp = v.as_object_mut().unwrap().remove("updatedAt").unwrap();
                v.as_object_mut().unwrap().remove("createdAt");
                v["timestamp"] = timestamp;
                history.push(v);
            } else {
                journal.persist(r).unwrap();
            }
        };
        save(&r);
        let receipt = p
            .replace_routes_yaml_for_transaction(&r, canonical.canonical_yaml())
            .unwrap();
        r.record_yaml_replaced(&receipt, now).unwrap();
        save(&r);
        r.transition(Phase::RedisActivated, now, None).unwrap();
        save(&r);
        if !legacy && i == 51 {
            assert_eq!(
                journal.recover_local().unwrap().disposition(),
                RecoveryDisposition::RequiresRedisRecovery
            );
            assert!(p
                .routes_path()
                .parent()
                .unwrap()
                .join(r.same_dir_backup_leaf().unwrap())
                .exists());
        }
        r.transition(Phase::Committed, now, None).unwrap();
        save(&r);
        if legacy {
            fs::write(
                p.transaction_record_path(r.tx_id()).unwrap(),
                serde_json::to_vec(&r).unwrap(),
            )
            .unwrap();
            let mut out = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(p.journal_path())
                .unwrap();
            for v in history {
                // Use canonical struct field order for the simulated interrupted-checkpoint witness.
                let e: neuro_gateway::console::journal::JournalEntry =
                    serde_json::from_value(v).unwrap();
                serde_json::to_writer(&mut out, &e).unwrap();
                out.write_all(b"\n").unwrap();
            }
        }
        ids.push(meta.id().to_owned());
    }
    ids
}

fn window(p: &RouteConfigPersistence, n: usize) {
    let j = TransactionJournal::new(p.clone());
    assert_eq!(
        j.recover_local().unwrap().disposition(),
        RecoveryDisposition::Clean
    );
    assert_eq!(j.load_entries().unwrap().len(), 200);
    assert_eq!(j.load_transactions().unwrap().len(), 50);
    assert_eq!(p.load_revisions().unwrap().len(), 50);
    assert!(p
        .transaction_record_path(&format!("tx-{n}"))
        .unwrap()
        .exists());
    assert!(!fs::read_dir(p.routes_path().parent().unwrap())
        .unwrap()
        .any(|e| e.unwrap().file_name().to_string_lossy().ends_with("-bak")));
    assert!(fs::read_to_string(p.routes_path())
        .unwrap()
        .contains(&format!("model-{n}")));
}

#[test]
fn sequential_route_saves_keep_complete_window_and_pending_backup() {
    let root = TestDirectory::new("rolling-window");
    let p =
        RouteConfigPersistence::for_test(root.path(), &root.path().join("routes.yaml")).unwrap();
    assert_eq!(
        TransactionJournal::new(p.clone())
            .recover_local()
            .unwrap()
            .disposition(),
        RecoveryDisposition::Clean
    );
    saves(&p, 120, false);
    window(&p, 120);
}

#[tokio::test]
async fn local_coordinator_120_saves_reopen_with_exact_active_and_first_save() {
    use neuro_gateway::console::{ConsoleConfig, ConsoleConfigValues, RouteConfigRuntime};
    let root = TestDirectory::new("active-window");
    let routes = root.path().join("routes.yaml");
    let initial = b"providers: []\nmodel_routes: []\naliases: {}\n";
    fs::write(&routes, initial).unwrap();
    let config = ConsoleConfig::from_values(ConsoleConfigValues {
        state_dir: Some(root.path().join("state")),
        routes_file: Some(routes),
        ..Default::default()
    })
    .unwrap();
    let runtime = RouteConfigRuntime::new_local(&config).unwrap();
    let mut revision = runtime.route_config().snapshot().revision().id().to_owned();
    for i in 1..=120 {
        let doc = serde_yaml::from_str(&format!(
            "providers: []\nmodel_routes: []\naliases: {{}}\n# save {i}"
        ))
        .unwrap();
        let snap = runtime
            .commit_document(&revision, doc, Some(format!("save {i}")))
            .await
            .unwrap();
        revision = snap.revision().id().to_owned();
    }
    drop(runtime);
    let reopened = RouteConfigRuntime::new_local(&config).unwrap();
    reopened.recover_startup().await.unwrap();
    assert_eq!(reopened.route_config().snapshot().revision().id(), revision);
    let p = RouteConfigPersistence::new(&config.state_dir, &config.routes_file).unwrap();
    assert_eq!(p.load_revisions().unwrap().len(), 50);
    assert_eq!(fs::read(p.first_save_backup_path()).unwrap(), initial);
    assert_eq!(
        TransactionJournal::new(p).load_entries().unwrap().len(),
        200
    );
}

#[test]
fn legacy_hundreds_self_compact_and_resume_partial_checkpoint() {
    for interrupted in [false, true] {
        let root = TestDirectory::new("legacy-checkpoint");
        let p = RouteConfigPersistence::for_test(root.path(), &root.path().join("routes.yaml"))
            .unwrap();
        let ids = saves(&p, 201, true);
        if interrupted {
            fs::write(p.state_root().join("archive-pins-v1.ready"), b"1\n").unwrap();
            let old = fs::read(p.journal_path()).unwrap();
            let retained = old
                .split_inclusive(|b| *b == b'\n')
                .skip(151 * 4)
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            fs::write(
                p.state_root().join("journal-checkpoint-v1"),
                format!("{}:{}", sha256(&old), sha256(&retained)),
            )
            .unwrap();
            fs::remove_file(p.transaction_record_path("tx-1").unwrap()).unwrap();
            fs::remove_file(p.revisions_dir().join(&ids[0]).join("document.json")).unwrap();
        }
        window(&p, 201);
        window(&p, 201);
    }
}
