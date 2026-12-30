//! `episodic_cards` persistence and `cards_fts` FTS5 BM25 search.

use super::types::{CardFtsHit, EpisodicCardRow};
use crate::error::{StoreError, StoreResult};
use crate::rag::build_fts5_query;
use crate::SqliteStore;
use rusqlite::{params, Connection, OptionalExtension};

impl SqliteStore {
    pub fn insert_episodic_card(&self, card: &EpisodicCardRow, keywords: &str) -> StoreResult<()> {
        let subject_entities_json = serde_json::to_string(&card.subject_entities)?;
        let subject_joined = card.subject_entities.join(" ");
        let fts_keywords = if keywords.trim().is_empty() {
            card.summary.as_str()
        } else {
            keywords
        };
        self.with_transaction(|conn| {
            conn.execute(
                "INSERT INTO episodic_cards (
                    card_id, run_id, subject_entities_json, title, summary, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    card.card_id,
                    card.run_id,
                    subject_entities_json,
                    card.title,
                    card.summary,
                    card.created_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to insert episodic card: {e}")))?;

            delete_card_fts_on(conn, &card.card_id, "past_context")?;
            conn.execute(
                "INSERT INTO cards_fts (card_id, card_kind, subject_id, title, keywords)
                 VALUES (?1, 'past_context', ?2, ?3, ?4)",
                params![card.card_id, subject_joined, card.title, fts_keywords],
            )?;
            Ok(())
        })
    }

    pub fn get_episodic_card(&self, card_id: &str) -> StoreResult<Option<EpisodicCardRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT card_id, run_id, subject_entities_json, title, summary, created_at
                     FROM episodic_cards WHERE card_id = ?1",
                    params![card_id],
                    |r| Ok(decode_episodic_card_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn list_recent_episodic_cards(&self, limit: usize) -> StoreResult<Vec<EpisodicCardRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT card_id, run_id, subject_entities_json, title, summary, created_at
                 FROM episodic_cards
                 ORDER BY created_at DESC, card_id DESC
                 LIMIT ?1",
            )?;
            let mut rows = stmt.query(params![limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_episodic_card_row(row)?);
            }
            Ok(out)
        })
    }

    /// Searches live facts (`valid = 1 AND stale = 0`) and episodic cards using FTS5 BM25.
    pub fn search_cards_fts(&self, query: &str, limit: usize) -> StoreResult<Vec<CardFtsHit>> {
        let Some(fts_query) = build_fts5_query(query) else {
            return Ok(Vec::new());
        };
        if limit == 0 {
            return Ok(Vec::new());
        }
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT cards_fts.card_id, cards_fts.card_kind, cards_fts.subject_id,
                        cards_fts.title, bm25(cards_fts) AS rank
                 FROM cards_fts
                 LEFT JOIN facts
                     ON cards_fts.card_kind = 'live_fact' AND facts.fact_id = cards_fts.card_id
                 LEFT JOIN episodic_cards
                     ON cards_fts.card_kind = 'past_context' AND episodic_cards.card_id = cards_fts.card_id
                 WHERE cards_fts MATCH ?1
                   AND (
                       (cards_fts.card_kind = 'live_fact' AND facts.fact_id IS NOT NULL AND facts.valid = 1 AND facts.stale = 0)
                       OR (cards_fts.card_kind = 'past_context' AND episodic_cards.card_id IS NOT NULL)
                   )
                 ORDER BY rank ASC, cards_fts.card_id ASC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![fts_query, limit as i64], |r| {
                Ok(CardFtsHit {
                    card_id: r.get(0)?,
                    card_kind: r.get(1)?,
                    subject_id: r.get(2)?,
                    title: r.get(3)?,
                    rank: r.get(4)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }
}

pub(super) fn sync_fact_fts_on(
    conn: &Connection,
    fact_id: &str,
    subject_id: &str,
    title: &str,
    keywords: &str,
) -> StoreResult<()> {
    delete_card_fts_on(conn, fact_id, "live_fact")?;
    conn.execute(
        "INSERT INTO cards_fts (card_id, card_kind, subject_id, title, keywords)
         VALUES (?1, 'live_fact', ?2, ?3, ?4)",
        params![fact_id, subject_id, title, keywords],
    )?;
    Ok(())
}

pub(super) fn delete_card_fts_on(
    conn: &Connection,
    card_id: &str,
    card_kind: &str,
) -> StoreResult<()> {
    conn.execute(
        "DELETE FROM cards_fts WHERE card_id = ?1 AND card_kind = ?2",
        params![card_id, card_kind],
    )?;
    Ok(())
}

fn decode_episodic_card_row(row: &rusqlite::Row<'_>) -> StoreResult<EpisodicCardRow> {
    let entities_json: String = row.get(2)?;
    let subject_entities: Vec<String> = serde_json::from_str(&entities_json)?;
    Ok(EpisodicCardRow {
        card_id: row.get(0)?,
        run_id: row.get(1)?,
        subject_entities,
        title: row.get(3)?,
        summary: row.get(4)?,
        created_at: row.get(5)?,
    })
}
