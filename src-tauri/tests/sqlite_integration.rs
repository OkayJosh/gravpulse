use std::path::Path;

use gravpulse_lib::application::get_snapshot::GetTelemetrySnapshotUseCase;
use gravpulse_lib::domain::value_objects::MonthKey;
use gravpulse_lib::infrastructure::sqlite_repository::SqliteConversationRepository;
use chrono::{Datelike, Local};
use rusqlite::Connection;
use tempfile::TempDir;

fn encode_varint(mut val: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (val & 0x7f) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn encode_varint_field(field: u32, val: u64, out: &mut Vec<u8>) {
    encode_varint((field as u64) << 3, out);
    encode_varint(val, out);
}

fn encode_bytes_field(field: u32, bytes: &[u8], out: &mut Vec<u8>) {
    encode_varint(((field as u64) << 3) | 2, out);
    encode_varint(bytes.len() as u64, out);
    out.extend_from_slice(bytes);
}

fn build_gen_metadata_blob(model: &str, req_id: &str, in_u: u64, in_c: u64, out: u64) -> Vec<u8> {
    let mut usage = Vec::new();
    encode_varint_field(2, in_u, &mut usage);
    encode_varint_field(3, out, &mut usage);
    if in_c > 0 {
        encode_varint_field(5, in_c, &mut usage);
    }
    encode_bytes_field(11, req_id.as_bytes(), &mut usage);

    let mut m1 = Vec::new();
    encode_bytes_field(4, &usage, &mut m1);
    encode_bytes_field(19, model.as_bytes(), &mut m1);

    let mut top = Vec::new();
    encode_bytes_field(1, &m1, &mut top);
    top
}

fn create_fixture_db(path: &Path, blobs: &[Vec<u8>]) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE gen_metadata (idx INTEGER PRIMARY KEY, data BLOB, size INTEGER DEFAULT 0);",
    )
    .unwrap();
    for (idx, blob) in blobs.iter().enumerate() {
        conn.execute(
            "INSERT INTO gen_metadata (idx, data, size) VALUES (?1, ?2, ?3)",
            rusqlite::params![idx as i64, blob, blob.len() as i64],
        )
        .unwrap();
    }
}

#[test]
fn end_to_end_reads_sqlite_wal_dbs_and_deduplicates_forked_conversations() {
    let dir = TempDir::new().unwrap();

    // Primary DB with two calls (one Flash, one Neon)
    let db1 = dir.path().join("conv-primary.db");
    create_fixture_db(
        &db1,
        &[
            build_gen_metadata_blob("gemini-3.8-flash-tiered", "req-1", 100_000, 900_000, 5_000),
            build_gen_metadata_blob("gemini-4-neon", "req-2", 50_000, 450_000, 2_500),
        ],
    );

    // Forked DB duplicating req-1 plus one unique Claude call
    let db2 = dir.path().join("conv-forked.db");
    create_fixture_db(
        &db2,
        &[
            build_gen_metadata_blob("gemini-3.8-flash-tiered", "req-1", 100_000, 900_000, 5_000),
            build_gen_metadata_blob("claude-opus-5-5-medium", "req-3", 20_000, 80_000, 1_000),
        ],
    );

    // Corrupt file should be skipped gracefully without failing the whole snapshot
    std::fs::write(dir.path().join("corrupt.db"), b"not a sqlite file").unwrap();

    let repo = SqliteConversationRepository::new(dir.path().to_path_buf());
    let uc = GetTelemetrySnapshotUseCase::new(&repo);

    let now = Local::now();
    let ref_month = MonthKey::new(now.year(), now.month()).unwrap();
    let dto = uc.execute(Some(ref_month), None).unwrap();

    assert_eq!(dto.total_calls, 3);
    assert_eq!(dto.deduplicated_calls, 1);
    assert_eq!(dto.total_input, 1_600_000);
    assert_eq!(dto.total_output, 8_500);
    assert_eq!(dto.total_tokens, 1_608_500);
    assert_eq!(dto.model_shares.len(), 3);
    assert_eq!(dto.model_shares[0].slug, "gemini-3.8-flash");
    assert_eq!(dto.model_shares[1].slug, "gemini-4-neon");
    assert_eq!(dto.model_shares[2].slug, "claude-opus-5.5");
}

#[test]
fn returns_directory_not_found_for_missing_path() {
    let repo = SqliteConversationRepository::new("/nonexistent/antigravity/path".into());
    let uc = GetTelemetrySnapshotUseCase::new(&repo);
    assert!(uc.execute(None, None).is_err());
}
