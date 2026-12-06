use std::{
    collections::{HashMap, HashSet},
    env,
    error::Error,
    sync::Arc,
};

use regex::Regex;
use tokio::sync::RwLock;
use traq_ws_bot::{
    bot::builder,
    events::{common::Message, payload},
    openapi::{
        apis::{configuration::Configuration, stamp_api},
        models::PostMessageStampRequest,
    },
    utils::create_configuration,
};

/// 1メッセージに対してBOTが押すスタンプの種類の上限（連打・スパム防止）
const MAX_STAMPS_PER_MESSAGE: usize = 20;

/// 全イベントハンドラーで共有するリソース（Send + Sync + 'static）
struct AppState {
    config: Configuration,
    /// スタンプ名 -> スタンプUUID
    stamp_map: RwLock<HashMap<String, String>>,
    /// 本文中の `:stamp_name:`（エフェクト付き含む）を抽出する正規表現
    stamp_regex: Regex,
}

impl AppState {
    /// traQ API から全スタンプ一覧を取得し、`名前 -> UUID` のマップを返す
    async fn fetch_stamp_map(
        config: &Configuration,
    ) -> Result<HashMap<String, String>, Box<dyn Error>> {
        // include_unicode = Some(true) でカスタムスタンプと Unicode 絵文字の両方を取得
        let stamps = stamp_api::get_stamps(config, Some(true), None).await?;
        let map = stamps
            .into_iter()
            .map(|stamp| (stamp.name, stamp.id.to_string()))
            .collect();
        Ok(map)
    }
}

/// メッセージ本文から traQ スタンプ表記（`:name:` / `:name.effect:`）のスタンプ名を重複なしで抽出する
fn extract_stamp_names(regex: &Regex, text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut names = Vec::new();

    for cap in regex.captures_iter(text) {
        if let Some(m) = cap.get(1) {
            let name = m.as_str().to_string();
            if seen.insert(name.clone()) {
                names.push(name);
            }
        }
    }

    names
}

/// スタンプ表記にマッチする正規表現を構築する
fn build_stamp_regex() -> Regex {
    // スタンプ名（英数字, `_`, `-`, `+`）+ 任意のエフェクト（`.large`, `.rotate` など）
    Regex::new(r":([a-zA-Z0-9_+-]+)(?:\.[a-zA-Z0-9_-]+)*:").expect("invalid stamp regex")
}

/// メッセージ（通常チャンネル・DM共通）を受け取り、本文中のスタンプを押す
async fn handle_message(message: Message, state: Arc<AppState>) {
    // 自分自身や他の BOT のメッセージには反応しない（無限ループ防止）
    if message.user.bot {
        return;
    }

    // 埋め込みJSON (`!{"type":...}`) を含まない plain_text からスタンプ名を抽出
    let stamp_names = extract_stamp_names(&state.stamp_regex, &message.plain_text);
    if stamp_names.is_empty() {
        return;
    }

    // キャッシュからスタンプUUIDを引いて対象を確定
    let targets: Vec<(String, String)> = {
        let map = state.stamp_map.read().await;
        stamp_names
            .into_iter()
            .filter_map(|name| map.get(&name).map(|id| (name, id.clone())))
            .take(MAX_STAMPS_PER_MESSAGE)
            .collect()
    };

    for (name, stamp_id) in targets {
        let req = PostMessageStampRequest::new(1);
        if let Err(e) =
            stamp_api::add_message_stamp(&state.config, &message.id, &stamp_id, Some(req)).await
        {
            eprintln!(
                "failed to add stamp :{name}: to message {}: {e:?}",
                message.id
            );
        }
    }
}

async fn on_message_created(event: payload::MessageCreated, state: Arc<AppState>) {
    handle_message(event.message, state).await;
}

async fn on_direct_message_created(event: payload::DirectMessageCreated, state: Arc<AppState>) {
    handle_message(event.message, state).await;
}

/// BOT 稼働中に新規スタンプが追加されたらキャッシュにも反映する（STAMP_CREATED 購読時）
async fn on_stamp_created(event: payload::StampCreated, state: Arc<AppState>) {
    let mut map = state.stamp_map.write().await;
    println!("New stamp added: :{} ({})", event.name, event.id);
    map.insert(event.name, event.id);
}

async fn on_error(err: String) {
    eprintln!("WebSocket error event: {err}");
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // ローカル実行用に .env を読み込む（デプロイ先で環境変数が直接設定される場合は無くてもOK）
    dotenvy::dotenv().ok();

    let token =
        env::var("BOT_ACCESS_TOKEN").expect("BOT_ACCESS_TOKEN environment variable is required");

    let config = create_configuration(&token);
    let stamp_map = AppState::fetch_stamp_map(&config).await?;
    println!("Loaded {} stamps.", stamp_map.len());

    let state = AppState {
        config,
        stamp_map: RwLock::new(stamp_map),
        stamp_regex: build_stamp_regex(),
    };

    // NOTE: insert_resource はそれ以前に登録したハンドラーをクリアするため、必ず最初に呼ぶ
    let bot = builder(&token)
        .insert_resource(state)
        .on_message_created_with_resource(on_message_created)
        .on_direct_message_created_with_resource(on_direct_message_created)
        .on_stamp_created_with_resource(on_stamp_created)
        .on_error(on_error)
        .build();

    println!("Starting traQ WebSocket BOT...");
    bot.start().await?;

    Ok(())
}

#[cfg(test)]
mod tests;
