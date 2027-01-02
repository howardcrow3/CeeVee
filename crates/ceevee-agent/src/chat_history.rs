//! Chat memory: the turns of the conversations with the assistant, kept in SQLite so a talk
//! survives leaving the page and restarting the app. Turns are grouped by `conversation`; the
//! newest group is the one the chat shows and sends as context.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use sqlx::Row;

/// The most turns loaded back into the chat window.
const LOAD_LIMIT: i64 = 200;

fn db_err(e: sqlx::Error) -> Error {
    Error::Database(e.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub role: String,
    pub text: String,
    pub notes: Vec<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conversation {
    pub id: i64,
    pub turns: Vec<Turn>,
}

/// The newest conversation with its turns, oldest first. When nothing has been said yet, an empty
/// conversation numbered 1.
pub async fn latest(db: &Db) -> Result<Conversation> {
    let row = sqlx::query("SELECT MAX(conversation) AS c FROM chat_turn")
        .fetch_one(db.pool())
        .await
        .map_err(db_err)?;
    let id: Option<i64> = row.get("c");
    let Some(id) = id else {
        return Ok(Conversation {
            id: 1,
            turns: vec![],
        });
    };
    let rows = sqlx::query(
        "SELECT role, text, notes, source FROM (SELECT id, role, text, notes, source FROM chat_turn \
         WHERE conversation = ? ORDER BY id DESC LIMIT ?) ORDER BY id",
    )
    .bind(id)
    .bind(LOAD_LIMIT)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    let turns = rows
        .iter()
        .map(|r| {
            let notes: String = r.get("notes");
            Turn {
                role: r.get("role"),
                text: r.get("text"),
                notes: serde_json::from_str(&notes).unwrap_or_default(),
                source: r.get("source"),
            }
        })
        .collect();
    Ok(Conversation { id, turns })
}

/// Save one turn of a conversation.
pub async fn append(db: &Db, conversation: i64, turn: &Turn) -> Result<()> {
    if turn.role != "user" && turn.role != "assistant" {
        return Err(Error::Invalid(format!("unknown chat role {}", turn.role)));
    }
    sqlx::query(
        "INSERT INTO chat_turn (conversation, role, text, notes, source) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(conversation)
    .bind(&turn.role)
    .bind(&turn.text)
    .bind(serde_json::to_string(&turn.notes).unwrap_or_else(|_| "[]".into()))
    .bind(&turn.source)
    .execute(db.pool())
    .await
    .map_err(db_err)?;
    Ok(())
}

/// The number for the next conversation. Earlier ones stay saved.
pub async fn start_new(db: &Db) -> Result<i64> {
    let row = sqlx::query("SELECT COALESCE(MAX(conversation), 0) + 1 AS n FROM chat_turn")
        .fetch_one(db.pool())
        .await
        .map_err(db_err)?;
    Ok(row.get("n"))
}

/// Forget every saved conversation.
pub async fn clear(db: &Db) -> Result<()> {
    sqlx::query("DELETE FROM chat_turn")
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(role: &str, text: &str) -> Turn {
        Turn {
            role: role.into(),
            text: text.into(),
            notes: vec![],
            source: String::new(),
        }
    }

    #[tokio::test]
    async fn a_conversation_is_saved_and_comes_back_in_order() {
        let db = Db::open_in_memory().await.unwrap();
        assert_eq!(
            latest(&db).await.unwrap(),
            Conversation {
                id: 1,
                turns: vec![]
            }
        );
        append(&db, 1, &turn("user", "where do i put my resume"))
            .await
            .unwrap();
        let mut a = turn("assistant", "On the Documents page.");
        a.notes = vec!["Added a job type".into()];
        a.source = "local".into();
        append(&db, 1, &a).await.unwrap();
        let c = latest(&db).await.unwrap();
        assert_eq!(c.id, 1);
        assert_eq!(c.turns.len(), 2);
        assert_eq!(c.turns[0].text, "where do i put my resume");
        assert_eq!(c.turns[1], a);
    }

    #[tokio::test]
    async fn new_chat_shows_empty_but_the_old_one_is_kept() {
        let db = Db::open_in_memory().await.unwrap();
        append(&db, 1, &turn("user", "hello")).await.unwrap();
        let next = start_new(&db).await.unwrap();
        assert_eq!(next, 2);
        append(&db, next, &turn("user", "second talk"))
            .await
            .unwrap();
        let c = latest(&db).await.unwrap();
        assert_eq!((c.id, c.turns.len()), (2, 1));
        let kept: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM chat_turn WHERE conversation = 1")
            .fetch_one(db.pool())
            .await
            .unwrap();
        assert_eq!(kept.0, 1);
    }

    #[tokio::test]
    async fn a_bad_role_is_refused_and_clear_forgets_everything() {
        let db = Db::open_in_memory().await.unwrap();
        assert!(append(&db, 1, &turn("system", "x")).await.is_err());
        append(&db, 1, &turn("user", "hi")).await.unwrap();
        clear(&db).await.unwrap();
        assert!(latest(&db).await.unwrap().turns.is_empty());
    }
}
