use heed::{types::Bytes, CommitOrAbort, Database, EnvOpenOptions};
use lmdb::{Environment, EnvironmentCopyFlags, Transaction, WriteFlags};
use std::path::Path;
use tempdir::TempDir;

fn legacy(path: &Path, copy: &Path) -> lmdb::Result<()> {
    {
        let env = Environment::new().open(path)?;
        let db = env.open_db(None)?;
        let mut txn = env.begin_rw_txn()?;
        txn.put(db, &b"key", &b"legacy", WriteFlags::empty())?;
        txn.commit()?;
        let mut dead = -1;
        assert_eq!(unsafe { lmdb_sys::mdb_reader_check(env.env(), &mut dead) }, 0);
        assert_eq!(dead, 0);
        env.copy(copy, EnvironmentCopyFlags::COMPACT)?;
    }
    for dir in &[path, copy] {
        let env = Environment::new().open(dir)?;
        let db = env.open_db(None)?;
        assert_eq!(env.begin_ro_txn()?.get(db, &b"key")?, b"legacy");
    }
    Ok(())
}

fn modern(path: &Path) -> heed::Result<()> {
    let open = || unsafe { EnvOpenOptions::new().open(path) };
    let env = open()?;
    // The unnamed database exists on first open and after reopening.
    let open_db = |env: &heed::Env| -> heed::Result<Database<Bytes, Bytes>> {
        Ok(env
            .open_databases_and_commit(env.read_txn()?, |opener, txn| {
                opener.open_database::<Bytes, Bytes>(txn, None).map(CommitOrAbort::<_, ()>::Commit)
            })?
            .unwrap_commit()
            .unwrap())
    };
    let db = open_db(&env)?;
    let mut txn = env.write_txn()?;
    db.put(&mut txn, b"key", b"heed")?;
    txn.commit()?;
    env.prepare_for_closing().wait();

    let env = open()?;
    let db = open_db(&env)?;
    let txn = env.read_txn()?;
    assert_eq!(db.get(&txn, b"key")?, Some(&b"heed"[..]));
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut major, mut minor, mut patch) = (0, 0, 0);
    unsafe { lmdb_sys::mdb_version(&mut major, &mut minor, &mut patch) };
    let heed = heed::lmdb_version();
    println!("legacy {}.{}.{}; heed {}.{}.{}", major, minor, patch, heed.major, heed.minor, heed.patch);
    assert_eq!((major, minor, patch), (0, 9, 24));
    assert_eq!((heed.major, heed.minor, heed.patch), (0, 9, 70));
    legacy(TempDir::new("legacy")?.path(), TempDir::new("copy")?.path())?;
    modern(TempDir::new("heed")?.path())?;
    Ok(())
}
