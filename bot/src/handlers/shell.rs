use teloxide::{Bot, types::Message};

use super::HandlerResult;
use crate::{
    app::App,
    format::{self, Reply},
    shell, telegram,
};

pub async fn execute(
    bot: &Bot,
    message: &Message,
    app: &std::sync::Arc<App>,
    command: String,
) -> HandlerResult {
    let Some(_busy) = app.try_busy() else {
        telegram::send_text(
            bot,
            message.chat.id,
            "Занято: предыдущая команда ещё выполняется.".to_string(),
        )
        .await?;
        return Ok(());
    };

    let shell_config = app.shell.clone();
    let result = tokio::task::spawn_blocking(move || shell::run(&command, &shell_config)).await?;
    let reply = format::render(&result, message.id.0);

    match reply {
        Reply::Text(text) => {
            telegram::send_text(bot, message.chat.id, text).await?;
        }
        Reply::Document {
            filename,
            caption,
            bytes,
        } => {
            telegram::send_document(bot, message.chat.id, filename, caption, bytes).await?;
        }
    }

    // _busy stays held until the complete answer has been sent.
    Ok(())
}
