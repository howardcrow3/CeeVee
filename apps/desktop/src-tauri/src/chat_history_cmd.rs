//! Chat memory commands: load, save and clear the conversation with the assistant.

use ceevee_agent::chat_history as store;
use serde::Serialize;
use specta::Type;

/// One turn of a conversation.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ChatTurn {
    /// `user` or `assistant`.
    pub role: String,
    pub text: String,
    /// Short notes shown under an assistant turn, such as what it did.
    pub notes: Vec<String>,
    /// Where the answer came from, empty for a local one.
    pub source: String,
}

/// A saved conversation.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ChatConversation {
    pub id: u32,
    pub turns: Vec<ChatTurn>,
}

fn line(c: store::Conversation) -> ChatConversation {
    ChatConversation {
        id: c.id as u32,
        turns: c
            .turns
            .into_iter()
            .map(|t| ChatTurn {
                role: t.role,
                text: t.text,
                notes: t.notes,
                source: t.source,
            })
            .collect(),
    }
}

/// The latest conversation, so the chat picks up where it left off.
#[tauri::command]
#[specta::specta]
pub async fn chat_history_load(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<ChatConversation, String> {
    store::latest(&db)
        .await
        .map(line)
        .map_err(|e| e.to_string())
}

/// Save one turn of a conversation.
#[tauri::command]
#[specta::specta]
pub async fn chat_history_add(
    db: tauri::State<'_, ceevee_db::Db>,
    conversation: u32,
    role: String,
    text: String,
    notes: Vec<String>,
    source: String,
) -> Result<(), String> {
    let turn = store::Turn {
        role,
        text,
        notes,
        source,
    };
    store::append(&db, i64::from(conversation), &turn)
        .await
        .map_err(|e| e.to_string())
}

/// Start a new conversation. The old one stays saved. Returns the new conversation's number.
#[tauri::command]
#[specta::specta]
pub async fn chat_history_new(db: tauri::State<'_, ceevee_db::Db>) -> Result<u32, String> {
    store::start_new(&db)
        .await
        .map(|n| n as u32)
        .map_err(|e| e.to_string())
}

/// Forget every saved conversation.
#[tauri::command]
#[specta::specta]
pub async fn chat_history_clear(db: tauri::State<'_, ceevee_db::Db>) -> Result<(), String> {
    store::clear(&db).await.map_err(|e| e.to_string())
}
